//! `fwaste-runtime` (BD-017; plan §45.2, ADR-SUB-02 to 04): the only crate that names asupersync.
//!
//! - [`Runtime`] owns one current-thread asupersync runtime. Callers hand it work as plain data and get plain data
//!   back, so kernels never see a `Cx` (ADR-SUB-04).
//! - [`Runtime::supervise`] runs a pinned binary out of process (`fa --json`, `matdb-pack`, the oracles; ADR-SUB-01's
//!   Worker posture). The child gets its own process group, a cleared environment holding only the variables the
//!   [`Spec`] names, no stdin, and a native deadline from the runtime's timer. When the deadline passes, the whole
//!   group is killed and the child reaped before the call returns; on Linux the returned [`Outcome`] says whether
//!   any member of the group was still present.
//!
//! - [`Runtime::admit`] ([`admit`]) submits one ledger intent exactly once, resubmitting through crashes, lost
//!   acknowledgements and unknown commit outcomes on the runtime's timer.
//!
//! - [`Runtime::run_checked`] runs any synchronous command entrypoint (including `fwaste-cli`) inside a checked
//!   asupersync `Cx` boundary so `xtask check-stack-use` verifies `cx-call-site-reached == Pass`.
//! - [`lab`] (`run_lab_protocol`, `check_lab_detects_planted_obligation_leak`) runs the deterministic `LabRuntime`
//!   seed-replay and obligation-leak protocol (`GATE-SUB-STABLE-01`). `cargo xtask check-stack-use` reports each
//!   condition.

use asupersync::cx::Cx;
use asupersync::process::{Command, ProcessGroupMode, ProcessSignalTarget, Stdio};
use asupersync::runtime::{Runtime as Executor, RuntimeBuilder};
use asupersync::time::{sleep_cx, timeout};
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub mod admit;
pub mod lab;
pub use admit::{AdmitError, Admitted, Attempt, LedgerSession, Retry};
pub use lab::{LabProtocolReport, check_lab_detects_planted_obligation_leak, run_lab_protocol};

/// How long a timed-out child's process group is watched for after the kill, on Linux.
pub const REAP_WATCH: Duration = Duration::from_secs(5);

/// A subprocess to supervise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    /// An absolute path: a pinned binary, never a name looked up on `PATH`.
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// The child's whole environment.
    pub env: Vec<(OsString, OsString)>,
    pub cwd: Option<PathBuf>,
    pub deadline: Duration,
}

/// How a supervised subprocess ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The child exited, or was killed by a signal from elsewhere, before the deadline.
    Exited {
        code: Option<i32>,
        signal: Option<i32>,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        elapsed: Duration,
    },
    /// The deadline passed. The process group was killed and the child reaped; its output is discarded.
    TimedOut {
        pid: Option<u32>,
        pgid: Option<i32>,
        elapsed: Duration,
        /// Linux: whether every member of the process group was gone within [`REAP_WATCH`]. `None` elsewhere.
        group_gone: Option<bool>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeError {
    /// The spec itself is unusable (exit 2).
    Usage(String),
    /// The asupersync runtime could not be built.
    Build(String),
    /// The program could not be started.
    Spawn { program: PathBuf, error: String },
    /// Waiting on the child failed.
    Wait(String),
}

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RuntimeError::Usage(m) => write!(f, "usage: {m}"),
            RuntimeError::Build(m) => write!(f, "runtime: {m}"),
            RuntimeError::Spawn { program, error } => {
                write!(f, "spawn {}: {error}", program.display())
            }
            RuntimeError::Wait(m) => write!(f, "wait: {m}"),
        }
    }
}

impl std::error::Error for RuntimeError {}

/// The FrankenWaste runtime: one current-thread asupersync executor.
pub struct Runtime {
    executor: Executor,
}

impl Runtime {
    pub fn new() -> Result<Runtime, RuntimeError> {
        let executor = RuntimeBuilder::current_thread()
            .build()
            .map_err(|e| RuntimeError::Build(e.to_string()))?;
        Ok(Runtime { executor })
    }

    /// Run `f` inside the current-thread `asupersync` executor after checking the ambient `Cx` checkpoint
    /// (`ADR-SUB-03`: a normal `fwaste` command reaches a non-test `asupersync::Cx` call site while kernels
    /// never see a `Cx`, `ADR-SUB-04`).
    pub fn run_checked<T>(&self, f: impl FnOnce() -> T) -> Result<T, RuntimeError> {
        self.executor.block_on(async {
            let cx = Cx::current()
                .ok_or_else(|| RuntimeError::Build("no ambient Cx in block_on".into()))?;
            cx.checkpoint()
                .map_err(|e| RuntimeError::Build(format!("ambient Cx cancelled: {e:?}")))?;
            Ok(f())
        })
    }

    /// Run `spec` to its end or its deadline, whichever comes first.
    pub fn supervise(&self, spec: &Spec) -> Result<Outcome, RuntimeError> {
        if !spec.program.is_absolute() {
            return Err(RuntimeError::Usage(format!(
                "{} is not an absolute path; supervised programs are pinned binaries, never looked up on PATH",
                spec.program.display()
            )));
        }
        if spec.deadline.is_zero() {
            return Err(RuntimeError::Usage("a zero deadline".into()));
        }
        self.executor.block_on(async {
            let cx = Cx::current()
                .ok_or_else(|| RuntimeError::Build("no ambient Cx in block_on".into()))?;
            supervise(&cx, spec).await
        })
    }
}

async fn supervise(cx: &Cx, spec: &Spec) -> Result<Outcome, RuntimeError> {
    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args).env_clear();
    for (k, v) in &spec.env {
        cmd.env(k, v);
    }
    if let Some(dir) = &spec.cwd {
        cmd.current_dir(dir);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group_mode(ProcessGroupMode::NewProcessGroup)
        .signal_target(ProcessSignalTarget::ProcessGroup)
        .kill_on_drop(true);
    let started = Instant::now();
    let child = cmd.spawn().map_err(|e| RuntimeError::Spawn {
        program: spec.program.clone(),
        error: e.to_string(),
    })?;
    let (pid, pgid) = (child.id(), child.process_group_id());
    // The wait owns the child. When the deadline drops it, kill_on_drop sends SIGKILL to the whole group and hands
    // the child to asupersync's reaper.
    match timeout(cx.now(), spec.deadline, child.wait_with_output_async(cx)).await {
        Ok(Ok(out)) => Ok(Outcome::Exited {
            code: out.status.code(),
            signal: out.status.signal(),
            stdout: out.stdout,
            stderr: out.stderr,
            elapsed: started.elapsed(),
        }),
        Ok(Err(e)) => Err(RuntimeError::Wait(e.to_string())),
        Err(_elapsed) => {
            let group_gone = match pgid {
                Some(g) => watch_group(cx, g).await,
                None => None,
            };
            Ok(Outcome::TimedOut {
                pid,
                pgid,
                elapsed: started.elapsed(),
                group_gone,
            })
        }
    }
}

/// Linux: wait up to [`REAP_WATCH`] for every process in group `pgid`, zombies included, to disappear.
async fn watch_group(cx: &Cx, pgid: i32) -> Option<bool> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let until = Instant::now() + REAP_WATCH;
    loop {
        match group_members(pgid) {
            Some(0) => return Some(true),
            None => return None,
            Some(_) if Instant::now() >= until => return Some(false),
            Some(_) => {
                if sleep_cx(cx, Duration::from_millis(20)).await.is_err() {
                    return Some(false);
                }
            }
        }
    }
}

/// The number of processes whose process group is `pgid`, read from `/proc`. `None` when `/proc` is unreadable.
pub fn group_members(pgid: i32) -> Option<usize> {
    let mut n = 0;
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !name.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Some((_, group)) = stat(name) {
            n += usize::from(group == pgid);
        }
    }
    Some(n)
}

/// `(state, process group)` of a process from `/proc/<pid>/stat`, or `None` when it is gone.
pub fn stat(pid: &str) -> Option<(char, i32)> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // "pid (comm) state ppid pgrp ...": comm may hold spaces and parentheses, so split after the last ')'.
    let rest = &s[s.rfind(')')? + 1..];
    let mut f = rest.split_ascii_whitespace();
    let state = f.next()?.chars().next()?;
    let _ppid = f.next()?;
    Some((state, f.next()?.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_programs_and_zero_deadlines_are_refused_before_anything_runs() {
        let rt = Runtime::new().unwrap();
        let spec = |program: &str, deadline| Spec {
            program: program.into(),
            args: vec![],
            env: vec![],
            cwd: None,
            deadline,
        };
        assert!(matches!(
            rt.supervise(&spec("sh", Duration::from_secs(1))),
            Err(RuntimeError::Usage(_))
        ));
        assert!(matches!(
            rt.supervise(&spec("/bin/sh", Duration::ZERO)),
            Err(RuntimeError::Usage(_))
        ));
    }
}

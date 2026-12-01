//! BD-017: supervised subprocesses through the asupersync runtime (ADR-SUB-03's "native timeout and reap").
//! These run real processes (`/bin/sh`, `/usr/bin/env`, `sleep`); the process-group checks read `/proc` (Linux).
#![cfg(unix)]

use fwaste_runtime::{Outcome, Runtime, RuntimeError, Spec, group_members, stat};
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn sh(script: &str, deadline: Duration) -> Spec {
    Spec {
        program: "/bin/sh".into(),
        args: vec!["-c".into(), script.into()],
        env: vec![("PATH".into(), "/usr/bin:/bin".into())],
        cwd: None,
        deadline,
    }
}

/// A scratch directory under `CARGO_TARGET_TMPDIR`, removed when dropped.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fwaste-runtime")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

#[test]
fn exit_status_and_both_streams_are_captured() {
    let rt = Runtime::new().unwrap();
    let out = rt
        .supervise(&sh(
            "printf out; printf err >&2; exit 3",
            Duration::from_secs(30),
        ))
        .unwrap();
    let Outcome::Exited {
        code,
        signal,
        stdout,
        stderr,
        ..
    } = out
    else {
        panic!("expected an exit, got {out:?}");
    };
    assert_eq!((code, signal), (Some(3), None));
    assert_eq!(
        (stdout.as_slice(), stderr.as_slice()),
        (&b"out"[..], &b"err"[..])
    );
    // More than a pipe buffer of output is drained while the child runs, not after.
    let big = rt
        .supervise(&sh("head -c 1000000 /dev/zero", Duration::from_secs(30)))
        .unwrap();
    assert!(
        matches!(big, Outcome::Exited { code: Some(0), ref stdout, .. } if stdout.len() == 1_000_000)
    );
}

#[test]
fn the_child_sees_only_the_environment_the_spec_names() {
    let rt = Runtime::new().unwrap();
    let spec = Spec {
        program: "/usr/bin/env".into(),
        args: vec![],
        env: vec![(OsString::from("FWASTE_ONLY"), OsString::from("1"))],
        cwd: None,
        deadline: Duration::from_secs(30),
    };
    // The test process has PATH, HOME and more; none of them reach the child.
    assert!(std::env::var_os("PATH").is_some());
    let Outcome::Exited { code, stdout, .. } = rt.supervise(&spec).unwrap() else {
        panic!("env did not exit");
    };
    assert_eq!(code, Some(0));
    assert_eq!(String::from_utf8(stdout).unwrap(), "FWASTE_ONLY=1\n");
}

#[test]
fn a_missing_program_is_a_spawn_error_and_a_relative_one_is_refused() {
    let rt = Runtime::new().unwrap();
    let mut spec = sh("true", Duration::from_secs(5));
    spec.program = "/nonexistent/fwaste-oracle".into();
    assert!(matches!(
        rt.supervise(&spec),
        Err(RuntimeError::Spawn { .. })
    ));
    spec.program = "sh".into();
    assert!(matches!(rt.supervise(&spec), Err(RuntimeError::Usage(_))));
}

#[test]
fn a_deadline_kills_the_whole_process_group_and_reaps_it() {
    let rt = Runtime::new().unwrap();
    let dir = scratch("deadline");
    let pidfile = dir.0.join("background.pid");
    // A background grandchild and a foreground sleep, both far longer than the deadline. The grandchild keeps the
    // output pipes open, so only the group kill ends it.
    let script = format!("sleep 300 & echo $! > {}; sleep 300", pidfile.display());
    let t = Instant::now();
    let out = rt
        .supervise(&sh(&script, Duration::from_millis(1500)))
        .unwrap();
    let wall = t.elapsed();
    let Outcome::TimedOut {
        pid,
        pgid,
        elapsed,
        group_gone,
    } = out
    else {
        panic!("expected a timeout, got {out:?}");
    };
    assert!(elapsed >= Duration::from_millis(1500), "{elapsed:?}");
    assert!(
        wall < Duration::from_secs(60),
        "the call outlived its deadline by far: {wall:?}"
    );
    let (pid, pgid) = (pid.unwrap(), pgid.unwrap());
    // The child leads its own group, so the kill never reaches the test process's group.
    assert_eq!(i64::from(pid), i64::from(pgid));
    let background: i32 = std::fs::read_to_string(&pidfile)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    if cfg!(target_os = "linux") {
        assert_eq!(group_gone, Some(true), "a group member outlived the kill");
        assert_eq!(group_members(pgid), Some(0));
        assert_eq!(stat(&pid.to_string()), None, "the child was not reaped");
        assert_eq!(
            stat(&background.to_string()),
            None,
            "the background grandchild survived"
        );
        // The test process itself is untouched.
        assert!(stat(&std::process::id().to_string()).is_some());
    }
}

#[test]
fn runs_are_independent_and_the_runtime_is_reusable() {
    let rt = Runtime::new().unwrap();
    for i in 0..5 {
        let out = rt
            .supervise(&sh(&format!("exit {i}"), Duration::from_secs(30)))
            .unwrap();
        assert!(
            matches!(out, Outcome::Exited { code: Some(c), .. } if c == i),
            "{out:?}"
        );
    }
    // A timed-out run does not poison the next one.
    assert!(matches!(
        rt.supervise(&sh("sleep 300", Duration::from_millis(200)))
            .unwrap(),
        Outcome::TimedOut { .. }
    ));
    assert!(matches!(
        rt.supervise(&sh("exit 0", Duration::from_secs(30)))
            .unwrap(),
        Outcome::Exited { code: Some(0), .. }
    ));
}

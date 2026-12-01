//! `xtask check-agents-md` (BD-010a): every command `AGENTS.md` and `README.md` tell an agent to run must run green
//! on a clean checkout.
//!
//! The checked commands are the lines of fenced blocks whose info string is `sh check`; blank lines and `#`
//! comments are skipped. The check clones the committed `HEAD` into a fresh directory under
//! `target/check-agents-md/` (so uncommitted and untracked files cannot make a command pass; it is removed after
//! the run), runs each command there with `sh -c` in its own process group and
//! under a timeout, and prints one ADR-VER-04 line per command. On timeout it signals only the process group it
//! created.

use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The files whose `sh check` blocks are checked, in order.
pub const FILES: [&str; 2] = ["AGENTS.md", "README.md"];

/// One checked command and where it was written.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CheckedCommand {
    pub file: String,
    pub line: usize,
    pub command: String,
}

/// Extract the commands of every fenced block whose info string is `sh check` (in any fence of three or more
/// backticks or tildes). An unterminated block is an error: its commands would otherwise be silently unchecked.
pub fn extract(file: &str, text: &str) -> Result<Vec<CheckedCommand>, String> {
    let mut out = Vec::new();
    let mut fence: Option<(char, usize, bool, usize)> = None; // (char, length, checked, opening line)
    for (i, raw) in text.lines().enumerate() {
        let line_no = i + 1;
        let trimmed = raw.trim_start();
        let indent = raw.len() - trimmed.len();
        let marker = trimmed.chars().next().filter(|c| *c == '`' || *c == '~');
        let run = marker
            .map(|c| trimmed.chars().take_while(|x| *x == c).count())
            .unwrap_or(0);
        match fence {
            None if indent <= 3 && run >= 3 => {
                let c = marker.unwrap_or('`');
                let info: Vec<&str> = trimmed[run..].split_whitespace().collect();
                let checked = info.first() == Some(&"sh") && info.contains(&"check");
                fence = Some((c, run, checked, line_no));
            }
            Some((c, len, _, _))
                if indent <= 3
                    && marker == Some(c)
                    && run >= len
                    && trimmed[run..].trim().is_empty() =>
            {
                fence = None;
            }
            Some((_, _, true, _)) => {
                let cmd = raw.trim();
                if !cmd.is_empty() && !cmd.starts_with('#') {
                    if cmd.contains("check-agents-md") {
                        return Err(format!(
                            "{file}:{line_no}: a checked block may not run check-agents-md itself"
                        ));
                    }
                    out.push(CheckedCommand {
                        file: file.to_string(),
                        line: line_no,
                        command: cmd.to_string(),
                    });
                }
            }
            _ => {}
        }
    }
    if let Some((_, _, true, open)) = fence {
        return Err(format!(
            "{file}:{open}: the `sh check` block is never closed"
        ));
    }
    Ok(out)
}

/// Collect the checked commands of every file in [`FILES`] that exists under `root`.
pub fn collect(root: &Path) -> Result<Vec<CheckedCommand>, Failure> {
    let mut all = Vec::new();
    let mut seen = 0;
    for f in FILES {
        let p = root.join(f);
        if !p.is_file() {
            continue;
        }
        seen += 1;
        let text = std::fs::read_to_string(&p)
            .map_err(|e| Failure::Missing(format!("{}: {e}", p.display())))?;
        all.extend(extract(f, &text).map_err(Failure::Usage)?);
    }
    if seen == 0 {
        return Err(Failure::Missing(format!(
            "no AGENTS.md or README.md in {}",
            root.display()
        )));
    }
    if all.is_empty() {
        return Err(Failure::Missing(
            "no `sh check` block names a command; an empty check proves nothing".into(),
        ));
    }
    Ok(all)
}

/// Why the check could not run (as opposed to a command failing).
#[derive(Debug)]
pub enum Failure {
    Usage(String),
    Missing(String),
}

/// A temporary clean checkout, removed on drop (even on panic): it sits inside the project, and a stray clone with
/// its own `.git` would be left behind in `target/` (`.rchignore` keeps it off build workers meanwhile).
pub struct Checkout {
    pub dir: PathBuf,
    pub revision: String,
}

impl Drop for Checkout {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Clone the committed `HEAD` of `root` into a fresh directory under `root/target/check-agents-md/`.
///
/// The clone stays inside the repository so that rch, which refuses projects outside its canonical root, still
/// admits the commands run in it; a system temp directory such as macOS's `/var/folders` is outside that root.
/// `target/` is git-ignored and is skipped by the allowlist walk as a build-output directory.
pub fn clean_checkout(root: &Path) -> Result<Checkout, Failure> {
    let git = |args: &[&str], cwd: &Path| {
        Command::new("git")
            .args(args)
            .current_dir(cwd)
            .output()
            .map_err(|e| Failure::Missing(format!("git: {e}")))
    };
    let head = git(&["rev-parse", "HEAD"], root)?;
    if !head.status.success() {
        return Err(Failure::Missing(format!(
            "{} is not a git checkout with a commit ({}); pass --checkout DIR to run in a prepared clean checkout",
            root.display(),
            String::from_utf8_lossy(&head.stderr).trim()
        )));
    }
    let revision = String::from_utf8_lossy(&head.stdout).trim().to_string();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let parent = root.join("target").join("check-agents-md");
    std::fs::create_dir_all(&parent)
        .map_err(|e| Failure::Missing(format!("{}: {e}", parent.display())))?;
    let dir = parent.join(format!("{}-{nanos}", std::process::id()));
    let co = Checkout { dir, revision };
    let src = root.to_string_lossy().to_string();
    let dst = co.dir.to_string_lossy().to_string();
    let out = git(
        &[
            "clone",
            "--quiet",
            "--no-hardlinks",
            src.as_str(),
            dst.as_str(),
        ],
        root,
    )?;
    if !out.status.success() {
        return Err(Failure::Missing(format!(
            "git clone failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(co)
}

/// The outcome of one command.
#[derive(Debug, Clone)]
pub struct StepResult {
    pub exit_code: i32,
    pub timed_out: bool,
    pub duration: Duration,
    pub output: Vec<u8>,
}

/// Run `command` with `sh -c` in `dir`, in a new process group, for at most `timeout`. On timeout the group is
/// sent SIGTERM, then SIGKILL ten seconds later; nothing outside the group is signalled.
pub fn run_one(
    command: &str,
    dir: &Path,
    timeout: Duration,
    log: &Path,
) -> std::io::Result<StepResult> {
    let out = File::create(log)?;
    let err = out.try_clone()?;
    let start = Instant::now();
    let mut child = Command::new("sh")
        .arg("-c")
        .arg(command)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err))
        .process_group(0)
        .spawn()?;
    let pgid = child.id();
    let mut timed_out = false;
    let mut term_sent: Option<Instant> = None;
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if start.elapsed() >= timeout && term_sent.is_none() {
            timed_out = true;
            signal_group("-TERM", pgid);
            term_sent = Some(Instant::now());
        }
        if term_sent.is_some_and(|t| t.elapsed() >= Duration::from_secs(10)) {
            signal_group("-KILL", pgid);
            break child.wait()?;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let duration = start.elapsed();
    let output = std::fs::read(log)?;
    let exit_code = if timed_out {
        124
    } else {
        status.code().unwrap_or(128)
    };
    Ok(StepResult {
        exit_code,
        timed_out,
        duration,
        output,
    })
}

fn signal_group(sig: &str, pgid: u32) {
    // `kill -SIG -- -PGID` addresses exactly the process group this check created.
    let _ = Command::new("kill")
        .args([sig, "--", &format!("-{pgid}")])
        .status();
}

/// The ADR-VER-04 line for one command.
pub fn log_line(
    run_id: &str,
    revision: &str,
    c: &CheckedCommand,
    r: &StepResult,
) -> serde_json::Value {
    let ok = r.exit_code == 0;
    json!({
        "log": "ADR-VER-04",
        "check": "agents-md",
        "bead": "BD-010a",
        "run_id": run_id,
        "revision": revision,
        "step": format!("{}:{}", c.file, c.line),
        "command": c.command,
        "exit_code": r.exit_code,
        "envelope_digest": format!("sha256:{:x}", Sha256::digest(&r.output)),
        "duration_ms": r.duration.as_millis() as u64,
        "refusal_codes": if ok { vec![] } else if r.timed_out { vec!["timeout"] } else { vec!["command-failed"] },
        "next_actions": if ok { vec![] } else {
            vec![format!("fix the command at {}:{} or what it checks, then rerun cargo xtask check-agents-md", c.file, c.line)]
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_sh_check_blocks_are_extracted_with_their_lines() {
        let text = "intro\n```sh check\ncargo fmt --check\n\n# a comment\n  cargo test  \n```\n```bash\nrm -rf x\n```\n~~~~ sh check extra\ntrue\n~~~~\n```sh\nfalse\n```\n";
        let got = extract("AGENTS.md", text).unwrap();
        let cmds: Vec<(usize, &str)> = got.iter().map(|c| (c.line, c.command.as_str())).collect();
        assert_eq!(
            cmds,
            vec![(3, "cargo fmt --check"), (6, "cargo test"), (12, "true")]
        );
    }

    #[test]
    fn a_longer_fence_is_not_closed_by_a_shorter_one() {
        let text = "````sh check\necho ```\n```\ntrue\n````\n";
        let got = extract("README.md", text).unwrap();
        assert_eq!(got.len(), 3, "{got:?}");
        assert_eq!(got[2].command, "true");
    }

    #[test]
    fn an_unclosed_checked_block_and_self_recursion_are_refused() {
        assert!(
            extract("AGENTS.md", "```sh check\ntrue\n")
                .unwrap_err()
                .contains("never closed")
        );
        assert!(
            extract(
                "AGENTS.md",
                "```sh check\ncargo xtask check-agents-md\n```\n"
            )
            .unwrap_err()
            .contains("itself")
        );
        assert!(
            extract("AGENTS.md", "```text\nunclosed\n")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn the_repository_agents_md_names_the_documented_checks() {
        let text = include_str!("../../../AGENTS.md");
        let cmds: Vec<String> = extract("AGENTS.md", text)
            .unwrap()
            .into_iter()
            .map(|c| c.command)
            .collect();
        assert!(
            cmds.iter().any(|c| c == "cargo fmt --all --check"),
            "AGENTS.md no longer checks formatting: {cmds:?}"
        );
        // rch cannot intercept a cargo alias, so a `cargo xtask` line would build on the host. The allowlist check
        // runs inside `cargo test --workspace` (xtask's gate_scope_01 checks the repository itself).
        assert!(
            !cmds.iter().any(|c| c.starts_with("cargo xtask")),
            "a checked `cargo xtask` command builds on the host: {cmds:?}"
        );
        assert!(
            cmds.iter()
                .any(|c| c.starts_with("cargo clippy") && c.ends_with("-D warnings")),
            "{cmds:?}"
        );
        assert!(
            cmds.iter().any(|c| c.starts_with("cargo test --workspace")),
            "{cmds:?}"
        );
    }
}

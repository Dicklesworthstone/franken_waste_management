//! BD-010a: `xtask check-agents-md` end to end.
//!
//! Each test builds a real git repository with an `AGENTS.md`, runs the compiled `xtask` on it, and checks the exit
//! code and the ADR-VER-04 lines. The fixture repositories are removed on drop, even on panic: on an rch worker the
//! temp directory sits inside the synced project, and a stray `.git` there breaks later syncs.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

struct Repo {
    root: PathBuf,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Repo {
    /// A git repository whose first commit holds `AGENTS.md` (and `committed.txt`).
    fn new(name: &str, agents_md: &str) -> Repo {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("agents-md")
            .join(name);
        if root.exists() {
            std::fs::remove_dir_all(&root).expect("clear old fixture");
        }
        std::fs::create_dir_all(&root).expect("fixture dir");
        let r = Repo { root };
        r.write("AGENTS.md", agents_md);
        r.write("committed.txt", "in HEAD\n");
        r.git(&["init", "--quiet", "--initial-branch=main"]);
        r.git(&["add", "AGENTS.md", "committed.txt"]);
        r.git(&[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "--quiet",
            "-m",
            "fixture",
        ]);
        r
    }

    fn write(&self, rel: &str, text: &str) {
        std::fs::write(self.root.join(rel), text).expect("write fixture file");
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git")
            .args(args)
            .current_dir(&self.root)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

struct Run {
    code: i32,
    lines: Vec<Value>,
    stdout: String,
    stderr: String,
    elapsed: Duration,
}

fn run(root: &Path, extra: &[&str]) -> Run {
    let start = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("check-agents-md")
        .arg("--root")
        .arg(root)
        .args(extra)
        .env("FWASTE_E2E_RUN_ID", "agents-md-test")
        .output()
        .expect("xtask runs");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let lines = stdout
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    Run {
        code: out.status.code().unwrap_or(-1),
        lines,
        stdout,
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
        elapsed: start.elapsed(),
    }
}

fn block(cmds: &[&str]) -> String {
    format!(
        "# Fixture\n\n```bash\nfalse\n```\n\n```sh check\n{}\n```\n",
        cmds.join("\n")
    )
}

#[test]
fn every_checked_command_green_passes_with_one_log_line_each() {
    let repo = Repo::new(
        "green",
        &block(&["true", "# a comment", "test -f committed.txt"]),
    );
    let r = run(&repo.root, &[]);
    assert_eq!(r.code, 0, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    assert_eq!(r.lines.len(), 2, "{}", r.stdout);
    for (l, cmd) in r.lines.iter().zip(["true", "test -f committed.txt"]) {
        assert_eq!(l["log"], "ADR-VER-04");
        assert_eq!(l["run_id"], "agents-md-test");
        assert_eq!(l["command"], cmd);
        assert_eq!(l["exit_code"], 0);
        assert!(
            l["envelope_digest"]
                .as_str()
                .unwrap()
                .starts_with("sha256:")
        );
        assert_eq!(l["refusal_codes"], serde_json::json!([]));
        assert_eq!(
            l["revision"].as_str().unwrap().len(),
            40,
            "the clean checkout names its commit"
        );
    }
    assert_eq!(
        r.lines[0]["step"], "AGENTS.md:8",
        "the step names the file and line"
    );
}

#[test]
fn a_failing_command_fails_the_check_and_names_its_line() {
    let repo = Repo::new("red", &block(&["true", "echo boom >&2; exit 3", "true"]));
    let r = run(&repo.root, &[]);
    assert_eq!(r.code, 8, "stdout: {}\nstderr: {}", r.stdout, r.stderr);
    assert_eq!(r.lines.len(), 3, "later commands still run: {}", r.stdout);
    assert_eq!(r.lines[1]["exit_code"], 3);
    assert_eq!(
        r.lines[1]["refusal_codes"],
        serde_json::json!(["command-failed"])
    );
    assert!(
        r.lines[1]["next_actions"][0]
            .as_str()
            .unwrap()
            .contains("AGENTS.md:9")
    );
    assert!(
        r.stderr.contains("| boom"),
        "the failure shows the command's output: {}",
        r.stderr
    );
}

#[test]
fn the_check_runs_on_a_clean_checkout_not_the_working_tree() {
    let repo = Repo::new(
        "clean",
        &block(&["test ! -e untracked.txt", "grep -q 'in HEAD' committed.txt"]),
    );
    repo.write("untracked.txt", "only in the working tree\n");
    repo.write("committed.txt", "edited, not committed\n");
    let r = run(&repo.root, &[]);
    assert_eq!(
        r.code, 0,
        "uncommitted edits leaked into the checkout: {}\n{}",
        r.stdout, r.stderr
    );
    // Uncommitted edits to AGENTS.md itself are not checked either: the committed block is.
    repo.write("AGENTS.md", &block(&["false"]));
    assert_eq!(run(&repo.root, &[]).code, 0);
}

#[test]
fn the_clean_checkout_sits_under_the_repository_target_dir() {
    // rch admits only projects under its canonical root, so the clone must stay inside the repository.
    let repo = Repo::new("placed", "");
    let canon = std::fs::canonicalize(&repo.root).unwrap();
    // The block may not name check-agents-md itself (self-recursion guard), so match on `target/`.
    let want = format!("{}/target/", canon.display());
    std::fs::write(
        repo.root.join("AGENTS.md"),
        block(&[&format!(
            "case \"$(pwd -P)/\" in '{want}'*) true ;; *) echo \"checkout at $(pwd -P)\"; false ;; esac"
        )]),
    )
    .unwrap();
    repo.git(&["add", "AGENTS.md"]);
    repo.git(&[
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "commit",
        "--quiet",
        "-m",
        "placement check",
    ]);
    let r = run(&repo.root, &[]);
    assert_eq!(r.code, 0, "{}\n{}", r.stdout, r.stderr);
    assert!(
        !repo
            .root
            .join("target/check-agents-md")
            .read_dir()
            .unwrap()
            .any(|_| true),
        "the checkout is removed after the run"
    );
}

#[test]
fn a_command_past_its_timeout_is_stopped_and_fails() {
    let repo = Repo::new("timeout", &block(&["sleep 30"]));
    let r = run(&repo.root, &["--timeout-secs", "1"]);
    assert_eq!(r.code, 8, "{}\n{}", r.stdout, r.stderr);
    assert_eq!(r.lines[0]["refusal_codes"], serde_json::json!(["timeout"]));
    assert!(
        r.elapsed < Duration::from_secs(20),
        "the command's process group was not stopped: {:?}",
        r.elapsed
    );
}

#[test]
fn list_prints_the_commands_and_runs_nothing() {
    let repo = Repo::new("list", &block(&["touch ran.txt", "false"]));
    let r = run(&repo.root, &["--list"]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let cmds: Vec<&str> = r.lines[0]["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["command"].as_str().unwrap())
        .collect();
    assert_eq!(cmds, ["touch ran.txt", "false"]);
    assert!(!repo.root.join("ran.txt").exists());
}

#[test]
fn nothing_to_check_and_bad_input_are_refused() {
    let none = Repo::new("none", "# No checked block\n\n```sh\ntrue\n```\n");
    assert_eq!(
        run(&none.root, &[]).code,
        5,
        "an empty check proves nothing"
    );
    let recursive = Repo::new("recursive", &block(&["cargo xtask check-agents-md"]));
    assert_eq!(run(&recursive.root, &[]).code, 2);
    let unclosed = Repo::new("unclosed", "```sh check\ntrue\n");
    assert_eq!(run(&unclosed.root, &[]).code, 2);
    let green = Repo::new("bad-flag", &block(&["true"]));
    assert_eq!(run(&green.root, &["--timeout-secs", "0"]).code, 2);
    assert_eq!(run(&green.root, &["--bogus"]).code, 2);
    let missing = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("agents-md")
        .join("does-not-exist");
    assert_eq!(run(&missing, &[]).code, 5);
}

//! `fwaste-gaterun` (BD-028; ADR-VER-02, GATE-VERIFY-01 runner arm): the gate runner. It runs only commands
//! registered in its own home, on a clean checkout at a pinned commit, and signs a `GateRecord` that
//! `fwaste-verify record` checks offline. It ships as a binary of the `xtask` package, which the atlas (§46.2) gives
//! gate records; `fwaste-verify` stays the std-only checker with no subprocess.
//!
//! The runner's home (`--home <dir>`, else `FWASTE_GATERUN_HOME`) is its own, never the checkout's. Nothing in it
//! may be readable by other accounts:
//! - `key`: the Ed25519 signing seed, 32 bytes, mode 0600, drawn from the operating system by `init`;
//! - `runner`: the runner id the trust file names;
//! - `commands.json` (`fwaste.gaterun_commands.v1`): the registered commands. Each entry gives a command id, the gate
//!   it serves with that gate's milestone, class and rung, the argv, a timeout, and optionally `inputs`: paths inside
//!   the checkout whose digests the record binds. The milestone is one of the gate register's (`Week 1`, `M0` …
//!   `M1.5` … `standing`), and a `gate:` command's class, rung and milestone must be a row of the register
//!   (`fwaste_core::gates`, BD-008): its records could not count otherwise. A checkout never supplies a command, so the author of the code
//!   under test cannot register a weaker one (L13). A command id is `<kind>:<arg>`, one kind per verb:
//!   - `gate:<gate id>`, the gate's own command;
//!   - `ka:<KA id>`, a known-answer row (Appendix K), whose rung is `KA`;
//!   - `e2e:<name>`, a `tests/e2e/` script (ADR-VER-04);
//!   - `monitor:<name>`, a kill-criterion monitor (§51), whose class is `monitor`.
//!
//! Verbs, each printing one `FMT-ENV-1` envelope:
//! - `fwaste-gaterun init --runner <id> [--home <dir>]`: create the home (0700) and its key (0600). An existing key
//!   is never replaced.
//! - `fwaste-gaterun key [--home <dir>]`: the runner id and public key, for the operator's trust file.
//! - `fwaste-gaterun gate <gate id>`, `ka run <KA id>`, `e2e <name>` and `monitor <name>`, each taking
//!   `[--repo <path>] [--commit <sha>] [--out <dir>] [--home <dir>]`:
//!   - clone `--repo` (default `.`) at `--commit` (default the repository's `HEAD`) into a fresh checkout under the
//!     home, so uncommitted edits never reach it;
//!   - hash the registered inputs from that checkout; one that is missing, not a regular file or reached through a
//!     symbolic link stops the run before anything is written;
//!   - run the registered argv there. The log is one `input <path> <digest>` line per input, then the command's
//!     output;
//!   - sign the record into `--out` (default `<home>/records/<kind>-<arg>-<commit>-<nanoseconds since the epoch>`).
//!
//!   `e2e` gives the script a fresh run id in `FWASTE_E2E_RUN_ID`. The script passes only if it exits 0 and logs at
//!   least one ADR-VER-04 step under that run id, with every step line well formed ([`check_steps`]).
//!
//!   Exit 0 when the command passes, 4 when it fails (the record is still written and signed), 2 for usage, 5 for
//!   missing input.
//! - `fwaste-gaterun ka run --matrix <milestone> [--repo <path>] [--commit <sha>] [--home <dir>]`: every KA row
//!   registered for the milestone, in id order, at one commit, one record each (GATE-SCOPE-03's form). Exit 0 when
//!   all pass, 4 when any fails, 5 when none is registered.
//!
//! The record's toolchain is the one the checkout selects: `rustc -vV`'s version and host, and `cargo --version`.
//!
//! Does not claim:
//! - **Independence.** The runner is independent only when its home belongs to an account the author of the code
//!   cannot read, as with the sealer's own OS user (ADR-GYM-04). This build refuses a home others can read, but it
//!   cannot see who else holds the account.
//! - **Registration in dsr.** That is the owner's release registry, outside this repository.
//! - **What a KA row, script or monitor checks.** The runner binds and runs what is registered; the rows themselves
//!   are BD-024's, the scripts BD-023's and the monitors their beads'.

use ed25519_dalek::{Signer, SigningKey};
use fwaste_verify::gates::{self, LOG, LOG_KIND, RECORD, RECORD_KIND};
use fwaste_verify::{digest, utc_now};
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use fwaste_wire::envelope::{Determinism, Envelope, ExitCode, FmtEnv1, NextAction, World};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const COMMANDS_FORMAT: &str = "fwaste.gaterun_commands.v1";
pub const KEY: &str = "key";
pub const RUNNER: &str = "runner";
pub const COMMANDS: &str = "commands.json";
pub const HOME_ENV: &str = "FWASTE_GATERUN_HOME";
/// The run id an `e2e` script logs its steps under (ADR-VER-04).
pub const E2E_RUN_ID_ENV: &str = "FWASTE_E2E_RUN_ID";
/// The digest kind of a registered input's bytes: `digest("gate_input", bytes)`.
pub const INPUT_KIND: &str = "gate_input";
/// A registered command's timeout when its entry names none, and the longest one allowed.
pub const DEFAULT_TIMEOUT: u64 = 3_600;
pub const MAX_TIMEOUT: u64 = 86_400;

/// Why a verb did not run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    /// The command was wrong (exit 2).
    Usage(String),
    /// An input is missing: no home, no such commit, no lockfile (exit 5).
    Missing(String),
}

/// What a registered command is for. Its id is `<kind>:<arg>`, and each kind has its verb (ADR-VER-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `gate:<gate id>`, run by `gate <id>`.
    Gate,
    /// `ka:<KA id>`, a known-answer row, run by `ka run <id>` or `ka run --matrix <milestone>`.
    Ka,
    /// `e2e:<name>`, a `tests/e2e/` script, run by `e2e <name>`.
    E2e,
    /// `monitor:<name>`, a kill-criterion monitor, run by `monitor <name>`.
    Monitor,
}

impl Kind {
    /// The kind of a command id and its argument, when the argument is well formed for that kind: a gate id, a KA
    /// id (`KA-` and letters, digits and hyphens), or a name (lowercase letters, digits and hyphens).
    pub fn parse(id: &str) -> Option<(Kind, &str)> {
        let (kind, arg) = id.split_once(':')?;
        let name = |a: &str| {
            (1..=64).contains(&a.len())
                && a.bytes()
                    .next()
                    .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                && a.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        };
        let ka = |a: &str| {
            a.strip_prefix("KA-").is_some_and(|r| {
                (1..=60).contains(&r.len())
                    && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
        };
        let k = match kind {
            "gate" if gates::is_gate_id(arg) => Kind::Gate,
            "ka" if ka(arg) => Kind::Ka,
            "e2e" if name(arg) => Kind::E2e,
            "monitor" if name(arg) => Kind::Monitor,
            _ => return None,
        };
        gates::is_command_id(id).then_some((k, arg))
    }
}

/// A registered input: a path inside the checkout, relative and `/`-separated, with no empty, `.` or `..` component.
pub fn is_input_path(p: &str) -> bool {
    (1..=256).contains(&p.len())
        && !p.chars().any(|c| c.is_control() || c == '\\')
        && p.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

/// One registered command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    pub id: String,
    pub kind: Kind,
    pub gate: String,
    pub milestone: String,
    pub class: String,
    pub rung: String,
    pub argv: Vec<String>,
    pub timeout: Duration,
    /// Paths inside the checkout whose digests the record's `inputs` binds, in registration order.
    pub inputs: Vec<String>,
}

/// An opened runner home.
pub struct Home {
    pub dir: PathBuf,
    pub runner: String,
    pub commands: Vec<Registered>,
    key: SigningKey,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn private(path: &Path) -> Result<(), RunError> {
    let mode = std::fs::metadata(path)
        .map_err(|e| RunError::Missing(format!("{}: {e}", path.display())))?
        .permissions()
        .mode();
    if mode & 0o077 != 0 {
        return Err(RunError::Usage(format!(
            "{} has mode {:o}: a runner's home and key are readable by no other account",
            path.display(),
            mode & 0o777
        )));
    }
    Ok(())
}

/// Create a runner home at `dir` for runner `runner`, and return its public key. An existing key is never replaced.
pub fn init(dir: &Path, runner: &str) -> Result<[u8; 32], RunError> {
    if !gates::is_runner_id(runner) {
        return Err(RunError::Usage(format!(
            "--runner takes a runner id (lowercase letters, digits, '.', '_', '-'), not {runner:?}"
        )));
    }
    if dir.join(KEY).exists() {
        return Err(RunError::Usage(format!(
            "{} already holds a key; a runner key is never replaced in place (rotate by a new home and a new trust row)",
            dir.display()
        )));
    }
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(|e| RunError::Usage(format!("{}: {e}", dir.display())))?;
    private(dir)?;
    let mut seed = [0u8; 32];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut seed))
        .map_err(|e| RunError::Missing(format!("/dev/urandom: {e}")))?;
    let write = |name: &str, bytes: &[u8], mode: u32| {
        use std::io::Write;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(dir.join(name))
            .and_then(|mut f| f.write_all(bytes))
            .map_err(|e| RunError::Usage(format!("{}: {e}", dir.join(name).display())))
    };
    write(KEY, &seed, 0o600)?;
    write(RUNNER, format!("{runner}\n").as_bytes(), 0o600)?;
    if !dir.join(COMMANDS).exists() {
        let empty = json!({"commands": [], "format": COMMANDS_FORMAT});
        write(
            COMMANDS,
            &to_canonical_bytes(&empty).expect("encodes"),
            0o600,
        )?;
    }
    Ok(SigningKey::from_bytes(&seed).verifying_key().to_bytes())
}

/// Parse `commands.json`.
pub fn parse_commands(bytes: &[u8]) -> Result<Vec<Registered>, String> {
    let v: Value = from_strict_json(bytes).map_err(|e| format!("not strict JSON: {e:?}"))?;
    let o = v.as_object().ok_or("not a JSON object")?;
    let keys: BTreeSet<&str> = o.keys().map(String::as_str).collect();
    if keys != BTreeSet::from(["commands", "format"]) || o["format"] != COMMANDS_FORMAT {
        return Err(format!(
            "expected {{\"format\":\"{COMMANDS_FORMAT}\",\"commands\":[…]}}"
        ));
    }
    let mut out: Vec<Registered> = Vec::new();
    for (i, c) in o["commands"]
        .as_array()
        .ok_or("`commands` is not an array")?
        .iter()
        .enumerate()
    {
        let c = c
            .as_object()
            .ok_or_else(|| format!("commands[{i}] is not an object"))?;
        let keys: BTreeSet<&str> = c.keys().map(String::as_str).collect();
        let required = BTreeSet::from(["argv", "class", "gate", "id", "milestone", "rung"]);
        let optional = BTreeSet::from(["inputs", "timeout_secs"]);
        if !required.is_subset(&keys)
            || !keys.is_subset(&required.union(&optional).copied().collect())
        {
            return Err(format!("commands[{i}] fields {keys:?}"));
        }
        let s = |k: &str| {
            c[k].as_str()
                .ok_or_else(|| format!("commands[{i}].{k} is not a string"))
        };
        let (id, gate, milestone, class, rung) = (
            s("id")?,
            s("gate")?,
            s("milestone")?,
            s("class")?,
            s("rung")?,
        );
        if !gates::is_gate_id(gate) {
            return Err(format!("commands[{i}]: gate {gate:?} is not a gate id"));
        }
        let kind = match Kind::parse(id) {
            Some((Kind::Gate, g)) if g != gate => {
                return Err(format!("commands[{i}]: id {id:?} must be gate:{gate}"));
            }
            Some((k, _)) => k,
            None => {
                return Err(format!(
                    "commands[{i}]: id {id:?} is not gate:<gate id>, ka:<KA id>, e2e:<name> or monitor:<name>"
                ));
            }
        };
        if !fwaste_core::gates::MILESTONES.contains(&milestone) {
            return Err(format!(
                "commands[{i}]: milestone {milestone:?} is not one of {:?}",
                fwaste_core::gates::MILESTONES
            ));
        }
        if !gates::CLASSES.contains(&class) || !gates::RUNGS.contains(&rung) {
            return Err(format!("commands[{i}]: class {class:?} or rung {rung:?}"));
        }
        // A gate's own command signs that gate's records, and a record counts only when its class, rung and
        // milestone are a row of the gate register (`fwaste-verify`'s `verify_registered`, REF-536). Refuse a
        // command that could only sign records that never count.
        if kind == Kind::Gate
            && !fwaste_core::gates::rows(gate)
                .any(|r| (r.class, r.rung, r.milestone) == (class, rung, milestone))
        {
            let rows: Vec<String> = fwaste_core::gates::rows(gate)
                .map(|r| format!("{} {} {}", r.class, r.rung, r.milestone))
                .collect();
            return Err(if rows.is_empty() {
                format!("commands[{i}]: {gate} is not in the gate register (registries/gates.toml)")
            } else {
                format!(
                    "commands[{i}]: {gate} is registered as {rows:?}, not {class} {rung} {milestone}"
                )
            });
        }
        if kind == Kind::Ka && rung != "KA" {
            return Err(format!("commands[{i}]: a KA row's rung is KA, not {rung}"));
        }
        if kind == Kind::Monitor && class != "monitor" {
            return Err(format!(
                "commands[{i}]: a monitor's class is monitor, not {class}"
            ));
        }
        let inputs: Vec<String> = match c.get("inputs") {
            None => Vec::new(),
            Some(v) => v
                .as_array()
                .ok_or_else(|| format!("commands[{i}].inputs is not an array"))?
                .iter()
                .map(|p| {
                    p.as_str()
                        .filter(|p| is_input_path(p))
                        .map(String::from)
                        .ok_or_else(|| {
                            format!("commands[{i}].inputs holds {p}, not a relative path inside the checkout")
                        })
                })
                .collect::<Result<_, _>>()?,
        };
        if inputs.iter().collect::<BTreeSet<_>>().len() != inputs.len() {
            return Err(format!("commands[{i}].inputs names a path twice"));
        }
        let argv: Vec<String> = c["argv"]
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or_else(|| format!("commands[{i}].argv is not a non-empty array"))?
            .iter()
            .map(|a| {
                a.as_str()
                    .map(String::from)
                    .ok_or_else(|| format!("commands[{i}].argv holds a non-string"))
            })
            .collect::<Result<_, _>>()?;
        let timeout = match c.get("timeout_secs") {
            None => DEFAULT_TIMEOUT,
            Some(t) => t
                .as_u64()
                .filter(|t| (1..=MAX_TIMEOUT).contains(t))
                .ok_or_else(|| format!("commands[{i}].timeout_secs is not 1..={MAX_TIMEOUT}"))?,
        };
        if out.iter().any(|r| r.id == id) {
            return Err(format!("{id} is registered twice"));
        }
        out.push(Registered {
            id: id.into(),
            kind,
            gate: gate.into(),
            milestone: milestone.into(),
            class: class.into(),
            rung: rung.into(),
            argv,
            timeout: Duration::from_secs(timeout),
            inputs,
        });
    }
    Ok(out)
}

/// Open the runner home at `dir`: it and its key must be private, the key 32 bytes, the runner id and commands valid.
pub fn open_home(dir: &Path) -> Result<Home, RunError> {
    if !dir.is_dir() {
        return Err(RunError::Missing(format!(
            "no runner home at {}; create one with `fwaste-gaterun init --runner <id> --home <dir>`",
            dir.display()
        )));
    }
    private(dir)?;
    private(&dir.join(KEY))?;
    let read = |name: &str| {
        std::fs::read(dir.join(name))
            .map_err(|e| RunError::Missing(format!("{}: {e}", dir.join(name).display())))
    };
    let seed: [u8; 32] = read(KEY)?
        .try_into()
        .map_err(|_| RunError::Usage(format!("{}: a key is 32 bytes", dir.join(KEY).display())))?;
    let runner = String::from_utf8(read(RUNNER)?)
        .unwrap_or_default()
        .trim()
        .to_string();
    if !gates::is_runner_id(&runner) {
        return Err(RunError::Usage(format!(
            "{}: not a runner id",
            dir.join(RUNNER).display()
        )));
    }
    let commands = parse_commands(&read(COMMANDS)?)
        .map_err(|e| RunError::Usage(format!("{}: {e}", dir.join(COMMANDS).display())))?;
    Ok(Home {
        dir: dir.to_path_buf(),
        runner,
        commands,
        key: SigningKey::from_bytes(&seed),
    })
}

impl Home {
    pub fn public_key(&self) -> [u8; 32] {
        self.key.verifying_key().to_bytes()
    }
}

/// A signed record, written.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub out: PathBuf,
    /// `digest("gate_record", record.json)`.
    pub record: String,
    pub body: Value,
    pub passed: bool,
    /// For an `e2e` script: the run id it was given and the ADR-VER-04 steps it logged under it.
    pub e2e: Option<(String, usize)>,
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}

/// Run registered gate `gate` on a clean checkout of `repo` at `commit` (default its `HEAD`), and write the signed
/// record into `out` (default under the home).
/// `gate <id>`: run the gate's registered command (`gate:<id>`).
pub fn run_gate(
    home: &Home,
    gate: &str,
    repo: &Path,
    commit: Option<&str>,
    out: Option<&Path>,
) -> Result<Outcome, RunError> {
    if !gates::is_gate_id(gate) {
        return Err(RunError::Usage(format!(
            "a gate id such as GATE-VERIFY-01, not {gate:?}"
        )));
    }
    run_registered(home, &format!("gate:{gate}"), repo, commit, out)
}

fn resolve_commit(repo: &Path, commit: Option<&str>) -> Result<String, RunError> {
    match commit {
        Some(c) if gates::is_commit(c) => Ok(c.to_string()),
        Some(c) => Err(RunError::Usage(format!(
            "--commit takes a full commit id, not {c:?}"
        ))),
        None => git(repo, &["rev-parse", "HEAD"])
            .map_err(|e| RunError::Missing(format!("{}: no HEAD: {e}", repo.display()))),
    }
}

/// `ka run --matrix <milestone>`: every KA row registered for the milestone, in id order, at one commit.
pub fn run_matrix(
    home: &Home,
    milestone: &str,
    repo: &Path,
    commit: Option<&str>,
) -> Result<Vec<Outcome>, RunError> {
    let mut rows: Vec<&Registered> = home
        .commands
        .iter()
        .filter(|c| c.kind == Kind::Ka && c.milestone == milestone)
        .collect();
    if rows.is_empty() {
        return Err(RunError::Missing(format!(
            "no KA row is registered for {milestone} in {}",
            home.dir.join(COMMANDS).display()
        )));
    }
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    let commit = resolve_commit(repo, commit)?;
    rows.iter()
        .map(|c| run_registered(home, &c.id, repo, Some(&commit), None))
        .collect()
}

/// Run the command registered as `id` (`<kind>:<arg>`) on a clean checkout and sign its record.
pub fn run_registered(
    home: &Home,
    id: &str,
    repo: &Path,
    commit: Option<&str>,
    out: Option<&Path>,
) -> Result<Outcome, RunError> {
    let Some(cmd) = home.commands.iter().find(|c| c.id == id) else {
        return Err(RunError::Usage(format!(
            "{id} is not registered in {}; the runner runs registered commands only, never one a checkout supplies",
            home.dir.join(COMMANDS).display()
        )));
    };
    let commit = resolve_commit(repo, commit)?;
    let label = id.replace(':', "-");
    let out = out.map_or_else(
        || {
            home.dir
                .join("records")
                .join(format!("{label}-{commit}-{}", nanos()))
        },
        Path::to_path_buf,
    );
    if out.exists() && std::fs::read_dir(&out).map_or(true, |mut d| d.next().is_some()) {
        return Err(RunError::Usage(format!(
            "{} is not empty; a record is never written over",
            out.display()
        )));
    }
    // A clean checkout at the pinned commit, under the home: the repository's working tree never reaches it.
    let work = home.dir.join("work").join(format!("{label}-{}", nanos()));
    std::fs::create_dir_all(work.parent().expect("work has a parent"))
        .map_err(|e| RunError::Usage(format!("{}: {e}", work.display())))?;
    let src = repo
        .canonicalize()
        .map_err(|e| RunError::Missing(format!("{}: {e}", repo.display())))?;
    let result = (|| {
        let parent = work.parent().expect("work has a parent");
        let name = work
            .file_name()
            .and_then(|n| n.to_str())
            .expect("work has a name");
        git(
            parent,
            &[
                "clone",
                "--quiet",
                "--no-hardlinks",
                "--no-checkout",
                src.to_str().unwrap_or("."),
                name,
            ],
        )
        .map_err(|e| RunError::Missing(format!("cloning {}: {e}", repo.display())))?;
        git(&work, &["checkout", "--quiet", "--detach", &commit]).map_err(|e| {
            RunError::Missing(format!("{} holds no commit {commit}: {e}", repo.display()))
        })?;
        let head = git(&work, &["rev-parse", "HEAD"]).map_err(RunError::Missing)?;
        if head != commit {
            return Err(RunError::Missing(format!(
                "the checkout is at {head}, not {commit}"
            )));
        }
        let lock = std::fs::read(work.join("Cargo.lock")).map_err(|e| {
            RunError::Missing(format!("the checkout at {commit} has no Cargo.lock, so its dependency closure is unknown: {e}"))
        })?;
        let toolchain = toolchain(&work)?;
        // Inputs are read from the checkout before anything is written: a missing one stops the run.
        let mut preamble = String::new();
        let mut inputs = BTreeSet::new();
        for p in &cmd.inputs {
            let bytes = read_input(&work, p).map_err(|e| {
                RunError::Missing(format!("input {p} in the checkout at {commit}: {e}"))
            })?;
            let d = digest(INPUT_KIND, &bytes);
            preamble.push_str(&format!("input {p} {d}\n"));
            inputs.insert(d);
        }
        let run_id =
            (cmd.kind == Kind::E2e).then(|| format!("{label}-{}-{}", &commit[..12], nanos()));
        std::fs::create_dir_all(&out)
            .map_err(|e| RunError::Usage(format!("{}: {e}", out.display())))?;
        let mut result = run_logged(cmd, &work, &out.join(LOG), &preamble, run_id.as_deref())?;
        let log =
            std::fs::read(out.join(LOG)).map_err(|e| RunError::Missing(format!("{LOG}: {e}")))?;
        let e2e = run_id.map(|r| {
            let steps = check_steps(&String::from_utf8_lossy(&log), &r);
            if result["kind"] == "pass"
                && let Err(why) = &steps
            {
                result = json!({"kind": "fail", "detail": format!("e2e: {why}")});
            }
            (r, steps.unwrap_or(0))
        });
        let body = json!({
            "at": utc_now(),
            "checkout": commit,
            "class": cmd.class,
            "closure": digest("cargo_lock", &lock),
            "command": cmd.id,
            "format": gates::RECORD_FORMAT,
            "gate": cmd.gate,
            "inputs": inputs,
            "log": digest(LOG_KIND, &log),
            "milestone": cmd.milestone,
            "result": result,
            "rung": cmd.rung,
            "runner": home.runner,
            "toolchain": toolchain,
        });
        let msg = gates::signing_message(&body).map_err(RunError::Usage)?;
        let sig = home.key.sign(&msg);
        let record = json!({
            "attestation": {"alg": gates::ALG, "key": hex(&home.public_key()), "sig": hex(&sig.to_bytes())},
            "body": body,
        });
        let bytes = to_canonical_bytes(&record).expect("a record encodes");
        std::fs::write(out.join(RECORD), &bytes)
            .map_err(|e| RunError::Usage(format!("{RECORD}: {e}")))?;
        Ok(Outcome {
            out: out.clone(),
            record: digest(RECORD_KIND, &bytes),
            passed: record["body"]["result"]["kind"] == "pass",
            body: record["body"].clone(),
            e2e,
        })
    })();
    // The checkout is the runner's own scratch; the record and log are what it keeps.
    let _ = std::fs::remove_dir_all(&work);
    result
}

/// The toolchain the checkout selects (a `rust-toolchain.toml` in it applies): rustc's version line and host, and
/// cargo's version line.
fn toolchain(dir: &Path) -> Result<String, RunError> {
    let run = |prog: &str, args: &[&str]| {
        Command::new(prog)
            .args(args)
            .current_dir(dir)
            .stdin(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let rustc = run("rustc", &["-vV"])
        .ok_or_else(|| RunError::Missing("`rustc -vV` did not run in the checkout".into()))?;
    let cargo = run("cargo", &["--version"])
        .ok_or_else(|| RunError::Missing("`cargo --version` did not run in the checkout".into()))?;
    let version = rustc.lines().next().unwrap_or("").trim();
    let host = rustc
        .lines()
        .find_map(|l| l.strip_prefix("host: "))
        .unwrap_or("")
        .trim();
    let cargo = cargo.lines().next().unwrap_or("").trim();
    let t = format!("{version}; host {host}; {cargo}");
    if version.is_empty()
        || host.is_empty()
        || cargo.is_empty()
        || t.len() > 200
        || t.chars().any(char::is_control)
    {
        return Err(RunError::Missing(format!(
            "the checkout's toolchain identity is unreadable: {t:?}"
        )));
    }
    Ok(t)
}

/// A registered input's bytes from the checkout. No component may be a symbolic link, so an input never leaves it.
fn read_input(work: &Path, rel: &str) -> Result<Vec<u8>, String> {
    let mut p = work.to_path_buf();
    for c in rel.split('/') {
        p.push(c);
        let m = std::fs::symlink_metadata(&p).map_err(|e| e.to_string())?;
        if m.file_type().is_symlink() {
            return Err(format!("{c} is a symbolic link"));
        }
    }
    if !std::fs::symlink_metadata(&p)
        .map_err(|e| e.to_string())?
        .is_file()
    {
        return Err("not a regular file".into());
    }
    std::fs::read(&p).map_err(|e| e.to_string())
}

/// ADR-VER-04's check on an `e2e` log: the number of step lines logged under `run_id`.
///
/// A step line is a JSON object, alone on its line or embedded in it, with a `run_id` or a `step`. Every one must
/// carry this run's id (a step under another id is a stale or borrowed log) and be well formed: a non-empty `step`
/// and `command`, an integer `exit_code`, an `envelope_digest` of the form `sha256:<64 hex>`, a non-negative
/// integer `duration_ms`, and `refusal_codes` and `next_actions` as arrays of strings. At least one step must be
/// logged. A step's own exit code may be non-zero: a step that expects a refusal exits 4.
pub fn check_steps(log: &str, run_id: &str) -> Result<usize, String> {
    let mut n = 0;
    for (i, line) in log.lines().enumerate() {
        let (Some(a), Some(b)) = (line.find('{'), line.rfind('}')) else {
            continue;
        };
        if b < a {
            continue;
        }
        let Ok(Value::Object(o)) = serde_json::from_str::<Value>(&line[a..=b]) else {
            continue;
        };
        if !o.contains_key("run_id") && !o.contains_key("step") {
            continue;
        }
        let at = i + 1;
        if o.get("run_id").and_then(Value::as_str) != Some(run_id) {
            return Err(format!(
                "log line {at} is a step under run id {}, not this run's {run_id}",
                o.get("run_id")
                    .map_or_else(|| "(none)".into(), Value::to_string)
            ));
        }
        let text = |k: &str| {
            o.get(k)
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty())
        };
        let strings = |k: &str| {
            o.get(k)
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().all(Value::is_string))
        };
        let digest_ok = o
            .get("envelope_digest")
            .and_then(Value::as_str)
            .and_then(|d| d.strip_prefix("sha256:"))
            .is_some_and(|h| {
                h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            });
        let bad: Vec<&str> = [
            ("step", text("step")),
            ("command", text("command")),
            ("exit_code", o.get("exit_code").is_some_and(|v| v.is_i64())),
            ("envelope_digest", digest_ok),
            (
                "duration_ms",
                o.get("duration_ms").is_some_and(Value::is_u64),
            ),
            ("refusal_codes", strings("refusal_codes")),
            ("next_actions", strings("next_actions")),
        ]
        .into_iter()
        .filter(|(_, ok)| !ok)
        .map(|(k, _)| k)
        .collect();
        if !bad.is_empty() {
            return Err(format!(
                "log line {at} (step {}) lacks a well-formed {}",
                o.get("step")
                    .map_or_else(|| "(none)".into(), Value::to_string),
                bad.join(", ")
            ));
        }
        n += 1;
    }
    if n == 0 {
        return Err(format!(
            "no ADR-VER-04 step was logged under run id {run_id}"
        ));
    }
    Ok(n)
}

/// Run `cmd` in `dir` with `preamble` and then its stdout and stderr written to `log`, killing it at its timeout.
/// An `e2e` script gets `run_id` in `FWASTE_E2E_RUN_ID`. The command's result.
fn run_logged(
    cmd: &Registered,
    dir: &Path,
    log: &Path,
    preamble: &str,
    run_id: Option<&str>,
) -> Result<Value, RunError> {
    let mut file = std::fs::File::create(log)
        .map_err(|e| RunError::Usage(format!("{}: {e}", log.display())))?;
    file.write_all(preamble.as_bytes())
        .map_err(|e| RunError::Usage(format!("{}: {e}", log.display())))?;
    let err = file
        .try_clone()
        .map_err(|e| RunError::Usage(format!("{}: {e}", log.display())))?;
    let mut command = Command::new(&cmd.argv[0]);
    command
        .args(&cmd.argv[1..])
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::from(err));
    if let Some(r) = run_id {
        command.env(E2E_RUN_ID_ENV, r);
    }
    let mut child = command
        .spawn()
        .map_err(|e| RunError::Missing(format!("{}: {e}", cmd.argv[0])))?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Ok(match status.code() {
                    Some(0) => json!({"kind": "pass"}),
                    Some(n) => json!({"kind": "fail", "detail": format!("exit status {n}")}),
                    None => json!({"kind": "fail", "detail": "terminated by a signal"}),
                });
            }
            Ok(None) if started.elapsed() >= cmd.timeout => {
                // Only the child this runner started is signalled.
                let _ = child.kill();
                let _ = child.wait();
                return Ok(json!({
                    "kind": "fail",
                    "detail": format!("timed out after {} s and was stopped", cmd.timeout.as_secs()),
                }));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => {
                return Err(RunError::Missing(format!(
                    "waiting for {}: {e}",
                    cmd.argv[0]
                )));
            }
        }
    }
}

fn envelope(
    verb: &str,
    ok: bool,
    exit: ExitCode,
    result: Option<Value>,
    next: Vec<NextAction>,
) -> Envelope {
    Envelope {
        fmt: FmtEnv1,
        ok,
        exit,
        verb: verb.to_string(),
        world: World::Sim,
        mandate: None,
        principal: None,
        plan_digest: None,
        as_of: utc_now(),
        determinism: Determinism::Bitwise,
        result,
        refusals: Vec::new(),
        next_actions: next,
        receipts: Vec::new(),
        no_claim: NoClaimFlags::NONE,
    }
}

pub const USAGE: &str = "usage: fwaste-gaterun init --runner <id> [--home <dir>] | key [--home <dir>] | \
                         gate <gate id> | ka run <KA id> | e2e <name> | monitor <name>, each with [--repo <path>] \
                         [--commit <sha>] [--out <dir>] [--home <dir>] | \
                         ka run --matrix <milestone> [--repo <path>] [--commit <sha>] [--home <dir>]";

fn flags<'a>(
    args: &'a [String],
    allowed: &[&str],
) -> Result<std::collections::BTreeMap<&'a str, &'a str>, String> {
    let mut out = std::collections::BTreeMap::new();
    for pair in args.chunks(2) {
        let [flag, value] = pair else {
            return Err(format!("{} takes a value; {USAGE}", pair[0]));
        };
        if !allowed.contains(&flag.as_str()) {
            return Err(format!("unknown flag {flag}; {USAGE}"));
        }
        if out.insert(flag.as_str(), value.as_str()).is_some() {
            return Err(format!("{flag} given twice"));
        }
    }
    Ok(out)
}

/// Run `fwaste-gaterun` on its arguments (without the program name): the envelope to print and the exit code.
pub fn cli(args: &[String]) -> (Envelope, i32) {
    let fail = |verb: &str, e: RunError| {
        let (exit, why) = match e {
            RunError::Usage(w) => (ExitCode::Usage, w),
            RunError::Missing(w) => (ExitCode::MissingInput, w),
        };
        (
            envelope(verb, false, exit, None, vec![NextAction::human(&why)]),
            i32::from(exit.code()),
        )
    };
    let run = |verb: &str, id: String, what: &str, rest: &[String]| {
        if Kind::parse(&id).is_none() {
            return fail(
                verb,
                RunError::Usage(format!("{what}, not {id:?}; {USAGE}")),
            );
        }
        match flags(rest, &["--repo", "--commit", "--out", "--home"]) {
            Ok(f) => run_cli(verb, &id, &f).unwrap_or_else(|e| fail(verb, e)),
            Err(e) => fail(verb, RunError::Usage(e)),
        }
    };
    let (verb, rest) = match args.split_first() {
        Some((v, rest)) if v == "init" => ("gaterun.init", rest),
        Some((v, rest)) if v == "key" => ("gaterun.key", rest),
        Some((v, [id, rest @ ..])) if v == "gate" => {
            return run(
                "gaterun.gate",
                format!("gate:{id}"),
                "a gate id such as GATE-VERIFY-01",
                rest,
            );
        }
        Some((v, [r, m, milestone, rest @ ..])) if v == "ka" && r == "run" && m == "--matrix" => {
            return match flags(rest, &["--repo", "--commit", "--home"]) {
                Ok(f) => matrix_cli(milestone, &f).unwrap_or_else(|e| fail("gaterun.ka.matrix", e)),
                Err(e) => fail("gaterun.ka.matrix", RunError::Usage(e)),
            };
        }
        Some((v, [r, id, rest @ ..])) if v == "ka" && r == "run" => {
            return run(
                "gaterun.ka.run",
                format!("ka:{id}"),
                "a KA id such as KA-WST-61",
                rest,
            );
        }
        Some((v, [name, rest @ ..])) if v == "e2e" => {
            return run(
                "gaterun.e2e",
                format!("e2e:{name}"),
                "an e2e script name such as bd-027",
                rest,
            );
        }
        Some((v, [name, rest @ ..])) if v == "monitor" => {
            return run(
                "gaterun.monitor",
                format!("monitor:{name}"),
                "a monitor name such as lambda-flip",
                rest,
            );
        }
        _ => return fail("gaterun", RunError::Usage(USAGE.into())),
    };
    let allowed: &[&str] = if verb == "gaterun.init" {
        &["--runner", "--home"]
    } else {
        &["--home"]
    };
    let f = match flags(rest, allowed) {
        Ok(f) => f,
        Err(e) => return fail(verb, RunError::Usage(e)),
    };
    let home = match home_dir(&f) {
        Ok(h) => h,
        Err(e) => return fail(verb, e),
    };
    let done = if verb == "gaterun.init" {
        match f.get("--runner") {
            None => Err(RunError::Usage(format!(
                "init needs --runner <id>; {USAGE}"
            ))),
            Some(r) => init(&home, r).map(|k| (r.to_string(), k)),
        }
    } else {
        open_home(&home).map(|h| (h.runner.clone(), h.public_key()))
    };
    match done {
        Ok((runner, key)) => {
            let result = json!({"kind": "report", "report": "runner_key", "runner": runner, "key": hex(&key),
                "trust_row": {"runner": runner, "key": hex(&key), "from": "<from>", "until": "<until>"}});
            (
                envelope(verb, true, ExitCode::Ok, Some(result), Vec::new()),
                0,
            )
        }
        Err(e) => fail(verb, e),
    }
}

fn home_dir(f: &std::collections::BTreeMap<&str, &str>) -> Result<PathBuf, RunError> {
    match f.get("--home") {
        Some(h) => Ok(PathBuf::from(h)),
        None => std::env::var_os(HOME_ENV)
            .map(PathBuf::from)
            .ok_or_else(|| {
                RunError::Usage(format!(
                    "no runner home: pass --home <dir> or set {HOME_ENV}"
                ))
            }),
    }
}

/// One record's summary in an envelope.
fn summary(o: &Outcome) -> Value {
    let mut v = json!({
        "kind": "report",
        "report": "gate_record",
        "record": o.record,
        "out": o.out.display().to_string(),
        "command": o.body["command"],
        "gate": o.body["gate"],
        "checkout": o.body["checkout"],
        "result": o.body["result"],
        "counts": o.passed,
    });
    if let Some((run_id, steps)) = &o.e2e {
        v["run_id"] = json!(run_id);
        v["steps"] = json!(steps);
    }
    v
}

fn run_cli(
    verb: &str,
    id: &str,
    f: &std::collections::BTreeMap<&str, &str>,
) -> Result<(Envelope, i32), RunError> {
    let home = open_home(&home_dir(f)?)?;
    let repo = PathBuf::from(f.get("--repo").copied().unwrap_or("."));
    let o = run_registered(
        &home,
        id,
        &repo,
        f.get("--commit").copied(),
        f.get("--out").map(Path::new),
    )?;
    let result = summary(&o);
    if o.passed {
        Ok((
            envelope(verb, true, ExitCode::Ok, Some(result), Vec::new()),
            0,
        ))
    } else {
        let why = format!(
            "{id} failed on {}; the signed record and its log are in {}",
            o.body["checkout"].as_str().unwrap_or(""),
            o.out.display()
        );
        let exit = ExitCode::EvidenceInsufficient;
        Ok((
            envelope(
                verb,
                false,
                exit,
                Some(result),
                vec![NextAction::human(&why)],
            ),
            i32::from(exit.code()),
        ))
    }
}

fn matrix_cli(
    milestone: &str,
    f: &std::collections::BTreeMap<&str, &str>,
) -> Result<(Envelope, i32), RunError> {
    let home = open_home(&home_dir(f)?)?;
    let repo = PathBuf::from(f.get("--repo").copied().unwrap_or("."));
    let rows = run_matrix(&home, milestone, &repo, f.get("--commit").copied())?;
    let failed: Vec<&str> = rows
        .iter()
        .filter(|o| !o.passed)
        .map(|o| o.body["command"].as_str().unwrap_or(""))
        .collect();
    let result = json!({
        "kind": "report",
        "report": "ka_matrix",
        "milestone": milestone,
        "records": rows.iter().map(summary).collect::<Vec<_>>(),
        "passed": rows.len() - failed.len(),
        "failed": failed.len(),
    });
    if failed.is_empty() {
        return Ok((
            envelope(
                "gaterun.ka.matrix",
                true,
                ExitCode::Ok,
                Some(result),
                Vec::new(),
            ),
            0,
        ));
    }
    let why = format!(
        "{} failed; each signed record and its log are under {}",
        failed.join(", "),
        home.dir.join("records").display()
    );
    let exit = ExitCode::EvidenceInsufficient;
    Ok((
        envelope(
            "gaterun.ka.matrix",
            false,
            exit,
            Some(result),
            vec![NextAction::human(&why)],
        ),
        i32::from(exit.code()),
    ))
}

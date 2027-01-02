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
//! - `fwaste-gaterun gate <gate id> [--arm <name>]`, `ka run <KA id>`, `e2e <name>` and `monitor <name>`, each taking
//!   `[--repo <path>] [--commit <sha>] [--out <dir>] [--home <dir>] [--plan | --candidate <digest>]`:
//!   - `--plan` returns the candidate digest without launching the registered program or signing.
//!     With `--candidate`, match it before starting. The offline verifier checks the same digest.
//!   - clone `--repo` (default `.`) at `--commit` (default the repository's `HEAD`) into a fresh checkout under the
//!     home, so uncommitted edits never reach it;
//!   - hash the registered inputs from that checkout; one that is missing, not a regular file or reached through a
//!     symbolic link stops the run before anything is written;
//!   - run the registered argv there. The log is one `input <path> <digest>` line per input, then the command's
//!     output;
//!   - sign the record into `--out` (default `<home>/records/<kind>-<arg>-<commit>-<nanoseconds since the epoch>`).
//!
//!   `e2e` gives the script a fresh run id in `FWASTE_E2E_RUN_ID`. The script passes only if it exits 0 and logs at
//!   exactly the registered `steps` under that run id, with checked stdout from each step. The step
//!   harness saves those bytes under the scratch checkout's private Git directory until signing.
//!
//!   Exit 0 when the command passes, 4 when it fails (the record is still written and signed), 2 for usage, 5 for
//!   missing input.
//! - `fwaste-gaterun ka run --matrix <milestone> [--repo <path>] [--commit <sha>] [--home <dir>]`: every KA row
//!   registered for the milestone, in id order, at one commit, one record each. Exit 4 for failed commands or
//!   outstanding evidence, 5 for no registrations. M1 also checks the assignments at that same commit.
//!   A passing subset with missing K.5 registrations gives exit 8. A report cannot grant offline verification.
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
use fwaste_verify::e2e::ExpectedStep;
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

mod holdout;
mod locks;
mod matrix;
mod steps;
mod week1;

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
    /// An approved plan has changed before execution or publication (REF-539).
    Unapproved(String),
    /// The selected day-one inputs are absent or disagree with the bundle.
    Capture(fwaste_core::RefCode, String),
    /// The retained Michigan release is missing, backdated or unauthorized.
    Holdout(fwaste_core::RefCode, &'static str),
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
    /// Checkout and named runner inputs in the order bound by the record.
    pub inputs: Vec<String>,
    /// A legacy entry remains readable, but cannot run an e2e script without its independent expectations.
    pub steps: Vec<ExpectedStep>,
}

/// A checked invocation borrows its program and arguments together from
/// one registration. Neither comes from the caller's command id.
struct Invocation<'a> {
    executable: &'a Path,
    arguments: &'a [String],
}

/// Empty arguments are valid. The OS cannot launch an empty program or
/// pass embedded NULs. Preserve all other argument boundaries verbatim.
fn registered_argv(argv: &[String]) -> Result<Invocation<'_>, &'static str> {
    let Some((program, arguments)) = argv.split_first() else {
        return Err("missing executable");
    };
    if program.is_empty() {
        return Err("empty executable");
    }
    if argv.iter().any(|arg| arg.contains('\0')) {
        return Err("NUL in program or argument");
    }
    Ok(Invocation {
        executable: Path::new(program),
        arguments,
    })
}

/// An opened runner home.
pub struct Home {
    pub dir: PathBuf,
    pub runner: String,
    commands: Vec<Registered>,
    registration: String,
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
        let optional = BTreeSet::from(["inputs", "timeout_secs", "steps"]);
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
        if (kind == Kind::Gate || week1::uses_mirror(id) || id == "e2e:bd-018")
            && !gates::record_rows(gate, id)
                .any(|r| (r.class, r.rung, r.milestone) == (class, rung, milestone))
        {
            let rows: Vec<String> = gates::record_rows(gate, id)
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
        registered_argv(&argv).map_err(|why| format!("commands[{i}].argv: {why}"))?;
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
        let steps = match c.get("steps") {
            None => Vec::new(),
            Some(_) if kind != Kind::E2e => {
                return Err(format!("commands[{i}]: steps belong to e2e commands"));
            }
            Some(value) => {
                let steps = fwaste_verify::e2e::expectations(value)
                    .map_err(|why| format!("commands[{i}].steps: {why}"))?;
                ExpectedStep::check_task(id, &steps)
                    .map_err(|why| format!("commands[{i}].steps: {why}"))?;
                steps
            }
        };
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
            steps,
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
    let raw = read(COMMANDS)?;
    let commands = parse_commands(&raw)
        .map_err(|e| RunError::Usage(format!("{}: {e}", dir.join(COMMANDS).display())))?;
    Ok(Home {
        dir: dir.to_path_buf(),
        runner,
        commands,
        registration: digest("gate_commands", &raw),
        key: SigningKey::from_bytes(&seed),
    })
}

impl Home {
    pub fn public_key(&self) -> [u8; 32] {
        self.key.verifying_key().to_bytes()
    }

    /// The approved registrations are immutable after opening the private
    /// runner home. A caller can select an id but supplies no program or flags.
    pub fn commands(&self) -> &[Registered] {
        &self.commands
    }

    fn registered(&self, id: &str) -> Result<&Registered, RunError> {
        let Some(cmd) = self.commands().iter().find(|c| c.id == id) else {
            return Err(RunError::Usage(format!(
                "{id} is not registered in {}; the runner runs registered commands only, never one a checkout supplies",
                self.dir.join(COMMANDS).display()
            )));
        };
        if cmd.kind == Kind::E2e && cmd.steps.is_empty() {
            return Err(RunError::Usage(format!(
                "{id} has no registered steps. Register the ordered ADR-VER-04 expectations in the runner home."
            )));
        }
        Ok(cmd)
    }

    fn command(&self, id: &str) -> Result<(&Registered, Command), RunError> {
        let cmd = self.registered(id)?;
        let approved = registered_argv(&cmd.argv)
            .map_err(|why| RunError::Usage(format!("{}: {why}", cmd.id)))?;
        let mut command = Command::new(approved.executable);
        command.args(approved.arguments);
        Ok((cmd, command))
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
    run_selected(home, id, repo, commit, out, None)
}

/// A plan and a run resolve their inputs through the same fresh checkout.
fn with_checkout<T>(
    home: &Home,
    repo: &Path,
    commit: &str,
    id: &str,
    visit: impl FnOnce(&Path) -> Result<T, RunError>,
) -> Result<T, RunError> {
    let label = id.replace(':', "-");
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
        git(&work, &["checkout", "--quiet", "--detach", commit]).map_err(|e| {
            RunError::Missing(format!("{} holds no commit {commit}: {e}", repo.display()))
        })?;
        let head = git(&work, &["rev-parse", "HEAD"]).map_err(RunError::Missing)?;
        if head != commit {
            return Err(RunError::Missing(format!(
                "the checkout is at {head}, not {commit}"
            )));
        }
        visit(&work)
    })();
    // The checkout is the runner's own scratch; the record and log are what it keeps.
    let _ = std::fs::remove_dir_all(&work);
    result
}

#[derive(PartialEq)]
struct Candidate {
    body: serde_json::Map<String, Value>,
    signer: String,
    dependency_locks: locks::Locks,
    capture: Option<week1::Capture>,
    input_files: Value,
    preamble: String,
}

impl Candidate {
    fn id(&self) -> Result<String, RunError> {
        gates::candidate_digest(&self.body, &self.signer).map_err(RunError::Usage)
    }
}

fn candidate(
    home: &Home,
    cmd: &Registered,
    repo: &Path,
    work: &Path,
    commit: &str,
    bound: bool,
) -> Result<Candidate, RunError> {
    let (closure, dependency_locks) = locks::closure(work)?;
    let policy = read_input(&home.dir, COMMANDS).map_err(RunError::Missing)?;
    if digest("gate_commands", &policy) != home.registration {
        return Err(RunError::Missing(
            "The command registration changed. Reopen the runner home and select a fresh plan."
                .into(),
        ));
    }
    let manifest = input_manifest(cmd, work, commit, &home.dir)?;
    let capture = week1::verify(cmd, repo, work, &manifest)?;
    let mut inputs = BTreeSet::new();
    let mut preamble = String::new();
    for (path, d) in &manifest {
        preamble.push_str(&format!("input {path} {d}\n"));
        inputs.insert(d.clone());
    }
    if bound || cmd.kind == Kind::E2e {
        preamble.push_str(&format!("registration {}\n", home.registration));
    }
    // The v1 body carries a set of digests. Bind the ordered paths too, including repeated
    // content and the independently owned command policy. The candidate binds the signer.
    if bound {
        let bytes = to_canonical_bytes(&json!({
            "registration":home.registration, "files":manifest
        }))
        .map_err(|e| RunError::Usage(e.to_string()))?;
        let named = digest("gate_input_manifest", &bytes);
        preamble.push_str(&format!("manifest {named}\n"));
        inputs.insert(named);
    }
    let body = json!({
        "checkout": commit, "class": cmd.class, "closure": closure,
        "command": cmd.id, "format": gates::RECORD_FORMAT, "gate": cmd.gate,
        "inputs": inputs, "milestone": cmd.milestone, "rung": cmd.rung,
        "runner": home.runner, "toolchain": toolchain(work)?,
    });
    let Value::Object(body) = body else {
        unreachable!("a fixed object")
    };
    Ok(Candidate {
        body,
        signer: hex(&home.public_key()),
        dependency_locks,
        capture,
        input_files: json!(manifest),
        preamble,
    })
}

fn run_selected(
    home: &Home,
    id: &str,
    repo: &Path,
    commit: Option<&str>,
    out: Option<&Path>,
    expected: Option<&str>,
) -> Result<Outcome, RunError> {
    let (cmd, mut command) = home.command(id)?;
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
    with_checkout(home, repo, &commit, id, |work| {
        let selected = candidate(home, cmd, repo, work, &commit, expected.is_some())?;
        if let Some(approved) = expected
            && approved != selected.id()?
        {
            return Err(RunError::Unapproved("The selected checkout, runner, registration, toolchain or inputs differ from the approved plan. No command ran.".into()));
        }
        let preamble = &selected.preamble;
        command
            .stdin(Stdio::null())
            .env_remove(holdout::KNOWN)
            .env_remove(holdout::SHA)
            .env_remove(week1::SOURCE)
            .env_remove("FWASTE_MIRROR");
        if let Some(capture) = &selected.capture {
            command.env(week1::SOURCE, &capture.source);
        }
        if week1::uses_mirror(id) {
            if expected.is_none() {
                return Err(RunError::Unapproved("Approve the selected inputs and the runner's bin/fwaste-mirror with --plan before replay.".into()));
            }
            week1::select_mirror(&mut command, &home.dir, work, &selected.input_files)?;
        }
        if cmd.kind == Kind::E2e {
            fwaste_verify::e2e::scenarios::check_selection(
                id,
                &cmd.gate,
                &cmd.milestone,
                &cmd.argv,
                &cmd.inputs,
                &cmd.steps,
            )
            .map_err(RunError::Unapproved)?;
        }
        if id == holdout::ID {
            holdout::load(&home.dir)?.select(&mut command, &selected.input_files)?;
        }
        let run_id =
            (cmd.kind == Kind::E2e).then(|| format!("{label}-{}-{}", &commit[..12], nanos()));
        if run_id.is_some() {
            steps::prepare(work, &mut command)?;
        }
        std::fs::create_dir_all(&out)
            .map_err(|e| RunError::Usage(format!("{}: {e}", out.display())))?;
        let mut result = run_logged(
            command,
            cmd.timeout,
            work,
            &out.join(LOG),
            preamble,
            run_id.as_deref(),
        )?;
        let log =
            std::fs::read(out.join(LOG)).map_err(|e| RunError::Missing(format!("{LOG}: {e}")))?;
        let e2e = run_id.map(|r| {
            let steps = steps::check(cmd, work, &log, preamble, &r);
            if result["kind"] == "pass"
                && let Err(why) = &steps
            {
                result = json!({"kind": "fail", "detail": format!("e2e: {why}")});
            }
            (r, steps.unwrap_or(0))
        });
        // Never attest a moving candidate. Keep the attempted log for diagnosis and leave the
        // record absent, so a new run can use a fresh output without replacing evidence.
        if git(work, &["rev-parse", "HEAD"]).as_deref() != Ok(commit.as_str())
            || git(work, &["status", "--porcelain=v1", "--untracked-files=no"]).as_deref() != Ok("")
            || !log.starts_with(preamble.as_bytes())
            || candidate(home, cmd, repo, work, &commit, expected.is_some())? != selected
        {
            return Err(RunError::Missing("The checkout, toolchain, dependency lock, input manifest or registration changed. Restore the approved inputs and run again with a fresh output.".into()));
        }
        // Use the final outcome, including any failed step validation.
        let passed = result["kind"] == "pass";
        let mut body = Value::Object(selected.body);
        body["at"] = json!(utc_now());
        body["log"] = json!(digest(LOG_KIND, &log));
        body["result"] = result;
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
            passed,
            body: record["body"].clone(),
            e2e,
        })
    })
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

fn input_manifest<'a>(
    cmd: &'a Registered,
    work: &Path,
    commit: &str,
    home: &Path,
) -> Result<Vec<(&'a str, String)>, RunError> {
    let release = (cmd.id == holdout::ID)
        .then(|| holdout::load(home))
        .transpose()?;
    cmd.inputs
        .iter()
        .map(|path| {
            if let Some((_, hash)) = release
                .as_ref()
                .and_then(|r| r.files.iter().find(|(name, _)| *name == path.as_str()))
            {
                return Ok((path.as_str(), hash.clone()));
            }
            if week1::uses_mirror(&cmd.id) && path == week1::MIRROR {
                let bytes = week1::mirror_bytes(home)?;
                return Ok((path.as_str(), digest(INPUT_KIND, &bytes)));
            }
            let bytes = read_input(work, path).map_err(|e| {
                RunError::Missing(format!("input {path} in the checkout at {commit}: {e}"))
            })?;
            let hash = digest(INPUT_KIND, &bytes);
            fwaste_verify::e2e::scenarios::texas::check_input(&cmd.id, path, &hash)
                .map_err(RunError::Unapproved)?;
            Ok((path.as_str(), hash))
        })
        .collect()
}

/// Inspect every component, including the last. Only a genuinely missing
/// path can be absent from the lock set. Never follow a dangling link.
fn checked_file(root: &Path, rel: &str) -> Result<Option<PathBuf>, String> {
    let mut p = root.to_path_buf();
    let mut components = rel.split('/').peekable();
    while let Some(c) = components.next() {
        p.push(c);
        let m = match std::fs::symlink_metadata(&p) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        if m.file_type().is_symlink() {
            return Err(format!("{c} is a symbolic link"));
        }
        if components.peek().is_none() && !m.is_file() {
            return Err("not a regular file".into());
        }
    }
    Ok(Some(p))
}

fn read_input(work: &Path, rel: &str) -> Result<Vec<u8>, String> {
    let p = checked_file(work, rel)?.ok_or_else(|| format!("{rel} is missing"))?;
    std::fs::read(p).map_err(|e| e.to_string())
}

/// ADR-VER-04's log schema lives in the verifier, one definition for the runner and every reader of a log.
pub use fwaste_verify::e2e::{check_steps, next_action_ok};

/// Run `cmd` in `dir` with `preamble` and then its stdout and stderr written to `log`, killing it at its timeout.
/// An `e2e` script gets `run_id` in `FWASTE_E2E_RUN_ID`. The command's result.
fn run_logged(
    mut command: Command,
    timeout: Duration,
    dir: &Path,
    log: &Path,
    preamble: &str,
    run_id: Option<&str>,
) -> Result<Value, RunError> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut file = std::fs::File::create(log)
        .map_err(|e| RunError::Usage(format!("{}: {e}", log.display())))?;
    file.write_all(preamble.as_bytes())
        .map_err(|e| RunError::Usage(format!("{}: {e}", log.display())))?;
    let err = file
        .try_clone()
        .map_err(|e| RunError::Usage(format!("{}: {e}", log.display())))?;
    command
        .current_dir(dir)
        .stdout(Stdio::from(file))
        .stderr(Stdio::from(err));
    if let Some(r) = run_id {
        command.env(E2E_RUN_ID_ENV, r);
    }
    let mut child = command
        .spawn()
        .map_err(|e| RunError::Missing(format!("{program}: {e}")))?;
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
            Ok(None) if started.elapsed() >= timeout => {
                // Only the child this runner started is signalled.
                let _ = child.kill();
                let _ = child.wait();
                return Ok(json!({
                    "kind": "fail",
                    "detail": format!("timed out after {} s and was stopped", timeout.as_secs()),
                }));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => {
                return Err(RunError::Missing(format!("waiting for {program}: {e}")));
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
                         gate <gate id> [--arm <name>] | ka run <KA id> | e2e <name> | monitor <name>, each with [--repo <path>] \
                         [--commit <sha>] [--plan | --candidate <digest>] [--out <dir>] [--home <dir>] | \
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
            RunError::Capture(code, why) => {
                let refusal = fwaste_core::Refusal::new(code, why).with_arg("<src>", "BD-000");
                return (
                    refusal.envelope(verb, &utc_now()),
                    i32::from(refusal.exit().code()),
                );
            }
            RunError::Holdout(code, why) => {
                let refusal = fwaste_core::Refusal::new(code, why)
                    .with_arg("<src>", "mi.rswl")
                    .with_arg("<u>", "internal_t3_isolated_lane");
                return (
                    refusal.envelope(verb, &utc_now()),
                    i32::from(refusal.exit().code()),
                );
            }
            RunError::Unapproved(why) => {
                let refusal = fwaste_core::Refusal::new(fwaste_core::RefCode::Ref539, why);
                return (
                    refusal.envelope(verb, &utc_now()),
                    i32::from(refusal.exit().code()),
                );
            }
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
        // Inspect flag positions only. A value that happens to equal --plan stays a value.
        let mut args = rest.to_vec();
        let plan = if let Some(pos) = rest.chunks(2).position(|pair| pair[0] == "--plan") {
            args.remove(pos * 2);
            true
        } else {
            false
        };
        let mut allowed = vec!["--repo", "--commit", "--home"];
        if !plan {
            allowed.extend(["--out", "--candidate"]);
        }
        if id.starts_with("gate:") {
            allowed.push("--arm");
        }
        match flags(&args, &allowed) {
            Ok(f) => run_cli(verb, &id, &f, plan).unwrap_or_else(|e| fail(verb, e)),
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

/// The runner owns one registration per id. The selector confirms the row
/// already bound by the signed class, rung and milestone. It never enters argv.
fn checked_arm(cmd: &Registered, requested: Option<&str>) -> Result<Option<String>, RunError> {
    if cmd.kind != Kind::Gate {
        return Ok(None);
    }
    let mut rows = gates::record_rows(&cmd.gate, &cmd.id).filter(|row| {
        row.class == cmd.class && row.rung == cmd.rung && row.milestone == cmd.milestone
    });
    let (Some(row), None) = (rows.next(), rows.next()) else {
        return Err(RunError::Usage(format!(
            "{} must identify one registered gate row",
            cmd.id
        )));
    };
    let arm = row
        .arm
        .map(|name| name.to_ascii_lowercase().replace([' ', '.'], "-"));
    if let Some(wanted) = requested
        && arm.as_deref() != Some(wanted)
    {
        let remedy = match &arm {
            Some(a) => format!("this registration requires --arm {a}"),
            None => "this gate has no arm, omit --arm".to_owned(),
        };
        return Err(RunError::Usage(format!(
            "{} cannot run arm {wanted:?}, {remedy}",
            cmd.gate
        )));
    }
    Ok(arm)
}

fn run_cli(
    verb: &str,
    id: &str,
    f: &std::collections::BTreeMap<&str, &str>,
    plan: bool,
) -> Result<(Envelope, i32), RunError> {
    let home = open_home(&home_dir(f)?)?;
    let cmd = home.registered(id)?;
    let arm = checked_arm(cmd, f.get("--arm").copied())?;
    let repo = PathBuf::from(f.get("--repo").copied().unwrap_or("."));
    if plan {
        let commit = resolve_commit(&repo, f.get("--commit").copied())?;
        let selection = with_checkout(&home, &repo, &commit, id, |work| {
            candidate(&home, cmd, &repo, work, &commit, true)
        })?;
        let digest = selection.id()?;
        let mut result = json!({
            "kind":"report", "report":"gate_plan", "candidate":selection.body,
            "key":selection.signer, "registration":home.registration, "input_files":selection.input_files,
            "dependency_locks":selection.dependency_locks,
            "steps":cmd.steps.len(), "executed":false
        });
        if let Some(arm) = arm {
            result["arm"] = json!(arm);
        }
        if let Some(capture) = selection.capture {
            result["retained_capture"] = capture.summary;
        }
        if cmd.kind == Kind::E2e {
            result["expected_steps"] = cmd.steps.iter().map(ExpectedStep::to_json).collect();
            if let Err(why) = fwaste_verify::e2e::scenarios::check_selection(
                &cmd.id,
                &cmd.gate,
                &cmd.milestone,
                &cmd.argv,
                &cmd.inputs,
                &cmd.steps,
            ) {
                result["scenario_mismatch"] = json!(why);
            }
        }
        let mut env = envelope(verb, true, ExitCode::Ok, Some(result), Vec::new());
        env.plan_digest = Some(digest);
        return Ok((env, 0));
    }
    let expected = f.get("--candidate").copied();
    let o = run_selected(
        &home,
        id,
        &repo,
        f.get("--commit").copied(),
        f.get("--out").map(Path::new),
        expected,
    )?;
    let mut result = summary(&o);
    if let Some(arm) = arm {
        result["arm"] = json!(arm);
    }
    let (exit, next) = if o.passed {
        (ExitCode::Ok, Vec::new())
    } else {
        let why = format!(
            "{id} failed on {}; the signed record and its log are in {}",
            o.body["checkout"].as_str().unwrap_or(""),
            o.out.display()
        );
        (
            ExitCode::EvidenceInsufficient,
            vec![NextAction::human(&why)],
        )
    };
    let mut env = envelope(verb, o.passed, exit, Some(result), next);
    env.plan_digest = expected.map(str::to_owned);
    Ok((env, i32::from(exit.code())))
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
    let mut result = json!({
        "kind": "report",
        "report": "ka_matrix",
        "milestone": milestone,
        "records": rows.iter().map(summary).collect::<Vec<_>>(),
        "passed": rows.len() - failed.len(),
        "failed": failed.len(),
    });
    let mut separate_requirements = false;
    if milestone == "M1" {
        // HEAD can move while the rows run. Read K.5 from the exact revision they ran on.
        let commit = rows
            .first()
            .and_then(|r| r.body["checkout"].as_str())
            .ok_or_else(|| RunError::Missing("no recorded matrix checkout".into()))?;
        let assessment = with_checkout(&home, &repo, commit, "matrix-M1", |work| {
            Ok(matrix::m1(work, &rows))
        })?;
        let problem = match assessment {
            Ok(coverage) => {
                result["coverage"] = coverage.report;
                separate_requirements = coverage.separate_requirements;
                coverage.mismatch
            }
            Err(r) => Some(r),
        };
        if let Some(r) = problem {
            let mut issue = r.to_wire();
            // A valid plan alone says nothing about registrations in this home.
            if r.code == fwaste_core::RefCode::Ref541 {
                issue.next = NextAction::human(&format!(
                    "Have the runner operator compare the M1 registrations with K.5 and the active KA register at {commit}. Resolve the listed differences before rerunning the matrix."
                ));
            }
            // A failed command still returns 4 with all the signed outcomes. If all
            // commands passed, a broken or incomplete assignment stops the aggregate.
            if failed.is_empty() {
                let mut env = envelope(
                    "gaterun.ka.matrix",
                    false,
                    r.exit(),
                    Some(result),
                    vec![issue.next.clone()],
                );
                env.refusals.push(issue);
                return Ok((env, i32::from(r.exit().code())));
            }
            result["assignment_error"] = json!(issue);
        }
    }
    if failed.is_empty() && !separate_requirements {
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
    let why = if failed.is_empty() {
        "Review the separate accounting, oracle and per-verb assignments in K.5 and obtain their verified records before claiming M1.".to_string()
    } else {
        format!(
            "{} failed. Check each signed record and log under {} and rerun the failed rows.",
            failed.join(", "),
            home.dir.join("records").display()
        )
    };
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

#[test]
fn documented_gate_selectors_belong_to_exactly_one_registered_row() {
    use fwaste_core::gates::GATES;
    let selectors = [
        ("GATE-DECIDE-01", "M0", "m0-arm"),
        ("GATE-DECIDE-01", "M1", "m1-arm"),
        ("GATE-TWIN-09", "M0", "m0-arm"),
        ("GATE-TWIN-09", "M1", "m1-arm"),
        ("GATE-MKT-01", "M1", "m1-arm"),
        ("GATE-MKT-01", "M2", "m2-arm"),
        ("GATE-TWIN-03", "M1.5", "registration"),
        ("GATE-TWIN-03", "M2", "m2-scoring"),
        ("GATE-GYM-04", "M1", "m1-arm"),
        ("GATE-GYM-04", "M1.5", "m1-5-arm"),
        ("GATE-AGENT-01", "M1", "dry-run"),
        ("GATE-AGENT-01", "M2", "exit"),
        ("GATE-FIELD-02", "standing", "checkpoints-1-and-2"),
        ("GATE-FIELD-02", "M1", "m1-checkpoint"),
    ];
    assert_eq!(
        GATES.iter().filter(|g| g.arm.is_some()).count(),
        selectors.len()
    );
    for row in GATES {
        let spec = json!({"format": COMMANDS_FORMAT, "commands":[{
            "id":format!("gate:{}", row.id), "gate":row.id, "class":row.class,
            "rung":row.rung, "milestone":row.milestone, "argv":["cmp","a","b"]
        }]});
        let entries = parse_commands(spec.to_string().as_bytes()).unwrap();
        let cmd = &entries[0];
        let expected = selectors
            .iter()
            .find(|(id, milestone, _)| row.id == *id && row.milestone == *milestone)
            .map(|(_, _, arm)| *arm);
        assert_eq!(expected.is_some(), row.arm.is_some(), "{}", row.id);
        assert_eq!(checked_arm(cmd, None).unwrap().as_deref(), expected);
        for (_, _, arm) in selectors {
            assert_eq!(
                checked_arm(cmd, Some(arm)).is_ok(),
                expected == Some(arm),
                "{} {} {arm}",
                row.id,
                row.milestone
            );
        }
    }
}

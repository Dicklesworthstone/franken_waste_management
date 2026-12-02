//! `fwaste-gaterun` (BD-028; ADR-VER-02, GATE-VERIFY-01 runner arm): the gate runner. It runs only commands
//! registered in its own home, on a clean checkout at a pinned commit, and signs a `GateRecord` that
//! `fwaste-verify record` checks offline. It ships as a binary of the `xtask` package, which the atlas (§46.2) gives
//! gate records; `fwaste-verify` stays the std-only checker with no subprocess.
//!
//! The runner's home (`--home <dir>`, else `FWASTE_GATERUN_HOME`) is its own, never the checkout's. Nothing in it
//! may be readable by other accounts:
//! - `key`: the Ed25519 signing seed, 32 bytes, mode 0600, drawn from the operating system by `init`;
//! - `runner`: the runner id the trust file names;
//! - `commands.json` (`fwaste.gaterun_commands.v1`): the registered commands. Each entry gives a gate's id, milestone,
//!   class, rung, argv and timeout. A checkout never supplies a command, so the author of the code under test cannot
//!   register a weaker one (L13).
//!
//! Verbs, each printing one `FMT-ENV-1` envelope:
//! - `fwaste-gaterun init --runner <id> [--home <dir>]`: create the home (0700) and its key (0600). An existing key
//!   is never replaced.
//! - `fwaste-gaterun key [--home <dir>]`: the runner id and public key, for the operator's trust file.
//! - `fwaste-gaterun gate <id> [--repo <path>] [--commit <sha>] [--out <dir>] [--home <dir>]`:
//!   - clone `--repo` (default `.`) at `--commit` (default the repository's `HEAD`) into a fresh checkout under the
//!     home, so uncommitted edits never reach it;
//!   - run the registered argv there, with its output as the log;
//!   - sign the record into `--out` (default `<home>/records/<gate>-<commit>-<nanoseconds since the epoch>`).
//!
//!   Exit 0 when the gate passes, 4 when it fails (the record is still written and signed), 2 for usage, 5 for
//!   missing input.
//!
//! Does not claim:
//! - **Independence.** The runner is independent only when its home belongs to an account the author of the code
//!   cannot read, as with the sealer's own OS user (ADR-GYM-04). This build refuses a home others can read, but it
//!   cannot see who else holds the account.
//! - **Everything else BD-028 owns.** Not here yet: `ka run`, `e2e` and `monitor`, input manifests in `inputs`, a
//!   toolchain identity beyond `rustc --version`, and registration in dsr.

use ed25519_dalek::{Signer, SigningKey};
use fwaste_verify::gates::{self, LOG, LOG_KIND, RECORD, RECORD_KIND};
use fwaste_verify::{digest, utc_now};
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use fwaste_wire::envelope::{Determinism, Envelope, ExitCode, FmtEnv1, NextAction, World};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::Read;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const COMMANDS_FORMAT: &str = "fwaste.gaterun_commands.v1";
pub const KEY: &str = "key";
pub const RUNNER: &str = "runner";
pub const COMMANDS: &str = "commands.json";
pub const HOME_ENV: &str = "FWASTE_GATERUN_HOME";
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

/// One registered command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    pub id: String,
    pub gate: String,
    pub milestone: String,
    pub class: String,
    pub rung: String,
    pub argv: Vec<String>,
    pub timeout: Duration,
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
        let allowed = BTreeSet::from([
            "argv",
            "class",
            "gate",
            "id",
            "milestone",
            "rung",
            "timeout_secs",
        ]);
        if !keys.is_subset(&allowed) || keys.len() < allowed.len() - 1 {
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
        if !gates::is_gate_id(gate) || id != format!("gate:{gate}") {
            return Err(format!("commands[{i}]: id {id:?} must be gate:<gate id>"));
        }
        if milestone.len() != 2
            || !milestone.starts_with('M')
            || !milestone.as_bytes()[1].is_ascii_digit()
        {
            return Err(format!("commands[{i}]: milestone {milestone:?}"));
        }
        if !gates::CLASSES.contains(&class) || !gates::RUNGS.contains(&rung) {
            return Err(format!("commands[{i}]: class {class:?} or rung {rung:?}"));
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
            gate: gate.into(),
            milestone: milestone.into(),
            class: class.into(),
            rung: rung.into(),
            argv,
            timeout: Duration::from_secs(timeout),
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
    let id = format!("gate:{gate}");
    let Some(cmd) = home.commands.iter().find(|c| c.id == id) else {
        return Err(RunError::Usage(format!(
            "{id} is not registered in {}; the runner runs registered commands only, never one a checkout supplies",
            home.dir.join(COMMANDS).display()
        )));
    };
    let commit = match commit {
        Some(c) if gates::is_commit(c) => c.to_string(),
        Some(c) => {
            return Err(RunError::Usage(format!(
                "--commit takes a full commit id, not {c:?}"
            )));
        }
        None => git(repo, &["rev-parse", "HEAD"])
            .map_err(|e| RunError::Missing(format!("{}: no HEAD: {e}", repo.display())))?,
    };
    let out = out.map_or_else(
        || {
            home.dir
                .join("records")
                .join(format!("{gate}-{commit}-{}", nanos()))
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
    let work = home.dir.join("work").join(format!("{gate}-{}", nanos()));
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
        let toolchain = Command::new("rustc")
            .arg("--version")
            .current_dir(&work)
            .stdin(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|t| !t.is_empty())
            .ok_or_else(|| {
                RunError::Missing("`rustc --version` did not run in the checkout".into())
            })?;
        std::fs::create_dir_all(&out)
            .map_err(|e| RunError::Usage(format!("{}: {e}", out.display())))?;
        let result = run_logged(cmd, &work, &out.join(LOG))?;
        let log =
            std::fs::read(out.join(LOG)).map_err(|e| RunError::Missing(format!("{LOG}: {e}")))?;
        let body = json!({
            "at": utc_now(),
            "checkout": commit,
            "class": cmd.class,
            "closure": digest("cargo_lock", &lock),
            "command": cmd.id,
            "format": gates::RECORD_FORMAT,
            "gate": cmd.gate,
            "inputs": [],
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
        })
    })();
    // The checkout is the runner's own scratch; the record and log are what it keeps.
    let _ = std::fs::remove_dir_all(&work);
    result
}

/// Run `cmd` in `dir` with stdout and stderr both written to `log`, killing it at its timeout. The gate result.
fn run_logged(cmd: &Registered, dir: &Path, log: &Path) -> Result<Value, RunError> {
    let file = std::fs::File::create(log)
        .map_err(|e| RunError::Usage(format!("{}: {e}", log.display())))?;
    let err = file
        .try_clone()
        .map_err(|e| RunError::Usage(format!("{}: {e}", log.display())))?;
    let mut child = Command::new(&cmd.argv[0])
        .args(&cmd.argv[1..])
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::from(err))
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

pub const USAGE: &str = "usage: fwaste-gaterun init --runner <id> [--home <dir>] | fwaste-gaterun key [--home <dir>] | \
                         fwaste-gaterun gate <id> [--repo <path>] [--commit <sha>] [--out <dir>] [--home <dir>]";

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
    let (verb, rest) = match args.split_first() {
        Some((v, rest)) if v == "init" => ("gaterun.init", rest),
        Some((v, rest)) if v == "key" => ("gaterun.key", rest),
        Some((v, [id, rest @ ..])) if v == "gate" => {
            match flags(rest, &["--repo", "--commit", "--out", "--home"]) {
                Ok(f) => return gate_cli(id, &f).unwrap_or_else(|e| fail("gaterun.gate", e)),
                Err(e) => return fail("gaterun.gate", RunError::Usage(e)),
            }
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

fn gate_cli(
    id: &str,
    f: &std::collections::BTreeMap<&str, &str>,
) -> Result<(Envelope, i32), RunError> {
    let home = open_home(&home_dir(f)?)?;
    let repo = PathBuf::from(f.get("--repo").copied().unwrap_or("."));
    let o = run_gate(
        &home,
        id,
        &repo,
        f.get("--commit").copied(),
        f.get("--out").map(Path::new),
    )?;
    let result = json!({
        "kind": "report",
        "report": "gate_record",
        "record": o.record,
        "out": o.out.display().to_string(),
        "gate": o.body["gate"],
        "checkout": o.body["checkout"],
        "result": o.body["result"],
        "counts": o.passed,
    });
    if o.passed {
        Ok((
            envelope("gaterun.gate", true, ExitCode::Ok, Some(result), Vec::new()),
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
                "gaterun.gate",
                false,
                exit,
                Some(result),
                vec![NextAction::human(&why)],
            ),
            i32::from(exit.code()),
        ))
    }
}

//! `fwaste-sealer`, the sealer's own binary (BD-020), run under the sealer's OS user. `witness` is the exception:
//! the agent account runs it to show it cannot read the store. Each call prints one JSON document; the exit codes
//! are §12's. A refusal prints its `FMT-ENV-1` envelope.

use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::TxTime;
use fwaste_sealer::SealerError;
use fwaste_sealer::store::SealedStore;
use fwaste_sealer::witness::witness;
use fwaste_wire::envelope::NextAction;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: &str = "usage: fwaste-sealer init --store DIR
       fwaste-sealer draw --store DIR --family F --request sha256:HEX
       fwaste-sealer replay --store DIR --family F --index N
       fwaste-sealer seal-marks --store DIR --input PRIVATE_FILE --out RECEIPT_DIR
       fwaste-sealer replay-marks --store DIR --bundle RECEIPT_DIR --receipt sha256:HEX
       fwaste-sealer open-world --store DIR --input PRIVATE_FILE --out RECEIPT_DIR
       fwaste-sealer replay-world --store DIR --bundle RECEIPT_DIR --receipt sha256:HEX
       fwaste-sealer witness --store DIR";

type Flags = BTreeMap<String, String>;

fn parse(argv: &[String]) -> Result<(String, Flags), SealerError> {
    let (verb, rest) = argv
        .split_first()
        .ok_or_else(|| SealerError::Usage(USAGE.into()))?;
    let mut flags = Flags::new();
    let mut it = rest.iter();
    while let Some(f) = it.next() {
        let name = f
            .strip_prefix("--")
            .ok_or_else(|| SealerError::Usage(format!("unexpected {f:?}\n{USAGE}")))?;
        let v = it
            .next()
            .ok_or_else(|| SealerError::Usage(format!("--{name} needs a value")))?;
        if flags.insert(name.to_string(), v.clone()).is_some() {
            return Err(SealerError::Usage(format!("--{name} given twice")));
        }
    }
    Ok((verb.clone(), flags))
}

fn run(verb: &str, flags: &Flags) -> Result<(Value, u8), SealerError> {
    let allowed: &[&str] = match verb {
        "init" | "witness" => &["store"],
        "draw" => &["store", "family", "request"],
        "replay" => &["store", "family", "index"],
        "seal-marks" | "open-world" => &["store", "input", "out"],
        "replay-marks" | "replay-world" => &["store", "bundle", "receipt"],
        _ => {
            return Err(SealerError::Usage(format!(
                "unknown verb {verb:?}\n{USAGE}"
            )));
        }
    };
    if let Some(k) = flags.keys().find(|k| !allowed.contains(&k.as_str())) {
        return Err(SealerError::Usage(format!(
            "{verb} takes no --{k}\n{USAGE}"
        )));
    }
    let get = |k: &str| {
        flags
            .get(k)
            .map(String::as_str)
            .ok_or_else(|| SealerError::Usage(format!("{verb} needs --{k}\n{USAGE}")))
    };
    let store = PathBuf::from(get("store")?);
    Ok(match verb {
        "init" => {
            SealedStore::init(&store)?;
            (json!({"ok": true, "store": store.display().to_string()}), 0)
        }
        "draw" => {
            let b = SealedStore::open(&store)?.draw(get("family")?, get("request")?)?;
            (json!({"ok": true, "block": b.id(), "receipt": b}), 0)
        }
        "seal-marks" | "replay-marks" => {
            // Establish access before looking up any evaluator file, receipt or block.
            let s = SealedStore::open(&store)?;
            let pin = if verb == "seal-marks" {
                s.seal_marks(get("input")?.as_ref(), get("out")?.as_ref())?
            } else {
                s.replay_marks(get("bundle")?.as_ref(), get("receipt")?)?.0
            };
            (
                json!({"ok":true,"block":pin.block,"receipt_digest":pin.receipt_digest}),
                0,
            )
        }
        "open-world" | "replay-world" => {
            let s = SealedStore::open(&store)?;
            let pin = if verb == "open-world" {
                s.open_world(get("input")?.as_ref(), get("out")?.as_ref())?
            } else {
                s.replay_world(get("bundle")?.as_ref(), get("receipt")?)?.0
            };
            (
                json!({
                    "ok": true,
                    "world": pin.world,
                    "block": pin.block,
                    "truth_digest": pin.truth_digest,
                    "receipt_digest": pin.receipt_digest
                }),
                0,
            )
        }
        "replay" => {
            let s = SealedStore::open(&store)?;
            let family = get("family")?;
            let index: u64 = get("index")?
                .parse()
                .map_err(|_| SealerError::Usage("--index is a non-negative integer".into()))?;
            let b = s
                .draws()?
                .into_iter()
                .find(|b| b.family == family && b.index == index)
                .ok_or_else(|| {
                    SealerError::Usage(format!("no block sb-{family}-{index} in this store"))
                })?;
            let seed = s.replay(&b)?;
            (
                json!({"ok": true, "block": b.id(), "commitment": seed.commitment()}),
                0,
            )
        }
        _ => {
            let w = witness(&store);
            let code = if w.sealed { 0 } else { 8 };
            (json!({"ok": w.sealed, "witness": w}), code)
        }
    })
}

fn as_of() -> String {
    let s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    TxTime::from_unix_seconds(i64::try_from(s).unwrap_or(0))
        .to_rfc3339()
        .unwrap_or_else(|| "1970-01-01T00:00:00Z".into())
}

fn report_refusal(verb: &str, refusal: &Refusal) -> ExitCode {
    let mut env = refusal.envelope(&format!("sealer.{verb}"), &as_of());
    // A real directory name can look like a template slot. Keep the refusal
    // even when the wire format cannot represent the public check as argv.
    if refusal.code == RefCode::Ref605
        && refusal.args.iter().any(|(key, _)| key == "<path>")
        && let ([action], [item]) = (env.next_actions.as_mut_slice(), env.refusals.as_mut_slice())
        && action.check().is_err()
    {
        *action = NextAction::human(
            "Run fwaste-verify bundle with the public receipt directory as one argument. Then replay with the original store and saved receipt digest.",
        );
        item.next = action.clone();
    }
    let Ok(mut line) = env.to_canonical_bytes() else {
        eprintln!("fwaste-sealer: could not encode the refusal");
        return ExitCode::FAILURE;
    };
    line.push(b'\n');
    if std::io::stdout().write_all(&line).is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::from(env.exit.code())
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let verb = argv.first().cloned().unwrap_or_default();
    let (doc, code) = match parse(&argv).and_then(|(v, flags)| run(&v, &flags)) {
        Ok(x) => x,
        Err(SealerError::Refused(r)) => return report_refusal(&verb, &r),
        Err(e) => (json!({"ok": false, "error": e.to_string()}), e.exit()),
    };
    println!("{doc}");
    ExitCode::from(code)
}

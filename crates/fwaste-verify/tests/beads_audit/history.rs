//! The gate inventory and the closure reader must agree on the same signed directory.
use super::*;

pub(super) const QUAL: &str = "GATE-SUB-QUAL-01";
pub(super) const SAFE: &str = "GATE-SUB-SAFE-01";
pub(super) const BOTH: &str = "GATE-SUB-QUAL-01, GATE-SUB-SAFE-01";

pub(super) fn body(p: &Planted, name: &str) -> Value {
    let raw = std::fs::read(p.records.join(name).join(RECORD)).unwrap();
    serde_json::from_slice::<Value>(&raw).unwrap()["body"].clone()
}

pub(super) fn pass(p: &Planted, name: &str, gate: &str) -> String {
    let id = record(
        &p.records,
        name,
        gate,
        &format!("gate:{gate}"),
        json!({"kind":"pass"}),
        RUNNER_SEED,
    );
    format!("gate_record:{id}")
}

fn audit_cli(p: &Planted, step: &str) -> (i32, Envelope) {
    verify(
        step,
        &[
            "beads",
            "audit",
            s(&p.root.join("complete.jsonl")),
            "--root",
            s(&p.root),
            "--records",
            s(&p.records),
            "--trust",
            s(&p.trust_file),
        ],
    )
}

#[test]
fn a_checkout_cannot_combine_locks_or_toolchains() {
    let p = planted();
    let q = pass(&p, "qual", QUAL);
    let s = pass(&p, "safe", SAFE);
    let other = |field: &str, value: &str| {
        let mut b = body(&p, "qual");
        b[field] = json!(value);
        format!("gate_record:{}", signed(&p.records, field, b, RUNNER_SEED))
    };
    let different_lock = digest("cargo_lock", b"other lock");
    let different_tool = "rustc 1.96.0 (stable) x86_64-unknown-linux-gnu";
    let lock = other("closure", &different_lock);
    let tool = other("toolchain", different_tool);
    let found = judge(
        &p,
        &[
            ("BD-1", BOTH, false, format!("{q} {s}")),
            ("BD-2", BOTH, false, format!("{lock} {s}")),
            ("BD-3", BOTH, false, format!("{s} {tool}")),
            ("BD-4", BOTH, false, format!("{s} {tool} {q} {lock} {q}")),
            ("BD-5", BOTH, false, format!("{s} {lock}")),
        ],
    );
    assert!(found["BD-1"].stands());
    assert_eq!(found["BD-1"], found["BD-4"]);
    assert_eq!(found["BD-2"], found["BD-5"]);
    for (id, mismatch) in [("BD-2", different_lock.as_str()), ("BD-3", different_tool)] {
        assert!(matches!(&found[id], Standing::Unsupported { why } if
            why.contains(QUAL) && why.contains(SAFE) && why.contains(mismatch)));
    }
    let (exit, env) = audit_cli(&p, "mixed-builds");
    assert_eq!(exit, 8);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-537");
    assert_eq!(env.refusals[0].evidence.len(), 3);
    let view = gates::gates_view(Some("M0"), Some((&p.records, &trust()))).unwrap();
    let builds = view["candidates"].as_array().unwrap();
    assert_eq!(builds.len(), 3);
    for build in builds {
        let missing = build["missing"].as_array().unwrap();
        assert!(!missing.contains(&json!(QUAL)));
        let selected = build["closure"] == body(&p, "qual")["closure"]
            && build["toolchain"] == body(&p, "qual")["toolchain"];
        assert_eq!(missing.contains(&json!(SAFE)), !selected);
    }
}

#[test]
fn uncited_reruns_and_same_second_conflicts_withhold_a_pass() {
    let p = planted();
    let original = pass(&p, "qual", QUAL);
    bundle(&p.root, "BD-012", &archived("BD-012"), None);
    let rows = [
        ("BD-1", QUAL, false, original.clone()),
        ("BD-012", QUAL, true, "evidence/bootstrap/BD-012/".into()),
    ];
    let run = |name: &str, second: u8, result: Value| {
        let mut b = body(&p, "qual");
        b["at"] = json!(format!("2027-01-15T08:00:{second:02}Z"));
        b["result"] = result;
        signed(&p.records, name, b, RUNNER_SEED)
    };
    let credited = || {
        let v = gates::gates_view(Some("M0"), Some((&p.records, &trust()))).unwrap();
        let row = v["gates"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["gate"] == QUAL)
            .unwrap();
        row["records"].clone()
    };
    let fail = || json!({"kind":"fail", "detail":"rerun failed"});
    let tied = run("same-second", 0, fail());
    let found = judge(&p, &rows);
    for id in ["BD-1", "BD-012"] {
        assert!(
            matches!(&found[id], Standing::Unsupported { why } if why.contains(&tied) && why.contains(QUAL))
        );
    }
    assert_eq!(credited(), json!([]));
    let newer = run("later", 1, fail());
    let found = judge(&p, &rows);
    assert!(
        matches!(&found["BD-1"], Standing::Unsupported { why } if why.contains(&newer) && why.contains("superseded"))
    );
    let (exit, refusal) = audit_cli(&p, "uncited-failure");
    assert_eq!(exit, 8);
    assert_eq!(refusal.refusals[0].code, "FWASTE-REF-537");
    assert_eq!(refusal.refusals[0].evidence.len(), 2);
    let recovered = run("later-success", 2, json!({"kind":"pass"}));
    let found = judge(&p, &rows);
    assert!(!found["BD-1"].stands(), "a new record needs a new citation");
    assert!(
        found["BD-012"].stands(),
        "a successful rerun restores a provisional bundle"
    );
    assert_eq!(credited(), json!([recovered]));
    let rows = [(
        "BD-1",
        QUAL,
        false,
        format!("{original} gate_record:{recovered}"),
    )];
    assert!(judge(&p, &rows)["BD-1"].stands());
    let (exit, accepted) = audit_cli(&p, "current-pass");
    assert_eq!(exit, 0);
    let result = accepted.result.unwrap();
    let row = &result["closures"][0];
    assert_eq!(row["records"][0]["record"], recovered);
    for field in ["checkout", "closure", "toolchain"] {
        assert_eq!(row[field], body(&p, "later-success")[field]);
    }
    run("self", 2, json!({"kind":"pass_self_verified"}));
    assert!(!judge(&p, &rows)["BD-1"].stands());
    assert_eq!(credited(), json!([]));
}

//! BD-024: the known-answer register `registries/ka.toml` (plan Appendix K, ADR-VER-06, §60.3).
//!
//! - The register holds every Appendix K row and revision, word for word, and its lock holds every part.
//! - A locked part edited or removed is FWASTE-REF-538; an inconsistent register (a broken rule, an unlocked part,
//!   an undefined or stale reference) is FWASTE-REF-541. Each planted defect below is refused with its code.
//! - The smoke rows whose module exists run from their fixtures: KA-WST-01, 02, 03 and 66 against `fwaste-core`'s
//!   units (K.5: `fwaste-core::units`), and KA-WST-60, 61, 61b, 61c and 62 through the E124 card of
//!   `fwaste quote special` (BD-084a). Each selects the revision it was written for, so a correction stops it.
//!
//! - The ingest fixtures cross the process boundary through the same selector as
//!   the §57.12 matrix. Their execution belongs to tests/e2e/bd-024.
//! - KA-WST-80, 81 and 91 exercise separate mass and carbon accounts, volume billing and a synthetic ticket replay.
//!
//! - KA-WST-05 and 06 use the same surveyed year for the whole site and the constructed cell. Only the
//!   display assertions round the annual volumes and the construction window.
//!
//! Each test prints one ADR-VER-04 step line.

use fwaste_cli::special;
use fwaste_core::CoreError;
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::{AnnualRate, YearBasis, YearHours};
use fwaste_core::units::{
    MassUnit, Moisture, MoistureBasis, SourceQuantity, UG_PER_KG, UG_PER_LB, UG_PER_ST, UG_PER_T,
    cm3_per_cy, cm3_per_ft3,
};
use fwaste_wire::exact::Decimal;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;
use xtask::ka::{
    Fixture, LOCK, REGISTER, Register, appendix_k, ids_in, k5_matrix, matrix_findings,
};

const AS_OF: &str = "2026-12-02T00:00:00Z";

// A typo in an assertion must fail that test immediately. A caller of the
// production selector instead gets a typed, actionable inconsistency.
trait RequiredFields<'a> {
    fn input(&self, name: &str) -> &'a str;
    fn expected(&self, name: &str) -> &'a str;
}

impl<'a> RequiredFields<'a> for Fixture<'a> {
    fn input(&self, name: &str) -> &'a str {
        self.try_input(name).expect("required fixture input")
    }
    fn expected(&self, name: &str) -> &'a str {
        self.try_expected(name).expect("required fixture answer")
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn texts() -> (String, String) {
    let read = |rel: &str| std::fs::read_to_string(root().join(rel)).expect(rel);
    (read(REGISTER), read(LOCK))
}

fn register() -> Register {
    let (reg, lock) = texts();
    Register::parse(&reg, &lock).unwrap_or_else(|r| panic!("{}", shown(&r)))
}

fn shown(r: &Refusal) -> String {
    format!("{} {}\n{}", r.code, r.cause, r.evidence.join("\n"))
}

/// One ADR-VER-04 log line. `artifact` is what the step produced or checked.
fn step(test: &str, started: Instant, artifact: &[u8], refusal_codes: &[&str]) {
    println!(
        "{}",
        json!({"log": "ADR-VER-04", "bead": "BD-024", "gate": "GATE-VERIFY-01", "step": test,
            "command": format!("cargo test -p xtask --test ka_register {test}"),
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_default(),
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact)),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "exit_code": 0, "refusal_codes": refusal_codes, "next_actions": []})
    );
}

/// The refusal's envelope, checked, as JSON.
fn envelope(r: &Refusal) -> Value {
    let env = r.envelope("ka.check", AS_OF);
    env.check().expect("a well-formed envelope");
    serde_json::from_slice(&env.to_canonical_bytes().unwrap()).unwrap()
}

/// Replace exactly one occurrence of `old` in `s`.
fn once(s: &str, old: &str, new: &str) -> String {
    assert_eq!(s.matches(old).count(), 1, "{old:?}");
    s.replacen(old, new, 1)
}

#[test]
fn the_register_holds_every_appendix_k_row_and_revision_word_for_word() {
    let started = Instant::now();
    assert_eq!(
        ids_in("Units restatement: KA-WST-04, 40–49, 58, 60–62 and 76, rev 2"),
        [
            "04", "40", "41", "42", "43", "44", "45", "46", "47", "48", "49", "58", "60", "61",
            "62", "76"
        ]
        .map(|n| format!("KA-WST-{n}"))
    );
    assert_eq!(
        ids_in("KA-WST-40 and KA-WST-60 rev 2"),
        ["KA-WST-40", "KA-WST-60"]
    );
    assert_eq!(ids_in("KA-WST-61b"), ["KA-WST-61b"]);
    assert!(ids_in("Thesis T3 citation").is_empty());

    let plan =
        std::fs::read_to_string(root().join("COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md"))
            .expect("the assembled plan");
    let bullets = appendix_k(&plan).expect("Appendix K parses");
    // What Appendix K says each row holds: revision -> [(ruling, text)], and its notes.
    type Paras = Vec<(Option<String>, String)>;
    let mut want: BTreeMap<String, (BTreeMap<u32, Paras>, Paras)> = BTreeMap::new();
    let mut order = Vec::new();
    for b in &bullets {
        let ruling = b
            .text
            .strip_prefix(&format!("**{}** (", b.heading))
            .and_then(|r| r.split_once(')'))
            .map(|(r, _)| r.to_string());
        if b.is_row() {
            order.push(b.heading.clone());
            want.entry(b.heading.clone())
                .or_default()
                .0
                .insert(1, vec![(None, b.text.clone())]);
            continue;
        }
        for id in &b.ids {
            let w = want
                .get_mut(id)
                .unwrap_or_else(|| panic!("{} names {id} before its row", b.heading));
            match b.revision {
                Some(n) => {
                    w.0.entry(n)
                        .or_default()
                        .push((ruling.clone(), b.text.clone()))
                }
                None if b.is_scope() => w.1.push((ruling.clone(), b.text.clone())),
                None => panic!(
                    "{} is neither a row, a revision nor a scope note",
                    b.heading
                ),
            }
        }
    }
    let reg = register();
    let ids: Vec<&str> = reg.rows().iter().map(|r| r.id.as_str()).collect();
    assert_eq!(
        ids, order,
        "the register's rows are Appendix K's, in its order"
    );
    let (mut revisions, mut fixtures) = (0, 0);
    for row in reg.rows() {
        let (revs, notes) = &want[&row.id];
        let got: BTreeMap<u32, Paras> = row
            .revision
            .iter()
            .map(|r| {
                let rulings: Vec<Option<String>> = if r.revision == 1 {
                    vec![None]
                } else {
                    r.ruling.iter().cloned().map(Some).collect()
                };
                (
                    r.revision,
                    rulings.into_iter().zip(r.text.iter().cloned()).collect(),
                )
            })
            .collect();
        assert_eq!(&got, revs, "{}: revisions differ from Appendix K", row.id);
        let got_notes: Paras = row
            .notes
            .iter()
            .map(|n| (Some(n.ruling.clone()), n.text.clone()))
            .collect();
        assert_eq!(
            &got_notes, notes,
            "{}: notes differ from Appendix K",
            row.id
        );
        revisions += row.revision.len();
        fixtures += row.revision.iter().filter(|r| r.runner.is_some()).count();
    }
    assert_eq!((reg.rows().len(), revisions, fixtures), (94, 121, 75));
    let mut executable = reg
        .rows()
        .iter()
        .filter(|r| r.active().runner.is_some())
        .map(|r| r.id.as_str())
        .collect::<Vec<_>>();
    executable.sort_unstable();
    assert_eq!(
        executable,
        [
            "KA-WST-01",
            "KA-WST-02",
            "KA-WST-03",
            "KA-WST-04",
            "KA-WST-05",
            "KA-WST-06",
            "KA-WST-07",
            "KA-WST-08",
            "KA-WST-09",
            "KA-WST-10",
            "KA-WST-11",
            "KA-WST-12",
            "KA-WST-13",
            "KA-WST-16",
            "KA-WST-17",
            "KA-WST-19",
            "KA-WST-20",
            "KA-WST-21",
            "KA-WST-22",
            "KA-WST-23",
            "KA-WST-24",
            "KA-WST-25",
            "KA-WST-26",
            "KA-WST-27",
            "KA-WST-28",
            "KA-WST-29",
            "KA-WST-31",
            "KA-WST-35",
            "KA-WST-36",
            "KA-WST-39",
            "KA-WST-40",
            "KA-WST-41",
            "KA-WST-42",
            "KA-WST-43",
            "KA-WST-44",
            "KA-WST-45",
            "KA-WST-46",
            "KA-WST-47",
            "KA-WST-48",
            "KA-WST-49",
            "KA-WST-51",
            "KA-WST-52",
            "KA-WST-53",
            "KA-WST-57",
            "KA-WST-58",
            "KA-WST-60",
            "KA-WST-61",
            "KA-WST-61b",
            "KA-WST-61c",
            "KA-WST-62",
            "KA-WST-63",
            "KA-WST-64",
            "KA-WST-64b",
            "KA-WST-64c",
            "KA-WST-65",
            "KA-WST-66",
            "KA-WST-67",
            "KA-WST-68",
            "KA-WST-69",
            "KA-WST-70",
            "KA-WST-71",
            "KA-WST-72",
            "KA-WST-73",
            "KA-WST-74",
            "KA-WST-75",
            "KA-WST-76",
            "KA-WST-80",
            "KA-WST-81",
            "KA-WST-83",
            "KA-WST-84",
            "KA-WST-85",
            "KA-WST-86",
            "KA-WST-90",
            "KA-WST-91",
            "KA-WST-92",
        ]
    );
    // KA-05 is read at rev 4, KA-04 at rev 3 (the bead's polishing note and K.2).
    assert_eq!(reg.row("KA-WST-05").unwrap().active().revision, 4);
    assert_eq!(reg.row("KA-WST-04").unwrap().active().revision, 3);
    step(
        "the_register_holds_every_appendix_k_row_and_revision_word_for_word",
        started,
        texts().0.as_bytes(),
        &[],
    );
}

#[test]
fn twin_matrix_selects_once_and_rejects_a_stale_or_missing_binding() {
    let started = Instant::now();
    let register = register();
    let matrix = register.twin_fixtures(None).unwrap();
    let selected: Vec<_> = matrix.iter().map(|f| (f.id, f.revision)).collect();
    assert_eq!(
        selected,
        [
            ("KA-WST-63", 1),
            ("KA-WST-64", 1),
            ("KA-WST-64b", 1),
            ("KA-WST-64c", 1),
            ("KA-WST-65", 1),
            ("KA-WST-76", 2),
            ("KA-WST-92", 1),
        ]
    );
    for f in &matrix {
        assert_eq!(
            register
                .twin_fixtures(Some((f.id, Some(f.revision))))
                .unwrap(),
            [*f]
        );
    }
    let ca = register.fixture("KA-WST-76", 2).unwrap();
    assert_eq!((ca.expected("p50"), ca.expected("unit")), ("0.78", "st/cy"));
    for err in [ca.try_input("unknown"), ca.try_expected("unknown")] {
        assert_eq!(err.unwrap_err().code, RefCode::Ref541);
    }
    for request in [
        ("KA-WST-76", Some(1)),
        ("KA-WST-99", None),
        ("KA-WST-66", None),
    ] {
        let error = register.twin_fixtures(Some(request)).unwrap_err();
        assert_eq!(error.code, RefCode::Ref541);
        assert_eq!(envelope(&error)["exit"], 8);
    }
    let (reg, lock) = texts();
    let pos = reg.find("id = \"KA-WST-64c\"").unwrap();
    let moved = format!(
        "{}{}",
        &reg[..pos],
        reg[pos..].replacen(
            "module = \"fwaste-ingest::compile\"",
            "module = \"fwaste-core::units\"",
            1
        )
    );
    let rejected = Register::parse(&moved, &lock)
        .unwrap()
        .twin_fixtures(None)
        .unwrap_err();
    assert_eq!(rejected.code, RefCode::Ref541);
    let key = "KA-WST-92 r1.fixture sha256:";
    let at = lock.find(key).unwrap() + key.len();
    let mut changed = lock.clone();
    changed.replace_range(at..at + 1, if &lock[at..at + 1] == "0" { "1" } else { "0" });
    let error = Register::parse(&reg, &changed).unwrap_err();
    assert_eq!(error.code, RefCode::Ref538);
    assert_eq!(envelope(&error)["exit"], 8);
    step(
        "twin_matrix_selects_once_and_rejects_a_stale_or_missing_binding",
        started,
        &serde_json::to_vec(&matrix).unwrap(),
        &["FWASTE-REF-541", "FWASTE-REF-538"],
    );
}

#[test]
fn an_edit_in_place_or_a_removal_is_refused_with_ref_538() {
    let started = Instant::now();
    let (reg, lock) = texts();
    let defects = [
        // A revision's text corrected in place.
        (
            "text",
            once(
                &reg,
                "Break-even density is 0.7111 st/cy",
                "Break-even density is 0.7112 st/cy",
            ),
            "KA-WST-04 r1 was edited",
        ),
        // A fixture's expected value loosened in place.
        (
            "fixture",
            once(&reg, "st_a = \"1.10231131\"", "st_a = \"1.1023113\""),
            "KA-WST-66 r1.fixture was edited",
        ),
        (
            "California switched back to metric tons",
            once(
                &reg,
                "units = \"st/cy, pairs, empty intersections\"",
                "units = \"t/cy, pairs, empty intersections\"",
            ),
            "KA-WST-76 r2.units was edited",
        ),
        (
            "independent carbon account dropped",
            once(&reg, "units = \"st wet mass, st C\"\n", ""),
            "KA-WST-80 r1.units is locked but gone",
        ),
        // A ruling rewritten.
        (
            "ruling",
            once(&reg, "ruling = [\"bead review\"]", "ruling = [\"review\"]"),
            "KA-WST-05 r4 was edited",
        ),
        // A scope note reworded.
        (
            "note",
            once(&reg, "KA-25 stands as", "KA-25 stands, as"),
            "KA-WST-25 notes was edited",
        ),
    ];
    let mut digests = Vec::new();
    for (what, text, evidence) in &defects {
        let r = Register::parse(text, &lock).expect_err(what);
        assert_eq!(r.code, RefCode::Ref538, "{what}: {}", shown(&r));
        assert!(
            r.evidence.iter().any(|e| e.starts_with(evidence)),
            "{what}: {}",
            shown(&r)
        );
        digests.push(r.evidence.join("\n"));
    }
    // A superseded revision removed, so that only the active one is left.
    let cut = {
        let start = reg
            .find("[[ka.revision]]\nrevision = 4\nruling = [\"bead review\"]")
            .unwrap();
        let end = start + reg[start..].find("\n[[ka]]").unwrap();
        let rev3 = reg[..start].rfind("[[ka.revision]]\nrevision = 3").unwrap();
        let renumbered = reg[start..end].replacen("revision = 4", "revision = 3", 1);
        format!("{}{}{}", &reg[..rev3], renumbered, &reg[end..])
    };
    let r = Register::parse(&cut, &lock).unwrap_err();
    assert_eq!(r.code, RefCode::Ref538, "{}", shown(&r));
    assert!(
        r.evidence
            .iter()
            .any(|e| e
                == "KA-WST-05 r4 is locked but gone from registries/ka.toml; a revision stays")
    );
    // A single removed attachment must identify only that part.
    let start = reg.find("[[ka]]\nid = \"KA-WST-77\"").unwrap();
    let end = start + reg[start..].find("\n[[ka]]").unwrap() + 1;
    let summary = reg[start..end]
        .lines()
        .find(|s| s.starts_with("units = "))
        .unwrap();
    let stripped = format!(
        "{}{}{}",
        &reg[..start],
        reg[start..end].replacen(summary, "", 1),
        &reg[end..]
    );
    let r = Register::parse(&stripped, &lock).unwrap_err();
    assert_eq!(
        (r.code, r.evidence.len()),
        (RefCode::Ref538, 1),
        "{}",
        shown(&r)
    );
    let missing_units =
        "KA-WST-77 r1.units is locked but gone from registries/ka.toml; a revision stays";
    assert_eq!(r.evidence, [missing_units]);
    digests.push(r.evidence.join("\n"));
    // A whole row now loses two independently locked parts. Require both, once each.
    let r = Register::parse(&format!("{}{}", &reg[..start], &reg[end..]), &lock).unwrap_err();
    assert_eq!(r.code, RefCode::Ref538, "{}", shown(&r));
    assert_eq!(
        r.evidence,
        [
            "KA-WST-77 r1 is locked but gone from registries/ka.toml; a revision stays",
            missing_units,
        ],
    );
    digests.push(r.evidence.join("\n"));
    // The envelope: exit 8, the code, and the registered next action.
    let env = envelope(&r);
    assert_eq!(env["exit"], json!(8));
    assert_eq!(env["refusals"][0]["code"], json!("FWASTE-REF-538"));
    assert_eq!(env["next_actions"][0]["kind"], json!("human"));
    assert_eq!(
        env["next_actions"][0]["why"],
        json!("add a revision citing its ruling")
    );
    step(
        "an_edit_in_place_or_a_removal_is_refused_with_ref_538",
        started,
        digests.join("\n").as_bytes(),
        &["FWASTE-REF-538"],
    );
}

#[test]
fn a_correction_is_a_new_revision_and_the_superseded_one_stops_running() {
    let started = Instant::now();
    let (reg, lock) = texts();
    let rev2 = "\n[[ka.revision]]\nrevision = 2\nruling = [\"ADJ-99\"]\ntext = [\"**KA-WST-66 rev 2** (ADJ-99). A planted \
                correction.\"]\ninputs = { tonnes_a = \"1\", tonnes_b = \"10600000\" }\nexpected = { st_a = \"1.10231131\", \
                million_st_b = \"11.6845\" }\nrunner = \"fwaste-gaterun ka run KA-WST-66\"\n";
    let at = reg.find("[[ka]]\nid = \"KA-WST-67\"").unwrap();
    let corrected = format!(
        "{}{}\n{}",
        reg[..at].trim_end_matches('\n'),
        rev2,
        &reg[at..]
    );
    // Not locked yet: REF-541, listing exactly the lines to append.
    let r = Register::parse(&corrected, &lock).unwrap_err();
    assert_eq!(r.code, RefCode::Ref541, "{}", shown(&r));
    assert_eq!(r.evidence.len(), 2, "{}", shown(&r));
    assert!(
        r.evidence[0].starts_with("KA-WST-66 r2 sha256:")
            && r.evidence[1].starts_with("KA-WST-66 r2.fixture sha256:")
    );
    // Appended, it loads; revision 1 stays, as a negative fixture that no longer runs.
    let appended = format!("{lock}{}\n", r.evidence.join("\n"));
    let reg2 = Register::parse(&corrected, &appended).unwrap_or_else(|r| panic!("{}", shown(&r)));
    let row = reg2.row("KA-WST-66").unwrap();
    assert_eq!((row.revision.len(), row.active().revision), (2, 2));
    let stale = reg2.fixture("KA-WST-66", 1).unwrap_err();
    assert_eq!(stale.code, RefCode::Ref541);
    assert!(
        stale.cause.contains("rev 1 is stale: rev 2 is active"),
        "{}",
        shown(&stale)
    );
    assert_eq!(
        reg2.fixture("KA-WST-66", 2).unwrap().expected("st_a"),
        "1.10231131"
    );
    // The real register: every fixture is at its row's active revision.
    let reg = register();
    for row in reg.rows() {
        for r in &row.revision {
            if r.runner.is_some() {
                assert_eq!(
                    r.revision,
                    row.active().revision,
                    "{} has a fixture on a stale revision",
                    row.id
                );
            }
        }
    }
    let env = envelope(&stale);
    assert_eq!(
        (env["exit"].clone(), env["refusals"][0]["code"].clone()),
        (json!(8), json!("FWASTE-REF-541"))
    );
    step(
        "a_correction_is_a_new_revision_and_the_superseded_one_stops_running",
        started,
        appended.as_bytes(),
        &["FWASTE-REF-541"],
    );
}

#[test]
fn an_inconsistent_register_or_reference_is_refused_with_ref_541() {
    let started = Instant::now();
    let (reg, lock) = texts();
    let ka66 = "inputs = { tonnes_a = \"1\", tonnes_b = \"10600000\" }";
    let defects: Vec<(&str, String, String)> = vec![
        (
            "no ruling on a correction",
            once(&reg, "ruling = [\"bead review\"]", "ruling = []"),
            lock.clone(),
        ),
        (
            "a ruling on revision 1",
            once(
                &reg,
                "revision = 1\nruling = []\ntext = [\n  \"**KA-WST-77**",
                "revision = 1\nruling = [\"x\"]\ntext = [\n  \"**KA-WST-77**",
            ),
            lock.clone(),
        ),
        (
            "a revision out of place",
            once(
                &reg,
                "revision = 4\nruling = [\"bead review\"]",
                "revision = 5\nruling = [\"bead review\"]",
            ),
            lock.clone(),
        ),
        (
            "a row twice",
            reg.replacen("id = \"KA-WST-77\"", "id = \"KA-WST-76\"", 1),
            lock.clone(),
        ),
        (
            "a malformed id",
            once(&reg, "id = \"KA-WST-77\"", "id = \"KA-77\""),
            lock.clone(),
        ),
        (
            "an inexact input",
            once(
                &reg,
                ka66,
                "inputs = { tonnes_a = 1, tonnes_b = \"10600000\" }",
            ),
            lock.clone(),
        ),
        (
            "an unknown field",
            once(&reg, ka66, &format!("{ka66}\ncomment = \"x\"")),
            lock.clone(),
        ),
        (
            "a fixture with no runner",
            once(&reg, "runner = \"fwaste-gaterun ka run KA-WST-66\"\n", ""),
            lock.clone(),
        ),
        (
            "a runner for another row",
            once(
                &reg,
                "runner = \"fwaste-gaterun ka run KA-WST-66\"",
                "runner = \"fwaste-gaterun ka run KA-WST-01\"",
            ),
            lock.clone(),
        ),
        (
            "an unknown milestone",
            reg.replacen("milestone = \"M1\"", "milestone = \"M9\"", 1),
            lock.clone(),
        ),
        (
            "stray whitespace in a text",
            once(
                &reg,
                "Break-even density is 0.7111",
                "Break-even density  is 0.7111",
            ),
            lock.clone(),
        ),
        (
            "a malformed lock line",
            reg.clone(),
            format!("{lock}KA-WST-01 r1\n"),
        ),
        (
            "a part locked twice",
            reg.clone(),
            format!(
                "{lock}{}\n",
                lock.lines()
                    .find(|l| l.starts_with("KA-WST-01 r1 "))
                    .unwrap()
            ),
        ),
    ];
    let mut causes = Vec::new();
    for (what, text, lock_text) in &defects {
        let r = Register::parse(text, lock_text).expect_err(what);
        assert_eq!(r.code, RefCode::Ref541, "{what}: {}", shown(&r));
        causes.push(format!("{what}: {}", r.cause));
    }
    // References the selector cannot resolve.
    let reg = register();
    for (id, rev, why) in [
        (
            "KA-WST-99",
            1,
            "undefined reference: KA-WST-99 is not in registries/ka.toml",
        ),
        (
            "KA-WST-66",
            2,
            "undefined reference: KA-WST-66 has no revision 2",
        ),
        ("KA-WST-30", 1, "KA-WST-30 rev 1 has no executable fixture"),
        ("KA-WST-04", 2, "KA-WST-04 rev 2 is stale: rev 3 is active"),
        ("KA-WST-01", 1, "KA-WST-01 rev 1 is stale: rev 2 is active"),
    ] {
        let r = reg.fixture(id, rev).unwrap_err();
        assert_eq!(r.code, RefCode::Ref541);
        assert!(r.cause.starts_with(why), "{}", r.cause);
        causes.push(r.cause);
    }
    let r = Register::parse(&defects[0].1, &lock).unwrap_err();
    let env = envelope(&r);
    assert_eq!(env["exit"], json!(8));
    assert_eq!(
        env["next_actions"][0]["argv"],
        json!(["fwaste-verify", "plan", "check"])
    );
    step(
        "an_inconsistent_register_or_reference_is_refused_with_ref_541",
        started,
        causes.join("\n").as_bytes(),
        &["FWASTE-REF-541"],
    );
}

// ---------------------------------------------------------------------------------------------------------------
// The smoke rows whose module exists: K.5 assigns 01, 02, 03 and 66 to `fwaste-core::units`.
// ---------------------------------------------------------------------------------------------------------------

fn ratio(s: &str) -> Ratio {
    Ratio::from_decimal(Decimal::parse(s).unwrap()).unwrap()
}

fn r(n: i128, d: i128) -> Ratio {
    Ratio::new(n, d).unwrap()
}

/// The decimal places an expected value is written with.
fn places(expected: &str) -> u8 {
    expected
        .split_once('.')
        .map_or(0, |(_, f)| u8::try_from(f.len()).unwrap())
}

/// Check `got` against the fixture's `name`, at the places the value is written with. Returns the line logged.
fn check(f: &Fixture<'_>, name: &str, got: Ratio) -> String {
    let want = f.expected(name);
    let shown = got
        .to_decimal(places(want), Rounding::HalfAwayFromZero)
        .unwrap()
        .to_string();
    assert_eq!(shown, want, "{} rev {}: {name}", f.id, f.revision);
    format!("{name}={shown}")
}

#[test]
fn ka_wst_01() {
    let started = Instant::now();
    let reg = register();
    let f = reg
        .fixture("KA-WST-01", 2)
        .unwrap_or_else(|r| panic!("{}", shown(&r)));
    let mut log = vec![
        check(&f, "ug_per_lb", r(UG_PER_LB, 1)),
        check(&f, "ug_per_st", r(UG_PER_ST, 1)),
        check(&f, "ug_per_t", r(UG_PER_T, 1)),
        check(&f, "t_per_st", r(UG_PER_ST, UG_PER_T)),
        check(&f, "st_per_t", r(UG_PER_T, UG_PER_ST)),
    ];
    // The rev-2 notation fix: the size of a short ton in tonnes and the count of short tons per tonne differ.
    assert_ne!(f.expected("t_per_st"), f.expected("st_per_t"));
    let m3_per_cy = cm3_per_cy().checked_div(r(1_000_000, 1)).unwrap();
    log.push(check(&f, "m3_per_cy", m3_per_cy));
    for (input, st, kg) in [
        (
            "density_lb_per_cy",
            "density_st_per_cy",
            "density_kg_per_m3",
        ),
        (
            "va_density_lb_per_cy",
            "va_density_st_per_cy",
            "va_density_kg_per_m3",
        ),
    ] {
        let lb = ratio(f.input(input));
        let ug = lb.checked_mul(r(UG_PER_LB, 1)).unwrap();
        log.push(check(&f, st, ug.checked_div(r(UG_PER_ST, 1)).unwrap()));
        let kg_per_cy = ug.checked_div(r(UG_PER_KG, 1)).unwrap();
        log.push(check(&f, kg, kg_per_cy.checked_div(m3_per_cy).unwrap()));
    }
    step("ka_wst_01", started, log.join(" ").as_bytes(), &[]);
}

#[test]
fn ka_wst_02() {
    let started = Instant::now();
    let reg = register();
    let f = reg
        .fixture("KA-WST-02", 1)
        .unwrap_or_else(|r| panic!("{}", shown(&r)));
    // m³ per Mg (10¹² µg) to ft³ per short ton.
    let m3_per_st = ratio(f.input("yield_m3_per_mg"))
        .checked_mul(r(UG_PER_ST, UG_PER_T))
        .unwrap();
    let ft3_per_st = m3_per_st
        .checked_mul(r(1_000_000, 1))
        .unwrap()
        .checked_div(cm3_per_ft3())
        .unwrap();
    let mut log = vec![check(&f, "yield_ft3_per_st", ft3_per_st)];
    // m³ per Mg to m³ per kg.
    let per_kg = ratio(f.input("yield_b_m3_per_mg"))
        .checked_div(r(1_000, 1))
        .unwrap();
    log.push(check(&f, "yield_b_m3_per_kg", per_kg));
    let k = AnnualRate {
        per_year: ratio(f.input("k_per_year")),
        year_basis: Some(YearBasis::Calendar),
    };
    let h8766 = k.per_hour(YearHours::H8766).unwrap();
    let h8760 = k.per_hour(YearHours::H8760).unwrap();
    log.push(check(&f, "k_per_hour_8766", h8766));
    log.push(check(&f, "k_per_hour_8760", h8760));
    let delta = h8760
        .checked_div(h8766)
        .unwrap()
        .checked_sub(Ratio::ONE)
        .unwrap()
        .checked_mul(r(100, 1))
        .unwrap();
    log.push(check(&f, "delta_pct", delta));
    // No year basis: refused.
    let bare = AnnualRate {
        per_year: ratio(f.input("k_per_year")),
        year_basis: None,
    };
    let Err(CoreError::Refused(refusal)) = bare.per_hour(YearHours::H8766) else {
        panic!("a rate with no year basis was converted");
    };
    assert_eq!(refusal.code.code(), f.expected("no_year_basis"));
    step(
        "ka_wst_02",
        started,
        log.join(" ").as_bytes(),
        &["FWASTE-REF-120"],
    );
}

#[test]
fn ka_wst_03() {
    let started = Instant::now();
    let reg = register();
    let f = reg
        .fixture("KA-WST-03", 1)
        .unwrap_or_else(|r| panic!("{}", shown(&r)));
    let dry = Moisture::new(ratio(f.input("w_dry")), MoistureBasis::Dry).unwrap();
    let wet = Moisture::new(ratio(f.input("w_wet")), MoistureBasis::Wet).unwrap();
    let log = [
        check(
            &f,
            "w_wet_of_dry",
            dry.to_basis(MoistureBasis::Wet).unwrap().fraction(),
        ),
        check(
            &f,
            "w_dry_of_wet",
            wet.to_basis(MoistureBasis::Dry).unwrap().fraction(),
        ),
    ];
    step("ka_wst_03", started, log.join(" ").as_bytes(), &[]);
}

#[test]
fn ka_wst_66() {
    let started = Instant::now();
    let reg = register();
    let f = reg
        .fixture("KA-WST-66", 1)
        .unwrap_or_else(|r| panic!("{}", shown(&r)));
    let st = |t: &str| {
        SourceQuantity::parse(t, "t")
            .unwrap()
            .custody()
            .unwrap()
            .in_unit(MassUnit::St)
            .unwrap()
    };
    let log = [
        check(&f, "st_a", st(f.input("tonnes_a"))),
        check(
            &f,
            "million_st_b",
            st(f.input("tonnes_b"))
                .checked_div(r(1_000_000, 1))
                .unwrap(),
        ),
    ];
    step("ka_wst_66", started, log.join(" ").as_bytes(), &[]);
}

// ---------------------------------------------------------------------------------------------------------------
// The E124 card's rows (K.5: E124 card, `lambda` + `cli`), through `fwaste quote special`'s card (BD-084a): KA-WST-60
// rev 2, 61 rev 2, 61b, 61c and 62 rev 2, the closed-form set GATE-DECIDE-01's M0 arm names.
// ---------------------------------------------------------------------------------------------------------------

/// The card for the fixture's E124 inputs, with `overrides` applied to the profile.
fn e124_card(f: &Fixture<'_>, overrides: &[(&str, Value)]) -> Value {
    let auf = f.input("auf_st_per_cy");
    let mut p = json!({
        "format": special::FORMAT,
        "id": "ka-fixture",
        "determination": "ka-fixture",
        "displaced_basis": "contribution",
        "tons_per_year": f.input("tons_per_year"),
        "years": f.input("years"),
        "price_per_st": f.input("price_per_st"),
        "variable_cost_per_st": f.input("variable_cost_per_st"),
        "auf_st_per_cy": {"lo": auf, "hi": auf},
        "displaced_contribution_per_cy": f.input("displaced_contribution_per_cy"),
        "rate": f.input("rate"),
        "life_years": {"lo": "8", "hi": "20"},
    });
    for (k, v) in overrides {
        p[*k] = v.clone();
    }
    let profile = special::parse_profile(p.to_string().as_bytes()).expect("a valid profile");
    special::card(&profile).expect("a card").0
}

/// Check an outward interval `{lo, hi}` against the fixture's `name`: both ends, at the places the expected value
/// is written with, give it. Returns the line logged.
fn check_iv(f: &Fixture<'_>, name: &str, iv: &Value) -> String {
    let want = f.expected(name);
    for end in ["lo", "hi"] {
        let got = ratio(
            iv[end]
                .as_str()
                .unwrap_or_else(|| panic!("{name}: no {end} in {iv}")),
        );
        let shown = got
            .to_decimal(places(want), Rounding::HalfAwayFromZero)
            .unwrap()
            .to_string();
        assert_eq!(
            shown, want,
            "{} rev {}: {name} ({end} of {iv})",
            f.id, f.revision
        );
    }
    format!("{name}={want}")
}

fn check_text(f: &Fixture<'_>, name: &str, got: &Value) -> String {
    assert_eq!(
        got.as_str(),
        Some(f.expected(name)),
        "{} rev {}: {name}",
        f.id,
        f.revision
    );
    format!("{name}={got}")
}

#[test]
fn ka_wst_60() {
    let started = Instant::now();
    let reg = register();
    let f = reg
        .fixture("KA-WST-60", 2)
        .unwrap_or_else(|r| panic!("{}", shown(&r)));
    let c = e124_card(&f, &[]);
    let log = [
        check_iv(&f, "airspace_cy", &c["airspace_cy"]),
        check_iv(&f, "offer", &c["offer_pv"]),
        check_iv(&f, "displaced_value", &c["displaced_value"]),
        check_iv(&f, "net", &c["net_pv"]["worst"]),
        check_iv(&f, "net", &c["net_pv"]["best"]),
        check_text(&f, "verdict", &c["verdict"]),
    ];
    step("ka_wst_60", started, log.join(" ").as_bytes(), &[]);
}

#[test]
fn ka_wst_61() {
    let started = Instant::now();
    let reg = register();
    let f = reg
        .fixture("KA-WST-61", 2)
        .unwrap_or_else(|r| panic!("{}", shown(&r)));
    let c = e124_card(&f, &[]);
    let log = [
        check_iv(&f, "annuity_factor", &c["annuity_factor"]),
        check_iv(&f, "offer_pv", &c["offer_pv"]),
        check_text(&f, "t_star_years", &c["flips"][0]["t_star_years"]),
    ];
    assert_eq!(c["flips"][0]["inside_life_set"], json!(true));
    step("ka_wst_61", started, log.join(" ").as_bytes(), &[]);
}

#[test]
fn ka_wst_61b() {
    let started = Instant::now();
    let reg = register();
    let f = reg
        .fixture("KA-WST-61b", 1)
        .unwrap_or_else(|r| panic!("{}", shown(&r)));
    let mut log = Vec::new();
    for x in ["a", "b", "c", "d"] {
        let t = f.input(&format!("life_{x}"));
        let c = e124_card(&f, &[("life_years", json!({"lo": t, "hi": t}))]);
        log.push(check_iv(
            &f,
            &format!("net_life_{x}"),
            &c["net_pv"]["worst"],
        ));
        log.push(check_iv(&f, &format!("net_life_{x}"), &c["net_pv"]["best"]));
    }
    step("ka_wst_61b", started, log.join(" ").as_bytes(), &[]);
}

#[test]
fn ka_wst_61c() {
    let started = Instant::now();
    let reg = register();
    let f = reg
        .fixture("KA-WST-61c", 1)
        .unwrap_or_else(|r| panic!("{}", shown(&r)));
    let mut log = Vec::new();
    for x in ["a", "b"] {
        let c = e124_card(&f, &[("rate", json!(f.input(&format!("rate_{x}"))))]);
        log.push(check_text(
            &f,
            &format!("t_star_rate_{x}"),
            &c["flips"][0]["t_star_years"],
        ));
    }
    step("ka_wst_61c", started, log.join(" ").as_bytes(), &[]);
}

#[test]
fn ka_wst_62() {
    let started = Instant::now();
    let reg = register();
    let f = reg
        .fixture("KA-WST-62", 2)
        .unwrap_or_else(|r| panic!("{}", shown(&r)));
    let t = f.input("life");
    let mut log = Vec::new();
    for x in ["a", "b", "c"] {
        let auf = f.input(&format!("auf_{x}"));
        let c = e124_card(
            &f,
            &[
                ("life_years", json!({"lo": t, "hi": t})),
                ("auf_st_per_cy", json!({"lo": auf, "hi": auf})),
            ],
        );
        log.push(check_text(
            &f,
            &format!("price_auf_{x}"),
            &c["robust_accept_price_per_st"],
        ));
    }
    step("ka_wst_62", started, log.join(" ").as_bytes(), &[]);
}

#[path = "ka_register/airspace.rs"]
mod airspace;
#[path = "ka_register/route.rs"]
mod route;
#[path = "ka_register/selection.rs"]
mod selection;
#[path = "../examples/ka_select/synthetic.rs"]
mod synthetic;

#[path = "ka_register/stream.rs"]
mod stream;
#[path = "ka_register/transfer.rs"]
mod transfer;
#[path = "ka_register/value.rs"]
mod value;

#[test]
fn k5_keeps_the_full_appendix_separate_from_the_executable_subset() {
    let start = Instant::now();
    let plan =
        std::fs::read_to_string(root().join("COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md"))
            .unwrap();
    let surface = xtask::verbs::parse(
        &std::fs::read_to_string(root().join(xtask::verbs::TOML_PATH)).unwrap(),
        &std::fs::read_to_string(root().join(xtask::verbs::SCOPE_PATH)).unwrap(),
    )
    .unwrap();
    let reg = register();
    let (raw, lock) = texts();
    // A shortened register and matching shortened lock are self-consistent. K.5
    // still needs the lettered row in the independently read plan.
    let start_case = raw.find("[[ka]]\nid = \"KA-WST-64b\"").unwrap();
    let end_case = raw.find("[[ka]]\nid = \"KA-WST-64c\"").unwrap();
    let shortened = format!("{}{}", &raw[..start_case], &raw[end_case..]);
    let partial = lock
        .lines()
        .filter(|l| !l.starts_with("KA-WST-64b "))
        .collect::<Vec<_>>()
        .join("\n");
    let cropped = Register::parse(&shortened, &partial).unwrap();
    assert_eq!(
        cropped.assignments(&plan, &surface).unwrap_err().code,
        RefCode::Ref541
    );
    for drift in [
        once(&plan, "| M1 | 6 | 2027-05-31 |", "| M1 | 6 | 2027-02-30 |"),
        once(
            &plan,
            "| One refusal KA per verb |",
            "| One refusal example |",
        ),
        once(&plan, "| 57, KAT-W1, KAT-W3 |", "| 57, KAT-W1 |"),
        once(
            &plan,
            "| OR-WST-01..05 (K.6; 06..08 at M1.5) |",
            "| OR-WST-01..04 (K.6) |",
        ),
        once(&plan, "| 01, 02, 03, 66 |", "| 01, 02, 03 |"),
    ] {
        assert_eq!(
            reg.assignments(&drift, &surface).unwrap_err().code,
            RefCode::Ref541
        );
    }
    step(
        "k5_keeps_the_full_appendix_separate_from_the_executable_subset",
        start,
        &serde_json::to_vec(&reg.assignments(&plan, &surface).unwrap()).unwrap(),
        &[],
    );
}

// GATE-SCOPE-02 (BD-025): the KA-to-module matrix is version-controlled. Each row's `module` and `milestone` in
// registries/ka.toml are Appendix K.5's assignment of its base row, and each K.5 row is in the register.
#[test]
fn the_register_carries_the_k5_ka_to_module_matrix() {
    let t = Instant::now();
    let plan =
        std::fs::read_to_string(root().join("COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md"))
            .unwrap();
    let matrix = k5_matrix(&plan).unwrap_or_else(|e| panic!("K.5 does not parse: {e}"));
    let at = |m: &str| matrix.iter().filter(|a| a.milestone == m).count();
    assert_eq!(
        (matrix.len(), at("M1"), at("M2")),
        (87, 76, 11),
        "{matrix:#?}"
    );
    let module = |base: &str| {
        matrix
            .iter()
            .find(|a| a.base == base)
            .and_then(|a| a.module.clone())
    };
    // Hand-checked against the table: plain rows, an en-dash range, a revision note, an M2 parenthetical, the
    // "M2 adds" line, and the oracle row, whose OR-WST ids are not KA rows.
    assert_eq!(module("KA-WST-01").as_deref(), Some("fwaste-core::units"));
    assert_eq!(
        module("KA-WST-06").as_deref(),
        Some("fwaste-disposal::{airspace,cell}")
    );
    assert_eq!(
        module("KA-WST-16").as_deref(),
        Some("fwaste-disposal::{airspace,cell}")
    );
    assert_eq!(module("KA-WST-18").as_deref(), Some("fwaste-disposal::mrf"));
    assert_eq!(
        module("KA-WST-60").as_deref(),
        Some("E124 card (lambda + cli)")
    );
    assert!(
        matrix
            .iter()
            .any(|a| a.base == "KA-WST-55" && a.module.is_none() && a.milestone == "M2")
    );
    assert!(
        !matrix
            .iter()
            .any(|a| a.module.as_deref() == Some("fwaste-gym::oracle"))
    );
    let reg = register();
    let findings = matrix_findings(reg.rows(), &matrix);
    assert!(findings.is_empty(), "{findings:#?}");
    let inventory = reg.assignments_at(&root()).unwrap();
    assert_eq!(inventory["M1"]["base_numbers"], 76);
    assert_eq!(inventory["M1"]["cases"], 80);
    assert_eq!(inventory["M1"]["declared"], 75);
    assert_eq!(
        inventory["M1"]["without_runner"].as_array().unwrap().len(),
        5
    );
    assert_eq!(inventory["M1"]["without_module"], json!([]));
    assert_eq!(inventory["M1"]["milestone_target"], "2027-05-31");
    assert_eq!(inventory["M2"]["cases"], 11);
    assert_eq!(inventory["M2"]["declared"], 0);
    assert_eq!(
        inventory["M2"]["without_module"].as_array().unwrap().len(),
        8
    );
    assert_eq!(inventory["M2"]["milestone_target"], "2027-11-30");
    assert_eq!(
        inventory["outside_k5"],
        json!(["KA-WST-14", "KA-WST-15", "KA-WST-50"])
    );
    let separate = &inventory["other_m1_requirements"];
    assert_eq!(separate["accounting"].as_array().unwrap().len(), 3);
    assert_eq!(separate["exact_oracles"].as_array().unwrap().len(), 5);
    assert_eq!(separate["verb_refusals"].as_array().unwrap().len(), 252);
    assert_eq!(inventory["execution_evidence_checked"], false);
    assert_eq!(inventory["signed"], false);
    let rows = inventory["rows"].as_array().unwrap();
    assert_eq!(rows.len(), reg.rows().len());
    for (entry, row) in rows.iter().zip(reg.rows()) {
        assert_eq!(entry["id"], row.id);
        assert_eq!(entry["revision"], row.active().revision);
        assert_eq!(entry["module"], json!(row.module));
        assert_eq!(entry["declared_runner"], json!(row.active().runner));
        assert!(!entry["units"].as_str().unwrap().is_empty());
    }
    let assigned = |id: &str| rows.iter().find(|r| r["id"] == id).unwrap();
    for id in ["KA-WST-61b", "KA-WST-61c", "KA-WST-64b", "KA-WST-64c"] {
        assert_eq!(assigned(id)["milestone"], "M1");
        assert_eq!(assigned(id)["revision"], 1);
    }
    assert_eq!(assigned("KA-WST-76")["revision"], 2);
    assert_eq!(assigned("KA-WST-76")["outstanding_provider"], json!(null));
    assert_eq!(assigned("KA-WST-04")["outstanding_provider"], json!(null));
    assert_eq!(
        assigned("KA-WST-82")["outstanding_provider"],
        "fwaste-disposal::{lfg,leachate}"
    );
    assert_eq!(assigned("KA-WST-04")["milestone_target"], "2027-05-31");
    assert_eq!(assigned("KA-WST-87")["outstanding_provider"], json!(null));
    assert_eq!(assigned("KA-WST-14")["milestone_target"], json!(null));
    assert!(
        assigned("KA-WST-76")["units"]
            .as_str()
            .unwrap()
            .starts_with("st/cy")
    );
    assert!(
        assigned("KA-WST-80")["units"]
            .as_str()
            .unwrap()
            .contains("st C")
    );
    // Lettered rows take their base row's assignment.
    let card = reg.row("KA-WST-61b").unwrap();
    assert_eq!(card.module.as_deref(), Some("E124 card (lambda + cli)"));

    // Planted drift: the plan moves a row, the register moves a row, a row leaves the register.
    let moved = once(
        &plan,
        "| `fwaste-core::units` | 01, 02, 03, 66 |",
        "| `fwaste-core::units` | 02, 03, 66 |",
    );
    let f = matrix_findings(reg.rows(), &k5_matrix(&moved).unwrap());
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(
        f[0].starts_with("KA-WST-01: register has module Some(\"fwaste-core::units\")"),
        "{f:?}"
    );
    let mut rows = reg.rows().to_vec();
    rows.iter_mut()
        .find(|r| r.id == "KA-WST-05")
        .unwrap()
        .module = Some("fwaste-gym::oracle".into());
    let f = matrix_findings(&rows, &matrix);
    assert!(f.len() == 1 && f[0].starts_with("KA-WST-05:"), "{f:?}");
    // A row K.5 assigns at M2 registered at M1: its module is right, its milestone is not.
    let mut early = reg.rows().to_vec();
    early
        .iter_mut()
        .find(|r| r.id == "KA-WST-18")
        .unwrap()
        .milestone = Some("M1".into());
    let f = matrix_findings(&early, &matrix);
    assert!(f.len() == 1 && f[0].starts_with("KA-WST-18:"), "{f:?}");
    rows.retain(|r| r.id != "KA-WST-66");
    let f = matrix_findings(&rows, &matrix);
    assert!(
        f.iter()
            .any(|x| x == "KA-WST-66 is in K.5 but not in the register"),
        "{f:?}"
    );
    // Malformed matrices are refused.
    for (what, old, new) in [
        ("backward range", "04–08, 16 (rev 2)", "08–04, 16 (rev 2)"),
        (
            "three-digit row",
            "| 01, 02, 03, 66 |",
            "| 001, 02, 03, 66 |",
        ),
        ("double assignment", "| 26–29 |", "| 26–29, 01 |"),
        ("unclosed note", "16 (rev 2), 17", "16 (rev 2, 17"),
    ] {
        assert!(k5_matrix(&once(&plan, old, new)).is_err(), "{what}");
    }
    let bytes = serde_json::to_vec(&inventory).unwrap();
    if std::env::var_os("FWASTE_E2E_RUN_ID").is_some() {
        // The local reader checks and retains the precise bytes produced on the worker.
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        println!("\nBD025-OUTPUT k5_matrix {hex}");
    }
    println!(
        "\n{}",
        json!({"log": "ADR-VER-04", "bead": "BD-025", "gate": "GATE-SCOPE-02", "step": "k5_matrix",
            "command": "cargo test -j 1 --locked -p xtask --test ka_register the_register_carries_the_k5_ka_to_module_matrix -- --nocapture --test-threads 1",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_default(),
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(&bytes)),
            "duration_ms": u64::try_from(t.elapsed().as_millis()).unwrap_or(u64::MAX),
            "exit_code": 0, "refusal_codes": [], "next_actions": []})
    );
}

#[test]
fn the_cases_of_crates_that_open_at_m1_run_at_their_active_revision_only() {
    let started = Instant::now();
    let reg = register();
    let results = reg
        .domain_answers(None)
        .unwrap_or_else(|r| panic!("{}", shown(&r)));
    let ids: Vec<_> = results.iter().map(|v| v["id"].as_str().unwrap()).collect();
    assert_eq!(ids, xtask::ka::DOMAIN_IDS);
    for entry in &results {
        assert_eq!(entry["synthetic"], true);
        assert_eq!(entry["signed"], false);
        let claims = entry["no_claim"].as_object().unwrap();
        assert!(claims.len() == 8 && claims.values().all(|v| v == false));
    }
    let actual = |id: &str| &results.iter().find(|v| v["id"] == id).unwrap()["actual"];
    // Revision 2 multiplies the volume as reported, 26,465.4 cy, not the longer product behind it.
    assert_eq!(actual("KA-WST-08")["mass_st"], "15879.24");
    assert_eq!(actual("KA-WST-72")["mixed_date_refusal"], "FWASTE-REF-123");
    assert_eq!(actual("KA-WST-83")["flow_screen_delta"], "-1");
    assert_eq!(actual("KA-WST-83")["schedule_witness"], "schedule_failed");
    assert_eq!(actual("KA-WST-11")["minimax"], "A");
    assert_eq!(actual("KA-WST-39")["residual_ug"], "1006784311400");
    assert_eq!(actual("KA-WST-57")["us_gaap_within_limit"], "false");
    assert_eq!(actual("KA-WST-57")["ifrs_within_limit"], "true");

    // A superseded revision, and a case another runner owns, are refused.
    for (id, revision) in [
        ("KA-WST-08", Some(1)),
        ("KA-WST-16", Some(1)),
        ("KA-WST-72", Some(1)),
        ("KA-WST-47", Some(1)),
        ("KA-WST-05", None),
        ("KA-WST-01", None),
    ] {
        let err = reg.domain_answers(Some((id, revision))).unwrap_err();
        assert_eq!(err.code, RefCode::Ref541, "{id} {revision:?}");
        assert_eq!(envelope(&err)["exit"], 8);
    }

    let bytes = serde_json::to_vec(&results).unwrap();
    step(
        "the_cases_of_crates_that_open_at_m1_run_at_their_active_revision_only",
        started,
        &bytes,
        &[],
    );
}

/// A fixture that passes whatever its inputs are checks nothing. Change each input in turn, lock the altered case, and
/// the calculation must still run and give another answer. One factor is not enough for every input: a plant already
/// large enough for all the gas earns no more at ten times the size.
#[test]
fn every_input_of_the_gas_contract_and_survey_cases_reaches_an_answer() {
    let started = Instant::now();
    let (raw, lock) = texts();
    let reg = register();
    let mut reached = 0;
    for number in [
        "09", "10", "11", "12", "13", "31", "35", "36", "39", "46", "47", "48", "51", "52", "53",
        "57", "67", "68", "75",
    ] {
        let id = format!("KA-WST-{number}");
        let revision = reg.row(&id).unwrap().active().revision;
        let fixture = reg.fixture(&id, revision).unwrap();
        let from = raw.find(&format!("id = \"{id}\"\n")).unwrap();
        let part = format!("r{revision}.fixture");
        let line = |inputs: &BTreeMap<String, String>| {
            let runner = format!("fwaste-gaterun ka run {id}");
            let locked = json!({
                "id": id, "part": part, "inputs": inputs, "expected": fixture.expected, "runner": runner
            });
            let bytes = fwaste_wire::canonical::to_canonical_bytes(&locked).unwrap();
            let digest = fwaste_verify::digest(xtask::ka::PART_KIND, &bytes);
            format!("{id} {part} {digest}")
        };
        for (key, value) in fixture.inputs {
            let old = format!("{key} = \"{value}\"");
            let at = from + raw[from..].find(&old).unwrap();
            // Ten times, a tenth and 1.1 times.
            let another_answer = [(10, 0), (1, 1), (11, 1)]
                .into_iter()
                .any(|(times, places)| {
                    let other = scaled(value, times, places);
                    let mut text = raw.clone();
                    text.replace_range(at..at + old.len(), &format!("{key} = \"{other}\""));
                    let mut inputs = fixture.inputs.clone();
                    inputs.insert(key.clone(), other);
                    let lock = once(&lock, &line(fixture.inputs), &line(&inputs));
                    let refused = Register::parse(&text, &lock)
                        .unwrap_or_else(|r| panic!("{id} {key}: {}", shown(&r)))
                        .domain_answers(Some((id.as_str(), None)));
                    // "expected ..., obtained ..." is a wrong answer. An input out of range gives another cause.
                    refused.is_err_and(|r| {
                        r.code == RefCode::Ref541 && r.cause.contains(", obtained ")
                    })
                });
            assert!(
                another_answer,
                "{id} gives the same answers whatever {key} is"
            );
            reached += 1;
        }
    }
    assert_eq!(reached, 120);
    step(
        "every_input_of_the_gas_contract_and_survey_cases_reaches_an_answer",
        started,
        reached.to_string().as_bytes(),
        &["FWASTE-REF-541"],
    );
}

/// A plain decimal times `times`, over ten to the `places`, exactly.
fn scaled(value: &str, times: u128, places: usize) -> String {
    let places = places
        + value
            .split_once('.')
            .map_or(0, |(_, fraction)| fraction.len());
    let digits: u128 = value.replace('.', "").parse().unwrap();
    let digits = format!("{:0width$}", digits * times, width = places + 1);
    match digits.split_at(digits.len() - places) {
        (whole, "") => whole.to_string(),
        (whole, fraction) => format!("{whole}.{fraction}"),
    }
}

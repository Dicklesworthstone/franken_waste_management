//! BD-135 (`GATE-FIELD-01`, `ADR-FIELD-01`, `ADR-FIELD-03`, `ADR-FIELD-04`, `INV-FIELD-1`,
//! `INV-FIELD-2`, `INV-P3`) integration, static lint, refusal, boundary, property, and fuzz tests.
//!
//! Verifies static read-only lint on `fwaste-ingest/src/field/`, planted write-handle and
//! write-scoped credential refusals (`FWASTE-REF-303`), quarantine/consent/compartment isolation
//! (`FWASTE-REF-254`, `FWASTE-REF-250`, `FWASTE-REF-705`), Shadow study boundaries (`FWASTE-REF-444`,
//! `FWASTE-REF-445`), shrinking properties, canonical round-trips, and lexer/grant parser fuzzing.

use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::field::connector::{
    CompartmentReadTarget, ConnectorGrant, ConsentStatus, CredentialScope, DropState, ExportDrop,
    ExportKind, ReadOnlyLintReport, ShadowClaimKind, ShadowStudyDesign, TenantCompartment,
    admit_drop_to_compartment, check_shadow_study_boundary, enforce_field_read_only_lint,
    ingest_file_drop, lint_rust_source_read_only, map_drop_schema, parse_connector_grant_json,
    strip_rust_comments_and_strings,
};
use fwaste_ingest::refusals::{IngestRefusal, codes};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::claimcheck;
use fwaste_wire::schema::{envelope_schema, validate};
use proptest::prelude::*;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let base = std::env::var_os("CARGO_TARGET_TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!("fwaste-bd135-{tag}-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct StepLog<'a> {
    step: &'a str,
    command: &'a str,
    exit_code: u8,
    envelope_bytes: &'a [u8],
    elapsed_ms: u64,
    refusal_codes: &'a [&'a str],
    next_actions: Vec<serde_json::Value>,
}

fn log_step(s: StepLog<'_>) {
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-FIELD-01",
            "bead": "BD-135",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": s.step,
            "command": s.command,
            "exit_code": s.exit_code,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(s.envelope_bytes)),
            "duration_ms": s.elapsed_ms,
            "refusal_codes": s.refusal_codes,
            "next_actions": s.next_actions,
        })
    );
}

fn assert_refusal_envelope(
    refusal: &IngestRefusal,
    expected_code: u16,
    expected_exit: u8,
    verb: &str,
    as_of: &str,
) -> Vec<u8> {
    assert_eq!(refusal.code, expected_code);
    let env = refusal.envelope(verb, as_of);
    assert_eq!(env.exit.code(), expected_exit);
    assert_eq!(
        env.refusals[0].code,
        format!("FWASTE-REF-{expected_code:03}")
    );
    let bytes = to_canonical_bytes(&env).expect("canonical envelope");
    let v: serde_json::Value = serde_json::from_slice(&bytes).expect("parse envelope");
    assert_eq!(validate(&envelope_schema(), &v), Vec::<String>::new());
    assert_eq!(claimcheck::check_envelope(&bytes).unwrap(), Vec::new());
    bytes
}

fn consented_grant(tenant_id: &str) -> ConnectorGrant {
    let kinds = BTreeSet::from([
        ExportKind::ScaleHouseTickets,
        ExportKind::TelematicsStops,
        ExportKind::BillingAccounts,
    ]);
    ConnectorGrant::new(
        format!("grant:{tenant_id}:ro-1"),
        tenant_id,
        "scalehouse-drop-collector",
        kinds,
        CredentialScope::ReadOnlyFileDrop,
        ConsentStatus::Consented {
            agreement_ref: "dpa:2027-01-15-v1".into(),
            signed_date: Date::new(2027, 1, 15).unwrap(),
            retention_days: 365,
            dpa_sha256: format!("sha256:{}", "a".repeat(64)),
        },
        TxTime::parse("2027-01-16T00:00:00Z").unwrap(),
    )
    .expect("valid read-only grant")
}

#[test]
fn gate_field_01_real_field_tree_passes_static_readonly_lint_and_planted_write_fails() {
    let t0 = Instant::now();
    let real_field_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/field");
    let report = enforce_field_read_only_lint(&real_field_dir)
        .expect("real fwaste-ingest/src/field/ must pass INV-FIELD-1 static lint");
    assert!(report.passed);
    assert!(
        report.files_scanned >= 3,
        "expected >= 3 field source files (mod.rs, connector.rs, join_report.rs), got {}",
        report.files_scanned
    );
    assert!(report.violations.is_empty());

    // Canonical round-trip of ReadOnlyLintReport.
    let raw1 = to_canonical_bytes(&report).unwrap();
    let dec: ReadOnlyLintReport = serde_json::from_slice(&raw1).unwrap();
    assert_eq!(dec, report);
    assert_eq!(to_canonical_bytes(&dec).unwrap(), raw1);

    log_step(StepLog {
        step: "gate_field_01_readonly_lint_pass",
        command: "fwaste-mirror field-lint-readonly --src-dir ingest/crates/fwaste-ingest/src/field",
        exit_code: 0,
        envelope_bytes: &raw1,
        elapsed_ms: t0.elapsed().as_millis() as u64,
        refusal_codes: &[],
        next_actions: Vec::new(),
    });

    // Planted write handle in a temporary connector directory MUST be caught with FWASTE-REF-303!
    let t1 = Instant::now();
    let tmp = TempDir::new("planted-write");
    fs::write(
        tmp.path().join("clean.rs"),
        "// Comment mentioning fs::write and File::create must not trigger false positive\n\
         pub fn read_only(s: &str) -> &'static str { \"OpenOptions::new()\" }\n",
    )
    .unwrap();
    fs::write(
        tmp.path().join("planted_writer.rs"),
        "use std::fs;\n\
         pub fn sneaky_write(p: &std::path::Path) {\n\
             let _ = fs::write(p, b\"mutation\");\n\
         }\n",
    )
    .unwrap();

    let err = enforce_field_read_only_lint(tmp.path()).unwrap_err();
    let refusal = err
        .refusal()
        .expect("planted write must raise FWASTE-REF-303");
    let env_bytes = assert_refusal_envelope(
        refusal,
        codes::REF_CONNECTOR_WRITE_CAP,
        7,
        "field.connector.status",
        "2027-02-01T00:00:00Z",
    );
    assert_eq!(
        refusal.next().argv,
        vec!["fwaste", "field", "connector", "status"]
    );
    assert!(
        refusal
            .evidence
            .iter()
            .any(|e| e.contains("planted_writer.rs:3") && e.contains("fs::write")),
        "expected planted_writer.rs:3 fs::write in evidence, got {:?}",
        refusal.evidence
    );

    log_step(StepLog {
        step: "gate_field_01_planted_write_handle_ref_303",
        command: "fwaste-mirror field-lint-readonly --src-dir <planted-write-dir>",
        exit_code: 7,
        envelope_bytes: &env_bytes,
        elapsed_ms: t1.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-303"],
        next_actions: vec![serde_json::to_value(refusal.next()).unwrap()],
    });
}

#[test]
fn gate_field_01_planted_write_scoped_credential_refused_with_ref_303() {
    let t0 = Instant::now();
    let kinds = BTreeSet::from([ExportKind::ScaleHouseTickets]);
    let err = ConnectorGrant::new(
        "grant:bad-write",
        "tenant:alpha",
        "erp-connector",
        kinds,
        CredentialScope::parse_strict("scalehouse:write"),
        ConsentStatus::NotConsented,
        TxTime::parse("2027-02-01T00:00:00Z").unwrap(),
    )
    .unwrap_err();
    let refusal = err
        .refusal()
        .expect("write-scoped grant must raise REF-303");
    let bytes = assert_refusal_envelope(
        refusal,
        codes::REF_CONNECTOR_WRITE_CAP,
        7,
        "field.connector.status",
        "2027-02-01T00:00:00Z",
    );
    assert_eq!(
        refusal.next().argv,
        vec!["fwaste", "field", "connector", "status"]
    );

    // Tampered deserialized JSON grant carrying WriteCapability must ALSO fail REF-303!
    let bad_json = br#"{
      "grant_id": "grant:tampered",
      "tenant_id": "tenant:alpha",
      "connector_name": "drop",
      "allowed_kinds": ["scale_house_tickets"],
      "transport": "file_drop_only",
      "scope": {"kind": "write_capability", "scope": "s3:PutObject"},
      "consent": {"status": "not_consented"},
      "issued_at": "2027-02-01T00:00:00Z",
      "revoked": false
    }"#;
    let err_json = parse_connector_grant_json(bad_json).unwrap_err();
    assert_eq!(
        err_json.refusal().unwrap().code,
        codes::REF_CONNECTOR_WRITE_CAP
    );

    log_step(StepLog {
        step: "gate_field_01_write_scoped_credential_ref_303",
        command: "fwaste-mirror field-ingest-drop --grant write_scoped.json",
        exit_code: 7,
        envelope_bytes: &bytes,
        elapsed_ms: t0.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-303"],
        next_actions: vec![serde_json::to_value(refusal.next()).unwrap()],
    });
}

#[test]
fn quarantine_open_field_2_consent_and_tenant_compartment_wall_boundaries() {
    let t0 = Instant::now();
    let received = TxTime::parse("2027-02-10T14:00:00Z").unwrap();

    // 1. Unconsented tenant (`OPEN-FIELD-2` fail-closed default): drop lands in Quarantine,
    //    maps cleanly, then admission is REFUSED (no tenant data admitted without consent!).
    let unconsented = ConnectorGrant::new(
        "grant:unconsented",
        "tenant:beta",
        "drop-collector",
        BTreeSet::from([ExportKind::ScaleHouseTickets]),
        CredentialScope::ReadOnlyFileDrop,
        ConsentStatus::NotConsented,
        received,
    )
    .unwrap();
    let q_drop = ingest_file_drop(
        &unconsented,
        "drop:beta-1",
        ExportKind::ScaleHouseTickets,
        b"ticket_id,net_tons\nT1,12.50\n",
        received,
    )
    .unwrap();
    assert!(matches!(q_drop.state, DropState::Quarantined { .. }));
    assert_eq!(q_drop.tenant_id, "tenant:beta");

    // Trying to admit while still Quarantined -> FWASTE-REF-254 (exit 4) once consented,
    // and while unconsented -> FWASTE-REF-250 (exit 7).
    let mapped_unconsented = map_drop_schema(&q_drop, "map:tickets-v1", true, "").unwrap();
    let err_no_consent = admit_drop_to_compartment(&unconsented, &mapped_unconsented).unwrap_err();
    assert_eq!(
        err_no_consent.refusal().unwrap().code,
        codes::REF_RIGHTS_DENIED
    );

    // Schema drift keeps drop quarantined with FWASTE-REF-254 (exit 4, fwaste field quarantine show).
    let err_drift =
        map_drop_schema(&q_drop, "map:tickets-v1", false, "missing net_tons column").unwrap_err();
    let ref_drift = err_drift.refusal().unwrap();
    assert_refusal_envelope(
        ref_drift,
        codes::REF_QUARANTINED,
        4,
        "field.connector.status",
        "2027-02-10T00:00:00Z",
    );
    assert_eq!(
        ref_drift.next().argv,
        vec!["fwaste", "field", "quarantine", "show"]
    );

    // 2. Consented tenant: Quarantined -> Mapped -> Admitted -> TenantCompartment wall (`INV-FIELD-2`)!
    let grant_a = consented_grant("tenant:alpha");
    let drop_a = ingest_file_drop(
        &grant_a,
        "drop:alpha-1",
        ExportKind::ScaleHouseTickets,
        b"ticket_id,net_tons\nT100,18.25\n",
        received,
    )
    .unwrap();
    let mapped_a = map_drop_schema(&drop_a, "map:tickets-v1", true, "").unwrap();
    let admitted_a = admit_drop_to_compartment(&grant_a, &mapped_a).unwrap();
    admitted_a.verify_provenance().unwrap();

    // Byte-identical round-trip of ExportDrop.
    let drop_bytes = to_canonical_bytes(&admitted_a).unwrap();
    let drop_rt: ExportDrop = serde_json::from_slice(&drop_bytes).unwrap();
    assert_eq!(drop_rt, admitted_a);
    assert_eq!(to_canonical_bytes(&drop_rt).unwrap(), drop_bytes);

    let mut comp = TenantCompartment::new("tenant:alpha").unwrap();
    comp.insert_admitted(admitted_a).unwrap();

    // Same-tenant read succeeds and preserves tenant_id on receipt.
    let got = comp
        .read_drop(
            &CompartmentReadTarget::SameTenantShadow {
                tenant_id: "tenant:alpha".into(),
            },
            "drop:alpha-1",
        )
        .unwrap();
    assert_eq!(got.tenant_id, "tenant:alpha");

    // Boundary REF-705: Shadow -> PublicTwin and Shadow -> OtherTenant propagate unchanged!
    let err_twin = comp
        .read_drop(&CompartmentReadTarget::PublicTwin, "drop:alpha-1")
        .unwrap_err();
    let ref_twin = err_twin.refusal().unwrap();
    let bytes_705 = assert_refusal_envelope(
        ref_twin,
        codes::REF_SHADOW_TO_TWIN_OR_TENANT,
        7,
        "field.connector.status",
        "2027-02-10T00:00:00Z",
    );
    assert_eq!(ref_twin.next().why, "block and audit");

    let err_other = comp
        .read_drop(
            &CompartmentReadTarget::OtherTenant {
                tenant_id: "tenant:rival".into(),
            },
            "drop:alpha-1",
        )
        .unwrap_err();
    assert_eq!(
        err_other.refusal().unwrap().code,
        codes::REF_SHADOW_TO_TWIN_OR_TENANT
    );

    // Boundary REF-444 & REF-445: Shadow evaluation design checks propagate unchanged!
    let err_444 = check_shadow_study_boundary(None, ShadowClaimKind::ContrastOnly).unwrap_err();
    let ref_444 = err_444.refusal().unwrap();
    assert_refusal_envelope(
        ref_444,
        codes::REF_SHADOW_NO_DESIGN,
        3,
        "shadow.study",
        "2027-02-10T00:00:00Z",
    );
    assert_eq!(ref_444.next().argv, vec!["fwaste", "robot-docs", "study"]);

    let contrast_design = ShadowStudyDesign::ContrastOnly {
        design_id: "design:c1".into(),
    };
    check_shadow_study_boundary(Some(&contrast_design), ShadowClaimKind::ContrastOnly).unwrap();
    let err_445 = check_shadow_study_boundary(Some(&contrast_design), ShadowClaimKind::CausalLift)
        .unwrap_err();
    let ref_445 = err_445.refusal().unwrap();
    assert_refusal_envelope(
        ref_445,
        codes::REF_SHADOW_UNRANDOMIZED_CAUSAL,
        3,
        "shadow.study",
        "2027-02-10T00:00:00Z",
    );
    assert_eq!(ref_445.next().why, "report a contrast");

    log_step(StepLog {
        step: "boundary_ref_705_444_445_wall_and_study",
        command: "fwaste-mirror field-ingest-drop --read-target public_twin",
        exit_code: 7,
        envelope_bytes: &bytes_705,
        elapsed_ms: t0.elapsed().as_millis() as u64,
        refusal_codes: &["FWASTE-REF-705"],
        next_actions: vec![serde_json::to_value(ref_twin.next()).unwrap()],
    });
}

#[test]
fn fuzz_grant_parser_and_rust_lexer_defect_corpus_no_panics() {
    let bad_grants: &[&[u8]] = &[
        b"",
        b"{}",
        b"\xff\xfe",
        b"{\"grant_id\":\"g1\",\"unknown\":true}",
        br#"{"grant_id":"","tenant_id":"t","connector_name":"c","allowed_kinds":["scale_house_tickets"],"transport":"file_drop_only","scope":{"kind":"read_only_file_drop"},"consent":{"status":"not_consented"},"issued_at":"2027-01-01T00:00:00Z","revoked":false}"#,
    ];
    for seed in bad_grants {
        assert!(parse_connector_grant_json(seed).is_err());
    }

    // Malformed / pathological Rust lexer edge cases (unclosed block comments, nested comments,
    // escaped quotes, raw strings, lifetimes, char quotes, unicode).
    let lexer_seeds = [
        "/* unclosed /* nested comment",
        "r###\"unclosed raw string",
        "\"unclosed string \\\"",
        "fn f<'a>(x: &'a str) { let c = '\\''; let q = '\"'; }",
        "let s = \"fs::write(a, b)\"; /* File::create(x) */ // Command::new(\"sh\")",
        "use std::fs;\nfn bad() { fs :: write(\"a\", b\"1\"); }",
    ];
    for (idx, seed) in lexer_seeds.iter().enumerate() {
        let stripped = strip_rust_comments_and_strings(seed);
        let violations = lint_rust_source_read_only("fuzz.rs", seed);
        if idx == 5 {
            assert!(
                !violations.is_empty(),
                "obfuscated `fs :: write` must be caught by lint"
            );
        } else {
            assert!(
                violations.is_empty(),
                "comment/string/lifetime seed #{idx} must not produce false positive: {violations:?} (stripped={stripped:?})"
            );
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// INV-FIELD-1 & INV-P3: Any non-read-only credential scope refuses FWASTE-REF-303, and any
    /// planted write handle in generated Rust source is caught by `lint_rust_source_read_only`.
    #[test]
    fn prop_inv_field_1_and_p3_no_write_scope_or_handle(
        raw_scope in "[a-zA-Z0-9:_*./-]{1,24}",
        primitive_idx in 0usize..6,
    ) {
        let parsed = CredentialScope::parse_strict(&raw_scope);
        let kinds = BTreeSet::from([ExportKind::ScaleHouseTickets]);
        let ts = TxTime::parse("2027-02-01T00:00:00Z").unwrap();
        let res = ConnectorGrant::new(
            "grant:prop",
            "tenant:prop",
            "drop",
            kinds,
            parsed.clone(),
            ConsentStatus::NotConsented,
            ts,
        );
        if parsed.is_read_only() {
            prop_assert!(res.is_ok());
        } else {
            let err = res.unwrap_err();
            prop_assert_eq!(err.refusal().unwrap().code, codes::REF_CONNECTOR_WRITE_CAP);
        }

        let planted_calls = [
            "std::fs::write(path, data);",
            "std::fs::File::create(path);",
            "std::fs::OpenOptions::new().write(true);",
            "std::process::Command::new(\"rm\");",
            "std::net::TcpStream::connect(\"127.0.0.1:80\");",
            "client.post(url);",
        ];
        let code = format!("pub fn f() {{ {} }}", planted_calls[primitive_idx]);
        let violations = lint_rust_source_read_only("planted.rs", &code);
        prop_assert!(!violations.is_empty(), "planted write call must be caught: {code}");
    }

    /// INV-FIELD-2: Distinct tenants NEVER read each other's compartment drops (`FWASTE-REF-705`).
    #[test]
    fn prop_inv_field_2_tenant_compartment_isolation(
        t_a in "[a-z]{3,10}",
        t_b in "[a-z]{3,10}",
    ) {
        prop_assume!(t_a != t_b);
        let tenant_a = format!("tenant:{t_a}");
        let tenant_b = format!("tenant:{t_b}");
        let grant_a = consented_grant(&tenant_a);
        let ts = TxTime::parse("2027-02-10T00:00:00Z").unwrap();
        let drop = ingest_file_drop(&grant_a, "d1", ExportKind::ScaleHouseTickets, b"x", ts).unwrap();
        let mapped = map_drop_schema(&drop, "map:v1", true, "").unwrap();
        let admitted = admit_drop_to_compartment(&grant_a, &mapped).unwrap();
        let mut comp = TenantCompartment::new(&tenant_a).unwrap();
        comp.insert_admitted(admitted).unwrap();

        let err = comp.read_drop(
            &CompartmentReadTarget::OtherTenant { tenant_id: tenant_b },
            "d1",
        ).unwrap_err();
        prop_assert_eq!(err.refusal().unwrap().code, codes::REF_SHADOW_TO_TWIN_OR_TENANT);
    }
}

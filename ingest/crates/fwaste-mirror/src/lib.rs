//! `fwaste-mirror`: non-agent operator CLI for mirroring public datasets into the content-addressed bitemporal
//! store (`CAS` + `fsqlite =0.5.1`), checking dataset rights, running endpoint/semantic sentinels and dialect rules,
//! verifying capture reports, and executing backup + restore drills (`ADR-DATA-01`, `BD-001`..`BD-006b`).
//!
//! Every invocation emits one canonical `FMT-ENV-1` JSON envelope on stdout and returns an exact §12 exit code.

#![forbid(unsafe_code)]

use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::compile::adapters::{
    CaRdrsYear, ca_rdrs_years, parse_ca_rdrs_export, parse_ca_swis_export, parse_tx_as187_csv,
};
use fwaste_ingest::compile::check_staleness_clock;
use fwaste_ingest::compile::cumulative::{
    AnnualTableInput, FacilityYearTotal, compile_cumulative_disposal,
};
use fwaste_ingest::compile::f3_eval::{
    F3Market, KillTriggerPolicy, evaluate_f3_gate_twin_01, replay_f3_pairs, replay_f3_policies,
};
use fwaste_ingest::compile::forecast_tape::{
    ForecastTapeCandidate, register_forecast_tape_n, verify_forecast_tape_offline,
};
use fwaste_ingest::compile::holdout::{
    parse_mi_capacity_table, parse_mi_egle_with_dialect, parse_nc_deq_csv,
    reproduce_mi_capacity_table, reproduce_nc_capacity_table,
};
use fwaste_ingest::compile::identity::{
    GhgrpFacilityRecord, LmopLandfillRecord, crosswalk_lmop_ghgrp,
};
use fwaste_ingest::compile::identity_relations::{
    authorize_unit_mass_pooling, canonical_gate_twin_09_m1_scenario, evaluate_gate_twin_09_m1,
    forbid_geometry_union, parse_identity_scenario_json,
};
use fwaste_ingest::compile::owners::OwnerAliasTable;
use fwaste_ingest::compile::work_queue::{WorkQueueItem, filter_queue_by_market, rank_work_queue};
use fwaste_ingest::dialects::{
    ClosureYear, DialectRuleId, GaRawRow, GhgrpWasteMethodRow, NySourceCrs,
    check_indiana_truncation_with_dialect, decode_npri_cp1252, deduplicate_ghgrp_method_rows_e609,
    encode_utf16le_no_bom, parse_bc_ams_with_dialect, parse_closure_year_with_dialect,
    parse_ga_with_dialect, parse_ny_coord_with_dialect, parse_swis_with_dialect,
    parse_tx_coord_with_dialect, strict_check_indiana_row_count, strict_decode_npri_utf8,
    strict_naive_ghgrp_sum, strict_parse_bc_ams, strict_parse_closure_year, strict_parse_ga_rows,
    strict_parse_ny_coord, strict_parse_swis, strict_parse_tx_coord,
};
use fwaste_ingest::field::connector::{
    CompartmentReadTarget, ExportKind, ShadowClaimKind, ShadowStudyDesign, TenantCompartment,
    admit_drop_to_compartment, enforce_field_read_only_lint, ingest_file_drop, map_drop_schema,
    parse_connector_grant_json,
};
use fwaste_ingest::field::join_report::{
    GateField02Outcome, M1_DEADLINE, MAX_SAMPLE_JSON_BYTES, evaluate_gate_field_02_m1,
    evaluate_shadow_leakage_claim, parse_consented_sample_json, request_per_account_point_mass,
};
use fwaste_ingest::licence::{IntendedUse, RightsRegistry, evaluate_use, lint_store};
use fwaste_ingest::mirror::{
    DB_FILE, ExportLease, MirrorStore, SnapshotInput, StagedArchive, WarcDates, WarcImport,
};
use fwaste_ingest::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_ingest::sentinel::{
    SubmissionProvenance, check_independent_validation, evaluate_sentinel, gate_data_04_fixtures,
};
use fwaste_ingest::sources::{FetchStatus, KnownAtCut, LicenceTier};
use fwaste_wire::canonical::diagnostic_text;
use fwaste_wire::envelope::{Determinism, Envelope, ExitCode, FmtEnv1, NextAction, World};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;

const DEFAULT_AS_OF: &str = "2026-12-02";

mod catalog;

/// Execute a `fwaste-mirror` CLI command and return `(ExitCode, Envelope)`.
pub fn dispatch(args: &[String]) -> (ExitCode, Envelope) {
    let Some(cmd) = args.first().map(String::as_str) else {
        return usage_envelope("mirror", "missing subcommand; run `fwaste-mirror help`");
    };
    if cmd == "help" || cmd == "--help" || cmd == "-h" {
        return ok_envelope(
            "mirror.help",
            DEFAULT_AS_OF,
            json!({
                "binary": "fwaste-mirror",
                "role": "non-agent operator mirror (ADR-DATA-01)",
                "read": "read --store DIR --source SOURCE --as-known-at UTC [--snapshot-id ID] [--max-age-days DAYS --as-of DATE] [--out FILE]",
                "export_catalog": "export-catalog --store DIR --as-known-at UTC --out NEW_DIR [--source ID]",
                "backup": "backup --store DIR --dest EMPTY_DIR [--lease-id ID --at UTC]",
                "restore": "restore-drill --backup DIR --target EMPTY_DIR [--expected-prefix DIGEST] [--expected-manifest DIGEST]",
                "staged_import": "import-warc accepts --staged-sha256 HEX --expected-responses N together to verify existing T1 objects before admission",
                "retrieval_days": "import-warc --retrieval-days dates each response on its UTC day. Supply the first day with --valid-from and one publication cut with --known-from.",
                "disposal": "twin-cumulative --site ID --hist FILE (--annual FILE [--require-through YEAR] [--rows-sha256 HEX] | --closed-before YEAR)",
                "michigan": "twin-parse-mi (--mi-egle CSV | --mi-table CSV --fiscal-year YYYY [--rows-sha256 HEX]) --source-snapshot ID --valid-from DATE --known-from UTC [--as-of DATE --max-age-days N]",
                "north_carolina": "twin-parse-nc --nc-deq CSV --source-snapshot ID --valid-from DATE --known-from UTC [--as-of DATE --max-age-days N]",
                "market_draws": "twin-f3-eval --markets FILE [--compare-pairs | --compare-policies]",
                "subcommands": [
                    "put",
                    "import-warc",
                    "read",
                    "snapshots",
                    "export-catalog",
                    "status",
                    "quarantine",
                    "backup",
                    "restore-drill",
                    "expire",
                    "lease-register",
                    "lease-check",
                    "lint-rights",
                    "check-rights",
                    "check-gate-data-03",
                    "check-gate-data-04",
                    "check-circular",
                    "check-capture-report",
                    "twin-crosswalk",
                    "twin-owner-resolve",
                    "twin-cumulative",
                    "twin-parse-tx",
                    "twin-parse-ca",
                    "twin-tasks",
                    "twin-parse-mi",
                    "twin-parse-nc",
                    "twin-forecast-tape",
                    "twin-f3-eval",
                    "twin-identity-relations",
                    "field-ingest-drop",
                    "field-lint-readonly",
                    "field-join-report"
                ]
            }),
        );
    }

    let rest = &args[1..];
    let verb = format!("mirror.{cmd}");
    let res = match cmd {
        "put" => cmd_put(rest),
        "import-warc" => cmd_import_warc(rest),
        "read" => cmd_read(rest),
        "snapshots" => cmd_snapshots(rest),
        "export-catalog" => return catalog::dispatch(rest),
        "status" => cmd_status(rest),
        "quarantine" => cmd_quarantine(rest),
        "backup" => cmd_backup(rest),
        "restore-drill" => cmd_restore_drill(rest),
        "expire" => cmd_expire(rest),
        "lease-register" => cmd_lease_register(rest),
        "lease-check" => cmd_lease_check(rest),
        "lint-rights" => cmd_lint_rights(rest),
        "check-rights" => cmd_check_rights(rest),
        "check-gate-data-03" => cmd_check_gate_data_03(rest),
        "check-gate-data-04" => cmd_check_gate_data_04(rest),
        "check-circular" => cmd_check_circular(rest),
        "check-capture-report" => cmd_check_capture_report(rest),
        "twin-crosswalk" => cmd_twin_crosswalk(rest),
        "twin-owner-resolve" => cmd_twin_owner_resolve(rest),
        "twin-cumulative" => cmd_twin_cumulative(rest),
        "twin-parse-tx" => cmd_twin_parse_tx(rest),
        "twin-parse-ca" => cmd_twin_parse_ca(rest),
        "twin-tasks" => cmd_twin_tasks(rest),
        "twin-parse-mi" | "twin-parse-nc" => return cmd_twin_parse_holdout(cmd, &verb, rest),
        "twin-forecast-tape" => cmd_twin_forecast_tape(rest),
        "twin-f3-eval" => cmd_twin_f3_eval(rest),
        "twin-identity-relations" => cmd_twin_identity_relations(rest),
        "field-ingest-drop" => cmd_field_ingest_drop(rest),
        "field-lint-readonly" => cmd_field_lint_readonly(rest),
        "field-join-report" => return cmd_field_join_report(&verb, rest),
        other => {
            return usage_envelope(
                "mirror",
                &format!("unknown subcommand {other:?}; run `fwaste-mirror help`"),
            );
        }
    };

    match res {
        Ok((as_of, value)) => ok_envelope(&verb, &as_of, value),
        Err(err) => err_envelope(&verb, DEFAULT_AS_OF, err),
    }
}

/// Reject non-UTF-8 arguments before opening a store or output file.
pub fn invalid_arguments() -> (ExitCode, Envelope) {
    usage_envelope("mirror", "supply UTF-8 arguments and paths")
}

/// Validate the actual response before releasing either its status or its bytes.
/// A write may already have happened when encoding fails. Never retry it here.
pub fn encode_envelope(env: &Envelope) -> (ExitCode, Vec<u8>) {
    if let Ok(bytes) = env.to_canonical_bytes() {
        return (env.exit, bytes);
    }
    let mut failure = IngestRefusal::new(531, "mirror response cannot be represented as FMT-ENV-1")
        .envelope("mirror", &instant(DEFAULT_AS_OF));
    let action = NextAction::human(
        "Check the store and any output files before retrying. Inspect the input for invalid text or numbers.",
    );
    failure.refusals[0].next = action.clone();
    failure.next_actions = vec![action];
    (
        failure.exit,
        failure
            .to_canonical_bytes()
            .expect("constant verification failure"),
    )
}

// A civil date denotes the start of that day in the simulation. Preserve
// full transaction instants and the separate result.as_known_at retrieval cut.
fn instant(as_of: &str) -> String {
    if as_of.len() == 10 {
        format!("{as_of}T00:00:00Z")
    } else {
        as_of.to_owned()
    }
}

fn ok_envelope(verb: &str, as_of: &str, mut result: Value) -> (ExitCode, Envelope) {
    if let Some(fields) = result.as_object_mut() {
        fields.entry("kind").or_insert_with(|| json!("report"));
    }
    (
        ExitCode::Ok,
        Envelope {
            fmt: FmtEnv1,
            ok: true,
            exit: ExitCode::Ok,
            verb: verb.to_string(),
            world: World::Sim,
            mandate: None,
            principal: None,
            plan_digest: None,
            as_of: instant(as_of),
            determinism: Determinism::Bitwise,
            result: Some(result),
            refusals: Vec::new(),
            next_actions: Vec::new(),
            receipts: Vec::new(),
            no_claim: NoClaimFlags::NONE,
        },
    )
}

fn usage_envelope(verb: &str, msg: &str) -> (ExitCode, Envelope) {
    err_envelope(verb, DEFAULT_AS_OF, IngestError::Usage(msg.to_string()))
}

fn err_envelope(verb: &str, as_of: &str, err: IngestError) -> (ExitCode, Envelope) {
    let exit = err.exit();
    let (msg, next) = match err {
        IngestError::Refused(r) => {
            let mut env = r.envelope(verb, &instant(as_of));
            // These operators are inspecting a store without an agent catalog or pin.
            let repair = match (verb, r.code) {
                (
                    "mirror.twin-parse-mi" | "mirror.twin-parse-nc",
                    codes::REF_QUARANTINED | codes::REF_SEMANTIC_DRIFT,
                ) => {
                    "Check the dated state release, headers, units, facility keys and printed totals. Restore the original rows before retrying the same comparison."
                }
                ("mirror.twin-f3-eval", codes::REF_REPLAY_MISMATCH) => {
                    "Keep the direct evaluation. Run fwaste-mirror twin-f3-eval on the same markets without --compare-pairs and inspect the first divergent draw or timeout."
                }
                ("mirror.export-catalog", codes::REF_RIGHTS_DENIED | codes::REF_T3_ISOLATED) => {
                    "Run fwaste-mirror lint-rights on the same store and cut. Check the source, registered release, tier and local use before exporting a new catalog."
                }
                ("mirror.lint-rights" | "mirror.check-rights", codes::REF_T3_ISOLATED) => {
                    "Keep this release isolated. Check internal_t3_isolated_lane with fwaste-mirror check-rights."
                }
                ("mirror.lint-rights" | "mirror.check-rights", codes::REF_RIGHTS_DENIED) => {
                    "Match the source, release and intended use to the registered grant. Run fwaste-mirror check-rights before using the data."
                }
                ("mirror.read", codes::REF_FETCH_NOT_ABSENCE) => {
                    "Run fwaste-mirror quarantine on the same store and cut. Retry the failed or incomplete fetch before treating this release as complete."
                }
                ("mirror.read", codes::REF_QUARANTINED) => {
                    "Run fwaste-mirror quarantine on the same store and cut. Inspect the schema and revalidate the parser before reading this release."
                }
                ("mirror.twin-parse-ca", codes::REF_QUARANTINED) => {
                    "Check the original SWIS activity export and any RDRS file. Verify column names, ZIP Code boundaries and row widths before rerunning fwaste-mirror twin-parse-ca."
                }
                ("mirror.read", codes::REF_SEMANTIC_DRIFT) => {
                    "Run fwaste-mirror quarantine on the same store and cut. Review the semantic change and rerun the sentinel."
                }
                _ => return (exit, env),
            };
            let next = NextAction::human(repair);
            env.refusals[0].next = next.clone();
            env.next_actions = vec![next];
            return (exit, env);
        }
        IngestError::Usage(msg) => (
            msg,
            NextAction::human("Run fwaste-mirror help to check flags and subcommands."),
        ),
        IngestError::Missing(msg) => (
            msg,
            NextAction::human("Check the named file or store and supply its correct path."),
        ),
        IngestError::Io(msg) => (
            msg,
            NextAction::human(
                "Check the disk, permissions and store for partial writes before retrying.",
            ),
        ),
    };
    let (_, mut env) = ok_envelope(verb, as_of, json!({ "error": diagnostic_text(&msg) }));
    env.ok = false;
    env.exit = exit;
    env.next_actions.push(next);
    (exit, env)
}

// ============================================================================
// Flag parsing (zero-dep, strict unknown-flag & duplicate-flag rejection)
// ============================================================================

struct Flags {
    kv: BTreeMap<String, String>,
    bools: BTreeMap<String, bool>,
}

impl Flags {
    fn parse(args: &[String], allowed_kv: &[&str], bool_flags: &[&str]) -> IngestResult<Self> {
        let mut kv = BTreeMap::new();
        let mut bools = BTreeMap::new();
        let mut i = 0;
        while i < args.len() {
            let tok = args[i].as_str();
            let Some(name) = tok.strip_prefix("--") else {
                return Err(IngestError::Usage(format!(
                    "unexpected positional argument {tok:?}; use --flag value"
                )));
            };
            if bool_flags.contains(&name) {
                if bools.insert(name.to_string(), true).is_some() {
                    return Err(IngestError::Usage(format!(
                        "duplicate boolean flag --{name}"
                    )));
                }
                i += 1;
            } else if allowed_kv.contains(&name) {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| IngestError::Usage(format!("flag --{name} requires a value")))?;
                if kv.insert(name.to_string(), val.clone()).is_some() {
                    return Err(IngestError::Usage(format!("duplicate flag --{name}")));
                }
                i += 2;
            } else {
                return Err(IngestError::Usage(format!(
                    "unknown flag --{name}; run `fwaste-mirror help`"
                )));
            }
        }
        Ok(Self { kv, bools })
    }

    fn req(&self, key: &str) -> IngestResult<&str> {
        self.kv
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| IngestError::Usage(format!("missing required flag --{key}")))
    }

    fn opt(&self, key: &str) -> Option<&str> {
        self.kv.get(key).map(String::as_str)
    }

    fn has(&self, key: &str) -> bool {
        self.bools.get(key).copied().unwrap_or(false)
    }
}

// ============================================================================
// Subcommand implementations
// ============================================================================

fn cmd_put(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(
        args,
        &[
            "store",
            "source",
            "url",
            "file",
            "tier",
            "rights-ref",
            "parser",
            "valid-from",
            "known-from",
            "status",
            "http-status",
            "retrieval-time",
            "content-type",
            "provenance",
            "quarantine-detail",
        ],
        &["baseline-immutable"],
    )?;
    let store = MirrorStore::open(Path::new(f.req("store")?))?;
    let source = f.req("source")?.to_string();
    let url = f.req("url")?.to_string();
    let file_path = Path::new(f.req("file")?);
    let payload = fs::read(file_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", file_path.display())))?;
    let tier = LicenceTier::parse(f.req("tier")?)?;
    let rights_ref = f.req("rights-ref")?.to_string();
    let parser_version = f.req("parser")?.to_string();
    let valid_from = Date::parse(f.req("valid-from")?)
        .map_err(|e| IngestError::Usage(format!("invalid --valid-from: {e}")))?;
    let known_from = TxTime::parse(f.req("known-from")?)
        .map_err(|e| IngestError::Usage(format!("invalid --known-from: {e}")))?;
    let status = match f.opt("status") {
        Some(s) => FetchStatus::parse(s)?,
        None => FetchStatus::Admitted,
    };
    let http_status = match f.opt("http-status") {
        Some(s) => Some(
            s.parse::<u16>()
                .map_err(|e| IngestError::Usage(format!("invalid --http-status {s:?}: {e}")))?,
        ),
        None => Some(200),
    };
    let retrieval_time = match f.opt("retrieval-time") {
        Some(rt) => {
            TxTime::parse(rt)
                .map_err(|e| IngestError::Usage(format!("invalid --retrieval-time: {e}")))?;
            rt.to_string()
        }
        None => known_from
            .to_rfc3339()
            .ok_or_else(|| IngestError::Usage("known-from out of range".into()))?,
    };

    let mut headers = BTreeMap::new();
    if let Some(ct) = f.opt("content-type") {
        headers.insert("content-type".to_string(), ct.to_string());
    }

    let snap = store.put_snapshot(
        &SnapshotInput {
            source,
            url,
            retrieval_time,
            http_status,
            headers,
            tier,
            rights_ref,
            parser_version,
            valid_from,
            known_from,
            status,
            provenance: f.opt("provenance").map(str::to_string),
            baseline_immutable: f.has("baseline-immutable"),
            quarantine_detail: f.opt("quarantine-detail").map(str::to_string),
        },
        &payload,
    )?;

    let prefix = store.prefix_digest()?;
    Ok((
        valid_from.to_string(),
        json!({
            "snapshot": snap,
            "prefix_digest": prefix,
        }),
    ))
}

fn cmd_import_warc(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(
        args,
        &[
            "store",
            "source",
            "warc",
            "staged-sha256",
            "expected-responses",
            "tier",
            "rights-ref",
            "parser",
            "valid-from",
            "known-from",
        ],
        &["baseline-immutable", "retrieval-days"],
    )?;
    let source = f.req("source")?;
    let warc_path = Path::new(f.req("warc")?);
    let tier = LicenceTier::parse(f.req("tier")?)?;
    let rights_ref = f.req("rights-ref")?;
    let parser_version = f.req("parser")?;
    let valid_from = Date::parse(f.req("valid-from")?)
        .map_err(|e| IngestError::Usage(format!("invalid --valid-from: {e}")))?;
    let known_from = TxTime::parse(f.req("known-from")?)
        .map_err(|e| IngestError::Usage(format!("invalid --known-from: {e}")))?;
    let staged = match (f.opt("staged-sha256"), f.opt("expected-responses")) {
        (None, None) => None,
        (Some(warc_sha256), Some(value)) => Some(StagedArchive {
            warc_sha256,
            responses: value
                .parse()
                .map_err(|_| IngestError::Usage("invalid --expected-responses".into()))?,
        }),
        _ => {
            return Err(IngestError::Usage(
                "supply --staged-sha256 and --expected-responses together".into(),
            ));
        }
    };
    let store = MirrorStore::open(Path::new(f.req("store")?))?;
    let dates = if f.has("retrieval-days") {
        WarcDates::Retrieval
    } else {
        WarcDates::Fixed
    };
    let report = store.import_warc_dated(
        warc_path,
        WarcImport {
            source,
            tier,
            rights_ref,
            parser_version,
            valid_from,
            known_from,
            baseline_immutable: f.has("baseline-immutable"),
            staged,
        },
        dates,
    )?;
    let prefix = store.prefix_digest()?;
    Ok((
        valid_from.to_string(),
        json!({
            "imported_count": report.snapshot_ids.len(),
            "report": report,
            "prefix_digest": prefix,
        }),
    ))
}

fn cmd_read(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(
        args,
        &[
            "store",
            "source",
            "as-known-at",
            "snapshot-id",
            "max-age-days",
            "as-of",
            "out",
        ],
        &[],
    )?;
    let store = MirrorStore::open(Path::new(f.req("store")?))?;
    let source = f.req("source")?;
    let cut = KnownAtCut::parse(f.req("as-known-at")?)?;
    let freshness = if let Some(max_age_s) = f.opt("max-age-days") {
        let max_age: u32 = max_age_s.parse().map_err(|e| {
            IngestError::Usage(format!("invalid --max-age-days {max_age_s:?}: {e}"))
        })?;
        let as_of = Date::parse(f.req("as-of")?)
            .map_err(|e| IngestError::Usage(format!("invalid --as-of: {e}")))?;
        Some((max_age, as_of))
    } else {
        None
    };
    let (snap, bytes) = store.read_at(source, f.opt("snapshot-id"), cut, freshness)?;

    if let Some(out_path) = f.opt("out") {
        let p = Path::new(out_path);
        if let Some(parent) = p.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| IngestError::Io(e.to_string()))?;
        }
        // A read must never truncate its own mirror, a previous export or a link target.
        let mut options = fs::File::options();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut out = options.open(p).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                IngestError::Usage("choose a new file for --out".into())
            } else {
                IngestError::Io(e.to_string())
            }
        })?;
        out.write_all(&bytes)
            .map_err(|e| IngestError::Io(e.to_string()))?;
    }

    Ok((
        snap.valid_from.clone(),
        json!({
            "snapshot": snap,
            "as_known_at": cut.to_rfc3339(),
            "byte_len": bytes.len(),
            "written_to": f.opt("out"),
        }),
    ))
}

fn cmd_snapshots(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["store", "as-known-at", "source"], &[])?;
    let store = MirrorStore::open(Path::new(f.req("store")?))?;
    let cut = KnownAtCut::parse(f.req("as-known-at")?)?;
    let snaps = match f.opt("source") {
        Some(src) => store.snapshots_at(src, cut)?,
        None => store.all_snapshots_at(cut)?,
    };
    Ok((
        DEFAULT_AS_OF.to_string(),
        json!({
            "as_known_at": cut.to_rfc3339(),
            "count": snaps.len(),
            "snapshots": snaps,
        }),
    ))
}

fn cmd_status(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["store", "source", "as-known-at"], &[])?;
    let store = MirrorStore::open(Path::new(f.req("store")?))?;
    let source = f.req("source")?;
    let cut = KnownAtCut::parse(f.req("as-known-at")?)?;
    let snap = store.latest_snapshot_at(source, cut)?;
    let expired = store.expiry_for(&snap.cas_digest)?;
    let mut report = json!({
        "source": source,
        "as_known_at": cut.to_rfc3339(),
        "latest_snapshot": snap,
        "expired": expired,
    });
    if snap.status != snap.effective_status() {
        report["effective_status"] = json!(snap.effective_status());
    }
    Ok((snap.valid_from, report))
}

fn cmd_quarantine(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["store", "as-known-at"], &[])?;
    let store = MirrorStore::open(Path::new(f.req("store")?))?;
    let cut = KnownAtCut::parse(f.req("as-known-at")?)?;
    let tasks = store.quarantine_tasks_at(cut)?;
    Ok((
        DEFAULT_AS_OF.to_string(),
        json!({
            "as_known_at": cut.to_rfc3339(),
            "count": tasks.len(),
            "tasks": tasks,
        }),
    ))
}

fn cmd_backup(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["store", "dest", "at", "lease-id"], &[])?;
    let root = Path::new(f.req("store")?);
    let dest = Path::new(f.req("dest")?);
    let now = match f.opt("at") {
        Some(s) => {
            TxTime::parse(s).map_err(|e| IngestError::Usage(format!("invalid --at: {e}")))?
        }
        None if f.opt("lease-id").is_some() => {
            return Err(IngestError::Usage(
                "flag --at <RFC3339> is required when --lease-id is specified so lease expiry is checked honestly"
                    .into(),
            ));
        }
        None => TxTime::from_unix_seconds(0),
    };
    // Opening a misspelled path or a stage-only directory would initialize
    // a new database and report a successful backup of an empty mirror.
    if !root.symlink_metadata().is_ok_and(|m| m.is_dir())
        || !root
            .join(DB_FILE)
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
    {
        return Err(IngestError::Missing(
            "backup needs an initialized mirror. Check --store and import the capture first".into(),
        ));
    }
    let store = MirrorStore::open(root)?;
    let lease = match f.opt("lease-id") {
        Some(id) => Some(store.verify_export_lease(id, now)?),
        None => None,
    };
    let receipt = store.backup_with_receipt(dest, lease.as_ref(), now)?;
    Ok((
        DEFAULT_AS_OF.to_string(),
        json!({
            "backup_dir": dest.display().to_string(),
            "prefix_digest": receipt.prefix_digest,
            "manifest_digest": receipt.manifest_digest,
        }),
    ))
}

fn cmd_restore_drill(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(
        args,
        &["backup", "target", "expected-prefix", "expected-manifest"],
        &[],
    )?;
    let backup = Path::new(f.req("backup")?);
    let target = Path::new(f.req("target")?);
    let expected = f.opt("expected-prefix");
    let (_restored, report) = MirrorStore::restore_drill_with_manifest(
        backup,
        target,
        expected,
        f.opt("expected-manifest"),
    )?;
    Ok((
        DEFAULT_AS_OF.to_string(),
        serde_json::to_value(report).map_err(|e| IngestError::Io(e.to_string()))?,
    ))
}

fn cmd_expire(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(
        args,
        &["store", "cas-digest", "authority", "reason", "expired-at"],
        &[],
    )?;
    let store = MirrorStore::open(Path::new(f.req("store")?))?;
    let cas_digest = f.req("cas-digest")?;
    let authority = f.req("authority")?;
    let reason = f.req("reason")?;
    let expired_at = TxTime::parse(f.req("expired-at")?)
        .map_err(|e| IngestError::Usage(format!("invalid --expired-at: {e}")))?;
    let expiry = store.expire_payload(cas_digest, authority, reason, expired_at)?;
    let prefix = store.prefix_digest()?;
    Ok((
        DEFAULT_AS_OF.to_string(),
        json!({
            "expiry": expiry,
            "prefix_digest": prefix,
        }),
    ))
}

fn cmd_lease_register(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(
        args,
        &["store", "lease-id", "scope", "expires-at", "authority"],
        &[],
    )?;
    let store = MirrorStore::open(Path::new(f.req("store")?))?;
    let expires_at = TxTime::parse(f.req("expires-at")?)
        .map_err(|e| IngestError::Usage(format!("invalid --expires-at: {e}")))?;
    let lease = ExportLease::new(
        f.req("lease-id")?,
        f.req("scope")?,
        expires_at,
        f.req("authority")?,
    );
    store.register_export_lease(&lease)?;
    Ok((
        DEFAULT_AS_OF.to_string(),
        serde_json::to_value(lease).map_err(|e| IngestError::Io(e.to_string()))?,
    ))
}

fn cmd_lease_check(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["store", "lease-id", "at"], &[])?;
    let store = MirrorStore::open(Path::new(f.req("store")?))?;
    let lease_id = f.req("lease-id")?;
    let at = TxTime::parse(f.req("at")?)
        .map_err(|e| IngestError::Usage(format!("invalid --at: {e}")))?;
    let lease = store.verify_export_lease(lease_id, at)?;
    Ok((
        DEFAULT_AS_OF.to_string(),
        json!({
            "admitted": true,
            "lease": lease,
        }),
    ))
}

fn cmd_lint_rights(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["store", "as-known-at", "use"], &[])?;
    let store = MirrorStore::open(Path::new(f.req("store")?))?;
    let cut = KnownAtCut::parse(f.req("as-known-at")?)?;
    let intended = match f.opt("use") {
        Some(u) => Some(IntendedUse::parse(u)?),
        None => None,
    };
    let registry = RightsRegistry::builtin_m0();
    let report = lint_store(&store, &registry, cut, intended)?;
    if !report.ok() {
        let first = &report.findings[0];
        let code = if first.code == "FWASTE-REF-252" {
            fwaste_ingest::refusals::codes::REF_T3_ISOLATED
        } else {
            fwaste_ingest::refusals::codes::REF_RIGHTS_DENIED
        };
        let mut r = fwaste_ingest::refusals::IngestRefusal::new(
            code,
            format!(
                "rights lint failed with {} finding(s): {}",
                report.findings.len(),
                first.detail
            ),
        )
        .with_arg("<src>", &first.source);
        if let Some(use_case) = intended {
            r = r.with_arg("<u>", use_case.as_str());
        }
        for finding in &report.findings {
            r = r.with_evidence(format!(
                "{} {} ({}): {}",
                finding.snapshot_id, finding.source, finding.code, finding.detail
            ));
        }
        return Err(r.into());
    }
    Ok((
        DEFAULT_AS_OF.to_string(),
        serde_json::to_value(report).map_err(|e| IngestError::Io(e.to_string()))?,
    ))
}

fn cmd_check_rights(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["rights-ref", "source", "use"], &[])?;
    let rights_ref = f.req("rights-ref")?;
    let source = f.req("source")?;
    let intended = IntendedUse::parse(f.req("use")?)?;
    let registry = RightsRegistry::builtin_m0();
    let rights = registry.get(rights_ref).ok_or_else(|| {
        fwaste_ingest::refusals::IngestRefusal::new(
            fwaste_ingest::refusals::codes::REF_RIGHTS_DENIED,
            format!("unregistered rights_ref {rights_ref:?}"),
        )
        .with_arg("<src>", source)
        .with_arg("<u>", intended.as_str())
    })?;
    let obligations = evaluate_use(rights, source, intended)?;
    Ok((
        DEFAULT_AS_OF.to_string(),
        json!({
            "source": source,
            "rights_ref": rights_ref,
            "use": intended.as_str(),
            "release": rights.release,
            "theme": rights.theme,
            "licence": rights.licence.as_str(),
            "obligations": obligations,
        }),
    ))
}

fn cmd_check_gate_data_03(args: &[String]) -> IngestResult<(String, Value)> {
    let _ = Flags::parse(args, &[], &[])?;
    let mut results = Vec::new();

    // 1. SWIS UTF-16LE no-BOM + shifted header after "ZIP Code"
    let swis_csv = "SWIS Number,Site Name,ZIP Code,County,Remaining Capacity\r\n\
                    33-AA-0001,Badlands Sanitary Landfill,92555,EXTRA_SHIFT,Riverside,14500000\r\n";
    let swis_bytes = encode_utf16le_no_bom(swis_csv);
    let swis_strict_failed = strict_parse_swis(&swis_bytes).is_err();
    let swis_ok = parse_swis_with_dialect(&swis_bytes)?;
    let activity = "ZIP Code.Reporting Agency Legal Name,County,\r\n\
                    \"01234\".\"Example Agency, Inc.\",\"Example\",\r\n";
    let joined = parse_swis_with_dialect(&encode_utf16le_no_bom(activity))?;
    results.push(json!({
        "rule": DialectRuleId::SwisUtf16LeShiftedHeader.as_str(),
        "strict_failed": swis_strict_failed && strict_parse_swis(activity.as_bytes()).is_err(),
        "dialect_passed": swis_ok.header_shift_repaired
            && joined.header_shift_repaired && joined.rows.first().is_some_and(|row|
                row.get("ZIP Code").map(String::as_str) == Some("01234")
                && row.get("Reporting Agency Legal Name").map(String::as_str) == Some("Example Agency, Inc."))
            && swis_ok.rows.first().and_then(|r| r.get("County")).map(String::as_str) == Some("Riverside"),
    }));

    // 2. NPRI cp1252 ("Montréal – Québec")
    let npri_bytes: &[u8] = b"NPRI_ID,City,Notes\n1001,Montr\xE9al,Qu\xE9bec \x96 Active\n";
    let npri_strict_failed = strict_decode_npri_utf8(npri_bytes).is_err();
    let npri_decoded = decode_npri_cp1252(npri_bytes)?;
    results.push(json!({
        "rule": DialectRuleId::NpriCp1252.as_str(),
        "strict_failed": npri_strict_failed,
        "dialect_passed": npri_decoded.contains("Montréal") && npri_decoded.contains("Québec \u{2013} Active"),
    }));

    // 3. BC AMS positive longitude + Excel 1900 serial date (45658 -> 2025-01-01)
    let bc_strict_failed = strict_parse_bc_ams("BC-101", 49.1044, 122.7497, "45658").is_err();
    let bc_ok = parse_bc_ams_with_dialect("BC-101", 49.1044, 122.7497, "45658")?;
    results.push(json!({
        "rule": DialectRuleId::BcAmsPositiveLonAndExcelDate.as_str(),
        "strict_failed": bc_strict_failed,
        "dialect_passed": bc_ok.lon_sign_flipped && bc_ok.date_from_excel_serial && bc_ok.effective_date == "2025-01-01",
    }));

    // 4. GA (90, 0) placeholders + duplicate capacity rows
    let ga_rows = vec![
        GaRawRow {
            permit_id: "044-010D".into(),
            report_year: 2024,
            lat: 90.0,
            lon: 0.0,
            remaining_cy: 5_200_000,
        },
        GaRawRow {
            permit_id: "044-010D".into(),
            report_year: 2024,
            lat: 90.0,
            lon: 0.0,
            remaining_cy: 5_200_000,
        },
    ];
    let ga_strict_failed = strict_parse_ga_rows(&ga_rows).is_err();
    let ga_ok = parse_ga_with_dialect(&ga_rows)?;
    results.push(json!({
        "rule": DialectRuleId::GaPlaceholderCoordsAndDupCapacity.as_str(),
        "strict_failed": ga_strict_failed,
        "dialect_passed": ga_ok.len() == 1 && ga_ok[0].identical_duplicates_collapsed == 1,
    }));

    // 5. TX 2-dp coordinates
    let tx_strict_failed = strict_parse_tx_coord("30.25", "-97.74").is_err();
    let tx_ok = parse_tx_coord_with_dialect("30.25", "-97.74")?;
    results.push(json!({
        "rule": DialectRuleId::TxTwoDpCoordinates.as_str(),
        "strict_failed": tx_strict_failed,
        "dialect_passed": tx_ok.quantized_two_dp && tx_ok.horizontal_uncertainty_m >= 750,
    }));

    // 6. NY mixed CRS (UTM 18N Easting/Northing for NYC area)
    let ny_strict_failed = strict_parse_ny_coord(585_628.0, 4_511_322.0).is_err();
    let ny_ok = parse_ny_coord_with_dialect(585_628.0, 4_511_322.0)?;
    results.push(json!({
        "rule": DialectRuleId::NyMixedCrs.as_str(),
        "strict_failed": ny_strict_failed,
        "dialect_passed": ny_ok.detected_crs == NySourceCrs::Utm18nEpsg26918
            && (ny_ok.lat - 40.7484).abs() < 0.01
            && (ny_ok.lon - (-73.9857)).abs() < 0.01,
    }));

    // 7. Closure years 3660 / 4158 / 4820
    let cy_strict_failed = strict_parse_closure_year("4820").is_err();
    let cy_ok = parse_closure_year_with_dialect("4820")?;
    results.push(json!({
        "rule": DialectRuleId::ClosureYearExtrapolationSentinel.as_str(),
        "strict_failed": cy_strict_failed,
        "dialect_passed": cy_ok == ClosureYear::ExtrapolatedSentinel { raw_year: 4820 },
    }));

    // 8. IN 60,000-row truncation check
    let in_strict_wrong = strict_check_indiana_row_count(60_000) == FetchStatus::Admitted;
    let in_dialect_refused = check_indiana_truncation_with_dialect(60_000)
        .err()
        .and_then(|e| e.refusal().map(|r| r.code_str()))
        .as_deref()
        == Some("FWASTE-REF-256");
    results.push(json!({
        "rule": DialectRuleId::Indiana60kTruncationCheck.as_str(),
        "strict_failed": in_strict_wrong,
        "dialect_passed": in_dialect_refused,
    }));

    // 9. GHGRP duplicate method rows (E609)
    let ghgrp_rows = vec![
        GhgrpWasteMethodRow {
            facility_id: "1001234".into(),
            reporting_year: 2023,
            method: "HH-1".into(),
            waste_disposed_t: 450_000,
        },
        GhgrpWasteMethodRow {
            facility_id: "1001234".into(),
            reporting_year: 2023,
            method: "HH-4".into(),
            waste_disposed_t: 450_000,
        },
    ];
    let naive_sum = strict_naive_ghgrp_sum(&ghgrp_rows);
    let deduped = deduplicate_ghgrp_method_rows_e609(&ghgrp_rows);
    let ghgrp_strict_double_counted = naive_sum.get(&("1001234".into(), 2023)) == Some(&900_000);
    results.push(json!({
        "rule": DialectRuleId::GhgrpDuplicateMethodRowsE609.as_str(),
        "strict_failed": ghgrp_strict_double_counted,
        "dialect_passed": deduped.len() == 1 && deduped[0].waste_disposed_t == 450_000 && deduped[0].duplicate_method_rows.len() == 1,
    }));

    let all_passed = results
        .iter()
        .all(|r| r["strict_failed"] == true && r["dialect_passed"] == true);
    if !all_passed {
        return Err(IngestError::Io(
            "one or more GATE-DATA-03 dialect checks failed".into(),
        ));
    }
    Ok((
        DEFAULT_AS_OF.to_string(),
        json!({
            "gate": "GATE-DATA-03",
            "rule_count": results.len(),
            "all_passed": all_passed,
            "rules": results,
        }),
    ))
}

fn cmd_check_gate_data_04(args: &[String]) -> IngestResult<(String, Value)> {
    let _ = Flags::parse(args, &[], &[])?;
    let fixtures = gate_data_04_fixtures();
    let mut rows = Vec::with_capacity(fixtures.len());
    let mut all_passed = true;
    for fix in &fixtures {
        let verdict = evaluate_sentinel(&fix.spec, &fix.observation);
        let status_ok = verdict.status == fix.expected_status;
        let refusal_ok = verdict.refusal_code.as_deref() == fix.expected_refusal_code;
        if !(status_ok && refusal_ok) {
            all_passed = false;
        }
        rows.push(json!({
            "fixture": fix.name,
            "expected_status": fix.expected_status.as_str(),
            "observed_status": verdict.status.as_str(),
            "expected_refusal": fix.expected_refusal_code,
            "observed_refusal": verdict.refusal_code,
            "should_quarantine": verdict.should_quarantine,
            "passed": status_ok && refusal_ok,
        }));
    }
    if !all_passed {
        return Err(IngestError::Io(
            "one or more GATE-DATA-04 fixtures mismatched".into(),
        ));
    }
    Ok((
        DEFAULT_AS_OF.to_string(),
        json!({
            "gate": "GATE-DATA-04",
            "fixture_count": rows.len(),
            "all_passed": all_passed,
            "fixtures": rows,
        }),
    ))
}

fn cmd_check_circular(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["left", "right"], &[])?;
    let left = parse_prov(f.req("left")?)?;
    let right = parse_prov(f.req("right")?)?;
    check_independent_validation(&left, &right)?;
    Ok((
        DEFAULT_AS_OF.to_string(),
        json!({
            "independent": true,
            "left": left,
            "right": right,
        }),
    ))
}

fn parse_prov(s: &str) -> IngestResult<SubmissionProvenance> {
    let parts: Vec<&str> = s.splitn(3, ':').collect();
    if parts.len() != 3 {
        return Err(IngestError::Usage(format!(
            "expected <source_id>:<reporter_id>:<submission_id>, got {s:?}"
        )));
    }
    Ok(SubmissionProvenance {
        source_id: parts[0].to_string(),
        reporter_id: parts[1].to_string(),
        submission_id: parts[2].to_string(),
    })
}

/// Verify a BD-000 / GATE-DATA-05 capture report lists captured series, unavailable/omitted/withheld series,
/// and alternate sources.
fn cmd_check_capture_report(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["report"], &[])?;
    let report_path = Path::new(f.req("report")?);
    let text = fs::read_to_string(report_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", report_path.display())))?;
    let lower = text.to_ascii_lowercase();
    let has_captured = lower.contains("captured");
    let has_unavailable = lower.contains("unavailable")
        || lower.contains("missing")
        || lower.contains("not captured")
        || lower.contains("withheld");
    let has_alternates = lower.contains("alternate:");
    let family_sections = text.lines().filter(|l| l.starts_with("## ")).count();
    let alternate_entries = lower.matches("alternate:").count();
    if !(has_captured
        && has_unavailable
        && has_alternates
        && family_sections > 0
        && alternate_entries > 0)
    {
        return Err(IngestError::Io(format!(
            "capture report {} is missing required GATE-DATA-05 sections (captured={has_captured}, unavailable_or_not_captured={has_unavailable}, alternates={has_alternates}, family_sections={family_sections}, alternate_entries={alternate_entries})",
            report_path.display()
        )));
    }
    Ok((
        DEFAULT_AS_OF.to_string(),
        json!({
            "report": report_path.display().to_string(),
            "family_sections": family_sections,
            "alternate_entries": alternate_entries,
            "has_captured_series": has_captured,
            "has_unavailable_series": has_unavailable,
            "has_alternate_sources": has_alternates,
            "ok": true,
        }),
    ))
}

// ============================================================================
// WP-05 Twin Compile Subcommands (BD-040, BD-041, BD-042, BD-043, BD-046)
// ============================================================================

fn cmd_twin_crosswalk(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["ghgrp", "lmop", "valid-from", "known-from"], &[])?;
    let ghgrp_path = Path::new(f.req("ghgrp")?);
    let lmop_path = Path::new(f.req("lmop")?);
    let valid_from = Date::parse(f.req("valid-from")?)
        .map_err(|e| IngestError::Usage(format!("invalid --valid-from: {e}")))?;
    let known_from_s = f.req("known-from")?;
    let known_from = TxTime::parse(known_from_s)
        .map_err(|e| IngestError::Usage(format!("invalid --known-from: {e}")))?;

    let g_bytes = fs::read(ghgrp_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", ghgrp_path.display())))?;
    let l_bytes = fs::read(lmop_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", lmop_path.display())))?;
    let ghgrp: Vec<GhgrpFacilityRecord> = serde_json::from_slice(&g_bytes)
        .map_err(|e| IngestError::Usage(format!("invalid --ghgrp JSON: {e}")))?;
    let lmop: Vec<LmopLandfillRecord> = serde_json::from_slice(&l_bytes)
        .map_err(|e| IngestError::Usage(format!("invalid --lmop JSON: {e}")))?;

    let report = crosswalk_lmop_ghgrp(&ghgrp, &lmop, valid_from, known_from)?;
    let val = serde_json::to_value(&report)
        .map_err(|e| IngestError::Io(format!("encode CrosswalkReport: {e}")))?;
    Ok((known_from_s.to_string(), val))
}

fn cmd_twin_owner_resolve(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["raw", "sites-json", "as-of", "known-at"], &[])?;
    if f.opt("raw").is_some() && f.opt("sites-json").is_some() {
        return Err(IngestError::Usage(
            "--raw and --sites-json are mutually exclusive".into(),
        ));
    }
    let table = OwnerAliasTable::standard_north_america()?;
    if let Some(raw) = f.opt("raw") {
        let resolved = table.resolve_alias(raw);
        return Ok((
            DEFAULT_AS_OF.to_string(),
            json!({
                "raw": raw,
                "identified": resolved.is_some(),
                "resolution": resolved,
            }),
        ));
    }
    let sites_path = Path::new(f.req("sites-json")?);
    let as_of_s = f.opt("as-of").unwrap_or(DEFAULT_AS_OF);
    let as_of =
        Date::parse(as_of_s).map_err(|e| IngestError::Usage(format!("invalid --as-of: {e}")))?;
    let known_s = f.opt("known-at").unwrap_or("2026-12-03T00:00:00Z");
    let known_at = TxTime::parse(known_s)
        .map_err(|e| IngestError::Usage(format!("invalid --known-at: {e}")))?;
    let raw_bytes = fs::read(sites_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", sites_path.display())))?;
    let pairs: Vec<(String, String)> = serde_json::from_slice(&raw_bytes)
        .map_err(|e| IngestError::Usage(format!("invalid --sites-json: {e}")))?;
    let borrowed: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let cov = table.evaluate_coverage(&borrowed, as_of, known_at)?;
    let val = serde_json::to_value(&cov)
        .map_err(|e| IngestError::Io(format!("encode OwnerCoverageReport: {e}")))?;
    Ok((as_of_s.to_string(), val))
}

fn cmd_twin_cumulative(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(
        args,
        &[
            "site",
            "hist",
            "annual",
            "closed-before",
            "require-through",
            "rows-sha256",
        ],
        &[],
    )?;
    if f.opt("annual").is_some() && f.opt("closed-before").is_some() {
        return Err(IngestError::Usage(
            "--annual and --closed-before are mutually exclusive".into(),
        ));
    }
    let site_id = f.req("site")?;
    let required = f
        .opt("require-through")
        .map(|value| {
            value.parse::<u16>().map_err(|e| {
                IngestError::Usage(format!("invalid --require-through {value:?}: {e}"))
            })
        })
        .transpose()?;
    let expected = f.opt("rows-sha256");
    if (required.is_some() || expected.is_some()) && f.opt("annual").is_none() {
        return Err(IngestError::Usage(
            "--require-through and --rows-sha256 require --annual".into(),
        ));
    }
    let hist_path = Path::new(f.req("hist")?);
    let hist_bytes = fs::read(hist_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", hist_path.display())))?;
    let hist: Vec<FacilityYearTotal> = serde_json::from_slice(&hist_bytes)
        .map_err(|e| IngestError::Usage(format!("invalid --hist JSON: {e}")))?;

    let annual_rows_owned: Vec<FacilityYearTotal>;
    let annual_input = if let Some(ann_p) = f.opt("annual") {
        let ann_path = Path::new(ann_p);
        let ann_bytes = fs::read(ann_path)
            .map_err(|e| IngestError::Missing(format!("{}: {e}", ann_path.display())))?;
        if let Some(pin) = expected {
            if pin.len() != 64 || !pin.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(IngestError::Usage(
                    "expected 64 hex digits for --rows-sha256".into(),
                ));
            }
            // JSON cannot contain a literal NUL. Hash the same buffers we parse.
            let actual = Sha256::new()
                .chain_update(&hist_bytes)
                .chain_update([0])
                .chain_update(&ann_bytes)
                .finalize();
            if !pin.eq_ignore_ascii_case(&format!("{actual:x}")) {
                return Err(IngestRefusal::new(
                    codes::REF_SEMANTIC_DRIFT,
                    "disposal files differ from the extracted pair. Re-extract both tables and use the new mirror_argv",
                ).with_arg("<src>", "epa.ghgrp_hh_tt").into());
            }
        }
        annual_rows_owned = serde_json::from_slice(&ann_bytes)
            .map_err(|e| IngestError::Usage(format!("invalid --annual JSON: {e}")))?;
        AnnualTableInput::AnnualRows(&annual_rows_owned)
    } else if let Some(closed_s) = f.opt("closed-before") {
        let yr: u16 = closed_s.parse().map_err(|e| {
            IngestError::Usage(format!("invalid --closed-before {closed_s:?}: {e}"))
        })?;
        AnnualTableInput::ClosedBeforeAnnualEra { closure_year: yr }
    } else {
        AnnualTableInput::OmittedHistOnly
    };

    let (compilation, _w_int) = compile_cumulative_disposal(site_id, &hist, annual_input)?;
    if let Some(vintage) = required {
        compilation.coverage.require_through(vintage)?;
    }
    let val = serde_json::to_value(&compilation)
        .map_err(|e| IngestError::Io(format!("encode CumulativeCompilation: {e}")))?;
    Ok((DEFAULT_AS_OF.to_string(), val))
}

fn cmd_twin_parse_tx(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(
        args,
        &[
            "as187",
            "source-snapshot",
            "valid-from",
            "known-from",
            "as-of",
            "max-age-days",
        ],
        &[],
    )?;
    let csv_path = Path::new(f.req("as187")?);
    let snap = f.req("source-snapshot")?;
    let valid_from = Date::parse(f.req("valid-from")?)
        .map_err(|e| IngestError::Usage(format!("invalid --valid-from: {e}")))?;
    let known_from_s = f.req("known-from")?;
    let known_from = TxTime::parse(known_from_s)
        .map_err(|e| IngestError::Usage(format!("invalid --known-from: {e}")))?;

    match (f.opt("as-of"), f.opt("max-age-days")) {
        (Some(as_of_s), Some(max_s)) => {
            let as_of = Date::parse(as_of_s)
                .map_err(|e| IngestError::Usage(format!("invalid --as-of: {e}")))?;
            let max_age: i64 = max_s.parse().map_err(|e| {
                IngestError::Usage(format!("invalid --max-age-days {max_s:?}: {e}"))
            })?;
            check_staleness_clock("tx.tceq_as187", valid_from, as_of, max_age)?;
        }
        (None, None) => {}
        _ => {
            return Err(IngestError::Usage(
                "--as-of and --max-age-days must be passed together".into(),
            ));
        }
    }

    let text = fs::read_to_string(csv_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", csv_path.display())))?;
    let records = parse_tx_as187_csv(&text, snap, valid_from, known_from)?;
    Ok((
        known_from_s.to_string(),
        json!({
            "adapter": "tx.tceq_as187",
            "fiscal_year": records.first().map(|r| r.fiscal_year),
            "row_count": records.len(),
            "without_location": records.iter().filter(|r| r.location.is_none()).count(),
            "records": records,
        }),
    ))
}

fn cmd_twin_parse_ca(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(
        args,
        &[
            "swis",
            "rdrs",
            "source-snapshot",
            "valid-from",
            "known-from",
            "as-of",
            "max-age-days",
        ],
        &[],
    )?;
    let swis_path = Path::new(f.req("swis")?);
    let snap = f.req("source-snapshot")?;
    let valid_from = Date::parse(f.req("valid-from")?)
        .map_err(|e| IngestError::Usage(format!("invalid --valid-from: {e}")))?;
    let known_from_s = f.req("known-from")?;
    let known_from = TxTime::parse(known_from_s)
        .map_err(|e| IngestError::Usage(format!("invalid --known-from: {e}")))?;

    match (f.opt("as-of"), f.opt("max-age-days")) {
        (Some(as_of_s), Some(max_s)) => {
            let as_of = Date::parse(as_of_s)
                .map_err(|e| IngestError::Usage(format!("invalid --as-of: {e}")))?;
            let max_age: i64 = max_s.parse().map_err(|e| {
                IngestError::Usage(format!("invalid --max-age-days {max_s:?}: {e}"))
            })?;
            check_staleness_clock("ca.calrecycle_swis", valid_from, as_of, max_age)?;
        }
        (None, None) => {}
        _ => {
            return Err(IngestError::Usage(
                "--as-of and --max-age-days must be passed together".into(),
            ));
        }
    }

    let swis_bytes = fs::read(swis_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", swis_path.display())))?;
    let swis_records = parse_ca_swis_export(&swis_bytes, snap, valid_from, known_from)?;

    let rdrs_years: Option<BTreeMap<String, CaRdrsYear>> = f
        .opt("rdrs")
        .map(|path| -> IngestResult<_> {
            let export =
                fs::read(path).map_err(|e| IngestError::Missing(format!("{path}: {e}")))?;
            let years = ca_rdrs_years(&parse_ca_rdrs_export(&export, snap, known_from)?)?;
            Ok(years
                .into_iter()
                .map(|((id, year), sums)| (format!("{id}:{year}"), sums))
                .collect())
        })
        .transpose()?;

    Ok((
        known_from_s.to_string(),
        json!({
            "adapter": "ca.calrecycle_swis_rdrs",
            "swis_count": swis_records.len(),
            "with_capacity": swis_records.iter().filter(|r| r.remaining_capacity_cy.is_some()).count(),
            "swis_records": swis_records,
            "rdrs_years": rdrs_years,
        }),
    ))
}

fn cmd_twin_tasks(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["queue", "market"], &[])?;
    let queue_path = Path::new(f.req("queue")?);
    let raw = fs::read(queue_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", queue_path.display())))?;
    let items: Vec<WorkQueueItem> = serde_json::from_slice(&raw)
        .map_err(|e| IngestError::Usage(format!("invalid --queue JSON: {e}")))?;
    let ranked = rank_work_queue(&items)?;
    let filtered = match f.opt("market") {
        Some(m) => filter_queue_by_market(&ranked, m),
        None => ranked,
    };
    Ok((
        DEFAULT_AS_OF.to_string(),
        json!({
            "task_count": filtered.len(),
            "tasks": filtered,
        }),
    ))
}

fn cmd_twin_parse_holdout(cmd: &str, verb: &str, args: &[String]) -> (ExitCode, Envelope) {
    let f = match Flags::parse(
        args,
        &[
            "mi-egle",
            "mi-table",
            "nc-deq",
            "source-snapshot",
            "valid-from",
            "known-from",
            "as-of",
            "max-age-days",
            "fiscal-year",
            "rows-sha256",
        ],
        &[],
    ) {
        Ok(parsed) => parsed,
        Err(e) => return err_envelope(verb, DEFAULT_AS_OF, e),
    };
    // Bind refusals to the same clock as successes. Never use an invalid
    // or ambiguous command-line timestamp as an envelope field.
    let instant = f.req("known-from").and_then(|raw| {
        TxTime::parse(raw)
            .map(|time| (raw, time))
            .map_err(|e| IngestError::Usage(format!("invalid --known-from: {e}")))
    });
    let (raw, known_from) = match instant {
        Ok(pair) => pair,
        Err(e) => return err_envelope(verb, DEFAULT_AS_OF, e),
    };
    match holdout_report(cmd, &f, raw, known_from) {
        Ok(report) => ok_envelope(verb, raw, report),
        Err(e) => err_envelope(verb, raw, e),
    }
}

fn holdout_report(
    cmd: &str,
    f: &Flags,
    known_from_s: &str,
    known_from: TxTime,
) -> IngestResult<Value> {
    let (source, file) = match (cmd, f.opt("mi-egle"), f.opt("mi-table"), f.opt("nc-deq")) {
        ("twin-parse-mi", Some(file), None, None) => ("mi.egle_solid_waste", file),
        ("twin-parse-mi", None, Some(file), None) => ("mi.rswl", file),
        ("twin-parse-nc", None, None, Some(file)) => ("nc.deq_solid_waste", file),
        _ => return Err(IngestError::Usage(
            "use exactly one of --mi-egle or --mi-table with twin-parse-mi, or --nc-deq with twin-parse-nc".into())),
    };
    let expected = f.opt("rows-sha256");
    let table_year = if source == "mi.rswl" {
        let year = f.req("fiscal-year")?;
        if year.len() != 4 || year.starts_with('0') || !year.bytes().all(|c| c.is_ascii_digit()) {
            return Err(IngestError::Usage(
                "expected --fiscal-year YYYY for the capacity table".into(),
            ));
        }
        if expected
            .is_some_and(|pin| pin.len() != 64 || !pin.bytes().all(|c| c.is_ascii_hexdigit()))
        {
            return Err(IngestError::Usage(
                "expected 64 hex digits for --rows-sha256".into(),
            ));
        }
        Some(
            year.parse::<u16>()
                .map_err(|e| IngestError::Usage(e.to_string()))?,
        )
    } else {
        if f.opt("fiscal-year").is_some() || expected.is_some() {
            return Err(IngestError::Usage(
                "--fiscal-year and --rows-sha256 require --mi-table".into(),
            ));
        }
        None
    };
    let snap = f.req("source-snapshot")?;
    if snap.trim().is_empty() {
        return Err(IngestError::Usage(
            "supply a nonempty --source-snapshot".into(),
        ));
    }
    let valid_from = Date::parse(f.req("valid-from")?)
        .map_err(|e| IngestError::Usage(format!("invalid --valid-from: {e}")))?;
    let (as_of, max_age) = match (f.opt("as-of"), f.opt("max-age-days")) {
        (Some(as_of_s), Some(max_s)) => (
            Date::parse(as_of_s)
                .map_err(|e| IngestError::Usage(format!("invalid --as-of: {e}")))?,
            max_s.parse::<i64>().map_err(|e| {
                IngestError::Usage(format!("invalid --max-age-days {max_s:?}: {e}"))
            })?,
        ),
        (None, None) => (valid_from, 365),
        _ => {
            return Err(IngestError::Usage(
                "--as-of and --max-age-days must be passed together".into(),
            ));
        }
    };
    // In the state survey commands valid_from is the release date, not
    // the end of the measured fiscal year. A later observation may look
    // back at an older reporting period. It cannot predate publication.
    if snap == "mi.rswl:FY2025:table4"
        && (table_year != Some(2025) || valid_from.to_string() != "2026-03-11")
    {
        return Err(IngestRefusal::new(
            codes::REF_SEMANTIC_DRIFT,
            "Michigan FY2025 Table 4 requires its original fiscal year and release date",
        )
        .with_arg("<src>", source)
        .into());
    }
    if known_from.unix_seconds().div_euclid(86_400) < valid_from.days_since_epoch() {
        return Err(IngestRefusal::new(
            codes::REF_BACKDATED_KNOWLEDGE,
            format!("{source} cannot be known before its {valid_from} release"),
        )
        .into());
    }
    if valid_from > as_of {
        return Err(IngestRefusal::new(
            codes::REF_NO_SNAPSHOT,
            format!("{source} has no release valid at {as_of}"),
        )
        .with_arg("<src>", source)
        .into());
    }
    check_staleness_clock(source, valid_from, as_of, max_age)?;
    let text = fs::read_to_string(file).map_err(|e| {
        let (code, reason) = if e.kind() == std::io::ErrorKind::InvalidData {
            (codes::REF_QUARANTINED, "expected a UTF-8 state release")
        } else {
            (
                codes::REF_NO_SNAPSHOT,
                "cannot read the selected state release",
            )
        };
        IngestRefusal::new(code, reason).with_arg("<src>", source)
    })?;
    let report = if let Some(year) = table_year {
        let table = parse_mi_capacity_table(&text)?;
        if expected.is_some_and(|pin| !pin.eq_ignore_ascii_case(&table.rows_sha256)) {
            return Err(IngestRefusal::new(
                codes::REF_SEMANTIC_DRIFT,
                "Michigan Table 4 differs from the reviewed facility rows",
            )
            .with_arg("<src>", source)
            .into());
        }
        json!({
            "adapter":source,"source_snapshot":snap,"valid_from":valid_from,
            "as_of_valid":as_of,"as_known_at":known_from_s,"fiscal_year":year,
            "table":table,"pin_checked":expected.is_some(),
            "capacity_disclosure_claim":false,"holdout_provenance_verified":false,
        })
    } else if source == "nc.deq_solid_waste" {
        let records = parse_nc_deq_csv(&text, snap, valid_from, known_from)?;
        let summary = reproduce_nc_capacity_table(&records, as_of, known_from, max_age)?;
        json!({"adapter":source,"summary":summary,"records":records,
            "posted_fees_are_paid_prices":false,"capacity_disclosure_claim":false})
    } else {
        let records = parse_mi_egle_with_dialect(&text, snap, valid_from, known_from)?;
        let summary = reproduce_mi_capacity_table(&records, as_of, known_from, max_age)?;
        json!({"adapter":source,"summary":summary,"records":records})
    };
    Ok(report)
}

fn cmd_twin_forecast_tape(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(
        args,
        &[
            "ledger",
            "tape-id",
            "candidates",
            "first-release",
            "registered-at",
            "anchor-scheme",
            "anchor-ref",
            "anchor-at",
            "top-n",
        ],
        &[],
    )?;
    let ledger_dir = Path::new(f.req("ledger")?);
    let tape_id = f.req("tape-id")?;
    let cand_path = Path::new(f.req("candidates")?);
    let first_release = Date::parse(f.req("first-release")?)
        .map_err(|e| IngestError::Usage(format!("invalid --first-release: {e}")))?;
    let reg_s = f.req("registered-at")?;
    let registered_at = TxTime::parse(reg_s)
        .map_err(|e| IngestError::Usage(format!("invalid --registered-at: {e}")))?;
    let anchor_scheme = f.req("anchor-scheme")?.to_string();
    let anchor_ref = f.req("anchor-ref")?.to_string();
    let anchor_at: i64 = f
        .req("anchor-at")?
        .parse()
        .map_err(|e| IngestError::Usage(format!("invalid --anchor-at: {e}")))?;
    let top_n: usize = match f.opt("top-n") {
        Some(n) => n
            .parse()
            .map_err(|e| IngestError::Usage(format!("invalid --top-n {n:?}: {e}")))?,
        None => fwaste_ingest::compile::forecast_tape::GATE_TWIN_03_TOP_N,
    };

    let raw = fs::read(cand_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", cand_path.display())))?;
    let candidates: Vec<ForecastTapeCandidate> = serde_json::from_slice(&raw)
        .map_err(|e| IngestError::Usage(format!("invalid --candidates JSON: {e}")))?;
    let (mut writer, _) =
        fwaste_ledger::journal::Writer::open(ledger_dir, "fwaste-mirror-tape", registered_at, 3600)
            .map_err(IngestError::from_ledger)?;
    let anchor = fwaste_ledger::forecast_registry::AnchorRef {
        scheme: anchor_scheme,
        reference: anchor_ref,
        at: anchor_at,
    };
    let manifest = register_forecast_tape_n(
        &mut writer,
        tape_id,
        &candidates,
        top_n,
        first_release,
        registered_at,
        anchor,
    )?;
    verify_forecast_tape_offline(ledger_dir, &manifest, top_n)?;
    let val = serde_json::to_value(&manifest)
        .map_err(|e| IngestError::Io(format!("encode ForecastTapeManifest: {e}")))?;
    Ok((reg_s.to_string(), val))
}

fn cmd_twin_f3_eval(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["markets"], &["compare-pairs", "compare-policies"])?;
    if f.has("compare-policies") && f.has("compare-pairs") {
        return Err(IngestError::Usage(
            "--compare-policies already includes the draw comparison. Select one mode.".into(),
        ));
    }
    let markets_path = Path::new(f.req("markets")?);
    let raw = fs::read(markets_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", markets_path.display())))?;
    let markets: Vec<F3Market> = serde_json::from_slice(&raw)
        .map_err(|e| IngestError::Usage(format!("invalid --markets JSON: {e}")))?;
    if f.has("compare-policies") {
        let replay = replay_f3_policies(&markets)?;
        return Ok((
            DEFAULT_AS_OF.to_string(),
            json!({"diagnostic_only":true,"publication_authorized":false,
                "markets_sha256":format!("sha256:{:x}",Sha256::digest(&raw)), "comparison":replay}),
        ));
    }
    let policy = KillTriggerPolicy::AnyGateFailureTriggersKill;
    if f.has("compare-pairs") {
        let (report, draws) = replay_f3_pairs(&markets, policy)?;
        return Ok((
            DEFAULT_AS_OF.to_string(),
            json!({"diagnostic_only": true, "draws": draws, "report": report}),
        ));
    }
    let report = evaluate_f3_gate_twin_01(&markets, policy)?;
    let val = serde_json::to_value(&report)
        .map_err(|e| IngestError::Io(format!("encode F3EvaluationReport: {e}")))?;
    Ok((DEFAULT_AS_OF.to_string(), val))
}

fn cmd_twin_identity_relations(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(
        args,
        &["scenario", "as-of"],
        &["check-unit-pool", "check-parcel-union"],
    )?;
    let mut scenario = match f.opt("scenario") {
        Some(path_s) => {
            let p = Path::new(path_s);
            let raw =
                fs::read(p).map_err(|e| IngestError::Missing(format!("{}: {e}", p.display())))?;
            parse_identity_scenario_json(&raw)?
        }
        None => canonical_gate_twin_09_m1_scenario()?,
    };
    if let Some(as_of_s) = f.opt("as-of") {
        scenario.as_of = Date::parse(as_of_s)
            .map_err(|e| IngestError::Usage(format!("invalid --as-of: {e}")))?;
    }
    if f.has("check-unit-pool") {
        authorize_unit_mass_pooling(
            &scenario.multi_unit_site_crosswalk,
            scenario.as_of,
            scenario.source_freshness.as_ref(),
        )?;
    }
    if f.has("check-parcel-union") {
        forbid_geometry_union(&scenario.parcel_site, &scenario.parcel_candidate_edge.id)?;
    }
    let report = evaluate_gate_twin_09_m1(&scenario)?;
    let val = serde_json::to_value(&report)
        .map_err(|e| IngestError::Io(format!("encode GateTwin09M1Report: {e}")))?;
    Ok((scenario.as_of.to_string(), val))
}

fn cmd_field_ingest_drop(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(
        args,
        &[
            "grant",
            "drop-id",
            "kind",
            "file",
            "received",
            "schema-map",
            "read-target",
        ],
        &["schema-invalid", "admit"],
    )?;
    let grant_path = Path::new(f.req("grant")?);
    let grant_bytes = fs::read(grant_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", grant_path.display())))?;
    let grant = parse_connector_grant_json(&grant_bytes)?;
    let drop_id = f.req("drop-id")?;
    let kind = ExportKind::parse(f.req("kind")?)?;
    let file_path = Path::new(f.req("file")?);
    let raw_bytes = fs::read(file_path)
        .map_err(|e| IngestError::Missing(format!("{}: {e}", file_path.display())))?;
    let received_s = f.req("received")?;
    let received = TxTime::parse(received_s)
        .map_err(|e| IngestError::Usage(format!("invalid --received: {e}")))?;

    let mut drop = ingest_file_drop(&grant, drop_id, kind, &raw_bytes, received)?;
    if let Some(schema_map_ref) = f.opt("schema-map") {
        drop = map_drop_schema(
            &drop,
            schema_map_ref,
            !f.has("schema-invalid"),
            "schema drift detected on incoming export drop",
        )?;
    }
    if f.has("admit") {
        drop = admit_drop_to_compartment(&grant, &drop)?;
    }

    let mut compartment_read_ok: Option<bool> = None;
    if let Some(target_s) = f.opt("read-target") {
        let mut comp = TenantCompartment::new(&grant.tenant_id)?;
        comp.insert_admitted(drop.clone())?;
        let target = if target_s == "same" {
            CompartmentReadTarget::SameTenantShadow {
                tenant_id: grant.tenant_id.clone(),
            }
        } else if target_s == "public_twin" {
            CompartmentReadTarget::PublicTwin
        } else if let Some(other) = target_s.strip_prefix("other:") {
            CompartmentReadTarget::OtherTenant {
                tenant_id: other.to_string(),
            }
        } else {
            return Err(IngestError::Usage(format!(
                "invalid --read-target {target_s:?}; expected same, public_twin, or other:<tenant>"
            )));
        };
        let _ = comp.read_drop(&target, &drop.drop_id)?;
        compartment_read_ok = Some(true);
    }

    Ok((
        received_s.to_string(),
        json!({
            "drop": drop,
            "compartment_read_ok": compartment_read_ok,
        }),
    ))
}

fn cmd_field_lint_readonly(args: &[String]) -> IngestResult<(String, Value)> {
    let f = Flags::parse(args, &["src-dir"], &[])?;
    let src_dir = Path::new(f.req("src-dir")?);
    let report = enforce_field_read_only_lint(src_dir)?;
    let val = serde_json::to_value(&report)
        .map_err(|e| IngestError::Io(format!("encode ReadOnlyLintReport: {e}")))?;
    Ok((DEFAULT_AS_OF.to_string(), val))
}

fn cmd_field_join_report(verb: &str, args: &[String]) -> (ExitCode, Envelope) {
    let f = match Flags::parse(
        args,
        &[
            "sample",
            "checkpoint-date",
            "m1-deadline",
            "point-mass-account",
            "claim-kind",
            "design-kind",
        ],
        &["no-sample-m1"],
    ) {
        Ok(flags) => flags,
        Err(err) => return err_envelope(verb, DEFAULT_AS_OF, err),
    };
    let checkpoint_s = f.opt("checkpoint-date").unwrap_or("2027-04-11");
    let checkpoint_date = match Date::parse(checkpoint_s) {
        Ok(date) => date,
        Err(err) => return usage_envelope(verb, &format!("invalid --checkpoint-date: {err}")),
    };
    // Refusals and successes must describe the same checkpoint.
    match field_join_report(&f, checkpoint_date) {
        Ok(value) => ok_envelope(verb, checkpoint_s, value),
        Err(err) => err_envelope(verb, checkpoint_s, err),
    }
}

fn field_join_report(f: &Flags, checkpoint_date: Date) -> IngestResult<Value> {
    use std::io::Read as _;
    let deadline_s = f.opt("m1-deadline").unwrap_or(M1_DEADLINE);
    let m1_deadline = Date::parse(deadline_s)
        .map_err(|e| IngestError::Usage(format!("invalid --m1-deadline: {e}")))?;

    if f.has("no-sample-m1")
        && (f.opt("claim-kind").is_some() || f.opt("point-mass-account").is_some())
        || f.opt("design-kind").is_some() && f.opt("claim-kind").is_none()
    {
        return Err(IngestError::Usage(
            "account and claim checks require a sample, and a design requires a claim".into(),
        ));
    }
    let sample = match (f.opt("sample"), f.has("no-sample-m1")) {
        (Some(path_s), false) => {
            let p = Path::new(path_s);
            let mut raw = Vec::new();
            fs::File::open(p)
                .and_then(|file| {
                    file.take(MAX_SAMPLE_JSON_BYTES as u64 + 1)
                        .read_to_end(&mut raw)
                })
                .map_err(|_| IngestError::Missing("cannot read field sample".into()))?;
            Some(parse_consented_sample_json(&raw)?)
        }
        (None, true) => None,
        (Some(_), true) => {
            return Err(IngestError::Usage(
                "pass either --sample <path> or --no-sample-m1, not both".into(),
            ));
        }
        (None, false) => {
            return Err(IngestError::Usage(
                "missing --sample <path> (or pass --no-sample-m1 to evaluate the no-sample case)"
                    .into(),
            ));
        }
    };

    let outcome = evaluate_gate_field_02_m1(sample.as_ref(), checkpoint_date, m1_deadline)?;

    let mut point_mass_result: Option<String> = None;
    let mut shadow_claim_summary: Option<Value> = None;
    if let GateField02Outcome::ContractEstablished {
        ref join_report,
        ref data_contract,
    } = outcome
    {
        if let Some(acct) = f.opt("point-mass-account") {
            let exact = request_per_account_point_mass(join_report, acct)?;
            point_mass_result = Some(exact.to_string());
        }
        if let Some(claim_s) = f.opt("claim-kind") {
            let claim = match claim_s {
                "contrast_only" => ShadowClaimKind::ContrastOnly,
                "causal_lift" => ShadowClaimKind::CausalLift,
                other => {
                    return Err(IngestError::Usage(format!(
                        "invalid --claim-kind {other:?}; expected contrast_only or causal_lift"
                    )));
                }
            };
            let design = match f.opt("design-kind").unwrap_or("none") {
                // A name supplies neither a preregistration nor an exposure graph.
                // Only the library boundary accepts an actual registered design.
                "none" | "cluster" => None,
                "contrast_only" => Some(ShadowStudyDesign::ContrastOnly {
                    design_id: "design:cli-contrast".into(),
                }),
                other => {
                    return Err(IngestError::Usage(format!(
                        "invalid --design-kind {other:?}; expected none, contrast_only, or cluster"
                    )));
                }
            };
            let summary = evaluate_shadow_leakage_claim(data_contract, design.as_ref(), claim)?;
            shadow_claim_summary = Some(
                serde_json::to_value(&summary)
                    .map_err(|e| IngestError::Io(format!("encode ShadowContrastSummary: {e}")))?,
            );
        }
    }

    let mut val = serde_json::to_value(&outcome)
        .map_err(|e| IngestError::Io(format!("encode GateField02Outcome: {e}")))?;
    if let Some(obj) = val.as_object_mut() {
        // The evaluator accepts scenario dates and has no authority to sign a checkpoint.
        obj.insert("checkpoint_recorded".into(), json!(false));
        obj.insert("owner_consent_verified".into(), json!(false));
        if let Some(pm) = point_mass_result {
            obj.insert("point_mass_tons".into(), json!(pm));
        }
        if let Some(sc) = shadow_claim_summary {
            obj.insert("shadow_claim".into(), sc);
        }
    }
    Ok(val)
}

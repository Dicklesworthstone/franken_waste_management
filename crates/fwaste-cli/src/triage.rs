//! `fwaste` (bare triage) and `fwaste doctor` (BD-031; plan §44.3 ADR-SURF-03, §44.5, GATE-SURF-01).
//!
//! - Bare `fwaste` (`triage`): fast (<= 1 s on the M0 fixture), deterministic, read-only operational triage
//!   printing world, mandate, season, holds/open obligations due, forecasts awaiting resolution (bitemporally
//!   cut at `--as-of` when `FWASTE_TRIAGE_LEDGER` names a ledger; `INV-P13`), quarantined policies, and the
//!   three highest-value `next_actions` ranked by `ProcurementPriority` (explicitly labelled as a heuristic per
//!   `ADR-DECIDE-07` until M1 net-EVSI models arrive).
//! - `fwaste doctor`: verifies the install and verb/authz registry parity (100% of registered verbs classified),
//!   W0 `wastedb` pins (double-build parity, inseparable binding digest recomputation, 40% sidecar cap),
//!   mirror freshness state, offline sealer availability, and `fwaste-runtime` `LabRuntime` obligation-leak
//!   detection. Exits `0` when every required diagnostic passes, or `8` (`VerificationFailure`) when any check
//!   fails, propagating any underlying typed refusal unchanged.

use crate::forecast;
use crate::gate_cmd;
use crate::grammar::{self, Globals};
use crate::run::BUILT;
use crate::verbs::{MILESTONE, VERBS};
use crate::wastedb_cmd;
use fwaste_core::authz::{Mandate, classify_verb};
use fwaste_core::registry::REFUSALS;
use fwaste_core::time::TxTime;
use fwaste_core::wastedb::MAX_W0_SIDECAR_SHARE_BPS;
use fwaste_ledger::LedgerError;
use fwaste_ledger::forecast_registry::{Outcome, Purpose, known_at};
use fwaste_runtime::lab::{check_lab_detects_planted_obligation_leak, run_lab_protocol};
use fwaste_wire::envelope::{Determinism, Envelope, ExitCode, FmtEnv1, NextAction, World};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn base_envelope(
    verb: &str,
    world: World,
    as_of: &str,
    exit: ExitCode,
    result: Option<Value>,
) -> Envelope {
    Envelope {
        fmt: FmtEnv1,
        ok: exit == ExitCode::Ok,
        exit,
        verb: verb.to_string(),
        world,
        mandate: None,
        principal: None,
        plan_digest: None,
        as_of: as_of.to_string(),
        determinism: Determinism::Bitwise,
        result,
        refusals: Vec::new(),
        next_actions: Vec::new(),
        receipts: Vec::new(),
        no_claim: NoClaimFlags::NONE,
    }
}

fn valid_http_url(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    if rest.is_empty() || rest.chars().any(char::is_whitespace) {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return false;
    }
    // Support optional IPv6 bracketed host ([::1]:8080) or host[:port].
    if let Some(after_open) = authority.strip_prefix('[') {
        let Some((host, tail)) = after_open.split_once(']') else {
            return false;
        };
        if host.is_empty() {
            return false;
        }
        return match tail {
            "" => true,
            t => t
                .strip_prefix(':')
                .is_some_and(|p| !p.is_empty() && p.parse::<u16>().is_ok()),
        };
    }
    match authority.rsplit_once(':') {
        Some((host, port)) => !host.is_empty() && !port.is_empty() && port.parse::<u16>().is_ok(),
        None => true,
    }
}

fn find_workspace_path(rel: &str) -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    for dir in cwd.ancestors() {
        let candidate = dir.join(rel);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

/// Bare `fwaste` (`triage`, ADR-SURF-03).
pub fn triage(world: World, mandate: Option<&Mandate>, globals: &Globals, as_of: &str) -> Envelope {
    let season = std::env::var("FWASTE_SEASON")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "M0-bootstrap".to_string());

    // 1. Optional ledger inspection (`FWASTE_TRIAGE_LEDGER`), cut bitemporally at `--as-of` (INV-P13).
    let ledger_env = std::env::var("FWASTE_TRIAGE_LEDGER")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let mut forecasts_awaiting: Vec<Value> = Vec::new();
    let mut ledger_summary = json!({
        "configured": false,
        "forecasts_total": 0,
        "forecasts_awaiting_resolution": 0,
    });
    if let Some(ref ledger_str) = ledger_env {
        let cut = match &globals.as_of {
            Some(ts) => match TxTime::parse(ts) {
                Ok(t) => t,
                Err(error) => {
                    return crate::run::usage("triage", as_of, error.to_string(), Vec::new());
                }
            },
            None => forecast::HEAD,
        };
        match known_at(Path::new(ledger_str), cut) {
            Ok(views) => {
                for v in &views {
                    if v.record.purpose == Purpose::Prospective {
                        let target = v.record.target_vintage.declared();
                        let mut matches =
                            v.resolutions.iter().filter(|r| r.record.vintage == target);
                        let reason = match (matches.next(), matches.next()) {
                            (None, _) if v.resolutions.is_empty() => "no_resolution",
                            (None, _) => "other_vintage_only",
                            (Some(_), Some(_)) => "ambiguous_resolutions",
                            (Some(r), None)
                                if matches!(r.record.outcome, Outcome::Unresolved { .. }) =>
                            {
                                "unresolved"
                            }
                            (Some(_), None) => continue,
                        };
                        forecasts_awaiting.push(json!({
                            "forecast": v.forecast.to_string(),
                            "target_vintage": target,
                            "reason": reason,
                            "world": v.world,
                            "estimand": v.record.estimand,
                            "subject": v.record.subject,
                            "model": v.record.model,
                            "horizon_start": v.record.horizon_start.to_string(),
                            "horizon_end": v.record.horizon_end.to_string(),
                            "publication_by": v.record.publication_by.to_string(),
                        }));
                    }
                }
                ledger_summary = json!({
                    "configured": true,
                    "path": ledger_str,
                    "as_of_cut": globals.as_of.as_deref().unwrap_or("head"),
                    "forecasts_total": views.len(),
                    "forecasts_awaiting_resolution": forecasts_awaiting.len(),
                });
            }
            Err(LedgerError::Refused(r)) => {
                // Propagate typed ledger refusal unchanged (never swallowed or rewritten).
                return r.envelope("triage", as_of);
            }
            Err(other) => {
                let mut env = base_envelope("triage", world, as_of, ExitCode::MissingInput, None);
                env.next_actions.push(NextAction::human(&format!(
                    "FWASTE_TRIAGE_LEDGER {ledger_str:?} could not be read ({other}); point it at a valid ledger directory"
                )));
                return env;
            }
        }
    }

    // 2. Fast W0 `wastedb` health check (compiled once, ~2-5 ms).
    let explicit_wastedb = std::env::var_os("FWASTE_WASTEDB_ROOT").is_some_and(|v| !v.is_empty());
    let (packs_path, sidecar_path) = wastedb_cmd::wastedb_paths();
    let mut holds: Vec<Value> = Vec::new();
    let wastedb_status = if !explicit_wastedb && (!packs_path.is_dir() || !sidecar_path.is_file()) {
        json!({
            "status": "unavailable_outside_workspace",
            "note": "set FWASTE_WASTEDB_ROOT or run from a FrankenWaste checkout to verify W0 packs",
        })
    } else {
        match wastedb_cmd::load_bundle() {
            Ok(bundle) => {
                let within_cap = bundle.sidecar_share_bps <= MAX_W0_SIDECAR_SHARE_BPS;
                if !within_cap {
                    holds.push(json!({
                        "kind": "wastedb_sidecar_cap",
                        "code": "FWASTE-REF-513",
                        "detail": format!(
                            "sidecar share {} bps exceeds W0 cap {} bps",
                            bundle.sidecar_share_bps, MAX_W0_SIDECAR_SHARE_BPS
                        ),
                    }));
                }
                json!({
                    "status": if within_cap { "ok" } else { "hold" },
                    "bundle_digest": bundle.bundle_digest,
                    "total_claims": bundle.total_claims,
                    "sidecar_share_bps": bundle.sidecar_share_bps,
                    "max_w0_sidecar_share_bps": MAX_W0_SIDECAR_SHARE_BPS,
                    "within_sidecar_cap": within_cap,
                })
            }
            Err(refusal) => {
                if explicit_wastedb {
                    // Explicit broken fixture -> propagate typed refusal unchanged.
                    return refusal.envelope("triage", as_of);
                }
                let code_str = format!("FWASTE-REF-{:03}", refusal.code);
                holds.push(json!({
                    "kind": "wastedb_error",
                    "code": code_str,
                    "detail": refusal.cause,
                }));
                json!({
                    "status": "error",
                    "refusal_code": code_str,
                    "cause": refusal.cause,
                })
            }
        }
    };

    // 3. Quarantined policies (any quarantined attached mandate already refused via FWASTE-REF-306 in run.rs).
    let quarantined_policies: Vec<Value> = Vec::new();

    // 4. Three highest-value next_actions ranked by ProcurementPriority (heuristic; ADR-DECIDE-07).
    //    Active integrity holds always take Rank 1; unresolved forecasts take the next highest rank (preserving
    //    `--as-known-at` when `--as-of` was requested, INV-P13); remaining slots fill with distinct runnable checks.
    let forecast_action = |why: &str| -> Option<NextAction> {
        let ledger_str = ledger_env.as_deref()?;
        let mut action = crate::run::show_action(globals, ledger_str, globals.as_of.as_deref());
        action.why = why.to_owned();
        Some(action)
    };
    let mut actions: Vec<(u8, NextAction, &'static str)> = Vec::with_capacity(3);
    let mut push_unique = |act: NextAction, rationale: &'static str| {
        if actions.len() < 3
            && !actions
                .iter()
                .any(|(_, existing, _)| existing.argv == act.argv)
        {
            let rank = (actions.len() + 1) as u8;
            actions.push((rank, act, rationale));
        }
    };

    if !holds.is_empty() {
        push_unique(
            NextAction::cmd(
                &["fwaste", "wastedb", "bundle", "check"],
                "ProcurementPriority #1 (heuristic): diagnose active WasteMaterialBundle hold",
            ),
            "active_hold",
        );
    }
    if !forecasts_awaiting.is_empty()
        && let Some(act) = forecast_action(
            "ProcurementPriority (heuristic): inspect unresolved prospective forecasts awaiting resolution",
        )
    {
        push_unique(act, "unresolved_prospective_forecasts");
    }
    push_unique(
        NextAction::cmd(
            &["fwaste", "doctor"],
            "ProcurementPriority (heuristic): verify install, pins, wastedb parity, and runtime obligations",
        ),
        "baseline_health_check",
    );
    push_unique(
        NextAction::cmd(
            &["fwaste", "wastedb", "bundle", "check"],
            "ProcurementPriority (heuristic): verify inseparable W0 WasteMaterialBundle binding and 40% sidecar cap",
        ),
        "material_bundle_integrity",
    );
    push_unique(
        NextAction::cmd(
            &["fwaste", "robot-docs", "tour"],
            "ProcurementPriority (heuristic): self-guided orientation to worlds, units, refusals, and schemas",
        ),
        "surface_orientation",
    );

    let ranked_next_actions: Vec<Value> = actions
        .iter()
        .map(|(rank, act, rationale)| {
            json!({
                "rank": rank,
                "heuristic": "ProcurementPriority",
                "rationale": rationale,
                "argv": act.argv,
                "why": act.why,
            })
        })
        .collect();

    let limit = grammar::milestone_rank(MILESTONE).unwrap_or(0);
    let m0_registered = VERBS
        .iter()
        .filter(|v| grammar::milestone_rank(v.milestone).is_some_and(|r| r <= limit))
        .count();

    let mandate_view = mandate.map(|m| {
        json!({
            "id": m.id,
            "desk": m.desk,
            "policy_id": m.policy_id,
            "expires_at_secs": m.expires_at_secs,
        })
    });

    let result = json!({
        "kind": "report",
        "world": world,
        "mandate": mandate_view,
        "season": season,
        "build_milestone": MILESTONE,
        "holds": holds,
        "open_obligations_due": [],
        "forecasts_awaiting_resolution": forecasts_awaiting,
        "quarantined_policies": quarantined_policies,
        "ledger": ledger_summary,
        "wastedb": wastedb_status,
        "surface": {
            "verbs_registered_at_milestone": m0_registered,
            "verbs_built": BUILT.len(),
            "refusals_registered": REFUSALS.len(),
        },
        "ranking_method": "ProcurementPriority (heuristic; ADR-DECIDE-07; net EVSI activates with M1 twin VoI models)",
        "ranked_next_actions": ranked_next_actions,
    });

    let mut env = base_envelope("triage", world, as_of, ExitCode::Ok, Some(result));
    env.next_actions = actions.into_iter().map(|(_, a, _)| a).collect();
    env
}

/// `fwaste doctor` (ADR-SURF-03): checks the install, pins, mirror freshness, sealer reachability, and runtime
/// obligation health.
pub fn doctor(world: World, as_of: &str) -> Envelope {
    let mut all_ok = true;
    let mut refusals = Vec::new();
    let mut recovery_actions: Vec<NextAction> = Vec::new();

    // 1. Install & surface parity: every registered verb must be classified by authz (default + --commit),
    //    and every verb in BUILT must exist in VERBS at or before MILESTONE.
    let mut unclassified_verbs: Vec<&str> = Vec::new();
    for v in VERBS {
        if classify_verb(v.id, false).is_none() || classify_verb(v.id, true).is_none() {
            unclassified_verbs.push(v.id);
        }
    }
    let limit = grammar::milestone_rank(MILESTONE).unwrap_or(0);
    let mut invalid_built: Vec<&str> = Vec::new();
    for &id in &BUILT {
        match grammar::by_id(id) {
            Some(v) if grammar::milestone_rank(v.milestone).is_some_and(|r| r <= limit) => {}
            _ => invalid_built.push(id),
        }
    }
    let install_ok =
        unclassified_verbs.is_empty() && invalid_built.is_empty() && !REFUSALS.is_empty();
    if !install_ok {
        all_ok = false;
    }
    let (bootstrap_dir_found, bootstrap_bundles) = gate_cmd::scan_bootstrap_bundles();
    let install_check = json!({
        "ok": install_ok,
        "build_milestone": MILESTONE,
        "verbs_registered_total": VERBS.len(),
        "verbs_built": BUILT.len(),
        "refusals_registered": REFUSALS.len(),
        "unclassified_verbs": unclassified_verbs,
        "invalid_built_verbs": invalid_built,
        "bootstrap_evidence_dir_found": bootstrap_dir_found,
        "bootstrap_bundles": bootstrap_bundles,
    });

    // 2. Pins & W0 `wastedb` integrity (double-build parity, digest recomputation, 40% sidecar cap).
    let pins_check = match wastedb_cmd::bundle_check() {
        Ok(report) => json!({
            "ok": true,
            "wastedb": report,
        }),
        Err(refusal) => {
            all_ok = false;
            let code = format!("FWASTE-REF-{:03}", refusal.code);
            let cause = refusal.cause.clone();
            let ref_env = refusal.envelope("doctor", as_of);
            refusals.extend(ref_env.refusals);
            recovery_actions.push(NextAction::cmd(
                &["fwaste", "wastedb", "bundle", "check"],
                "inspect the failing WasteMaterialBundle check directly",
            ));
            json!({
                "ok": false,
                "refusal_code": code,
                "cause": cause,
            })
        }
    };

    // 3. Mirror freshness: check explicit FWASTE_MIRROR_ROOT or local capture scaffold honestly (no fabricated dates).
    let mirror_check = match std::env::var("FWASTE_MIRROR_ROOT")
        .ok()
        .filter(|s| !s.trim().is_empty())
    {
        Some(raw) => {
            let p = PathBuf::from(&raw);
            if p.is_dir() {
                match std::fs::read_dir(&p) {
                    Ok(it) => {
                        let entry_count = it.filter_map(Result::ok).count();
                        json!({
                            "ok": true,
                            "status": "mounted",
                            "root": raw,
                            "entries": entry_count,
                        })
                    }
                    Err(e) => {
                        all_ok = false;
                        recovery_actions.push(NextAction::human(&format!(
                            "FWASTE_MIRROR_ROOT {raw:?} is not readable ({e})"
                        )));
                        json!({
                            "ok": false,
                            "status": "unreadable_configured_root",
                            "root": raw,
                            "error": e.to_string(),
                        })
                    }
                }
            } else {
                all_ok = false;
                recovery_actions.push(NextAction::human(&format!(
                    "FWASTE_MIRROR_ROOT {raw:?} does not exist or is not a directory"
                )));
                json!({
                    "ok": false,
                    "status": "missing_configured_root",
                    "root": raw,
                })
            }
        }
        None => {
            let has_week1_data = find_workspace_path("data/week1").is_some();
            let has_capture_tool = find_workspace_path("tools/week1_capture").is_some();
            json!({
                "ok": true,
                "status": if has_week1_data { "local_week1_present" } else { "local_w0_baseline" },
                "week1_capture_tool_present": has_capture_tool,
                "note": if has_week1_data {
                    "local week1 WARC mirror directory detected under data/week1"
                } else {
                    "M0 operates on versioned W0 packs; set FWASTE_MIRROR_ROOT to verify an external WARC mirror"
                },
            })
        }
    };

    // 4. Sealer reachability: validate optional FWASTE_SEALER_URL syntax without making network calls in offline check.
    let sealer_check = match std::env::var("FWASTE_SEALER_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
    {
        Some(url) => {
            let valid_url = valid_http_url(&url);
            if !valid_url {
                all_ok = false;
                recovery_actions.push(NextAction::human(&format!(
                    "FWASTE_SEALER_URL {url:?} must be a valid https:// or http:// URL with a non-empty host"
                )));
            }
            json!({
                "ok": valid_url,
                "mode": "configured_endpoint_offline_check",
                "url": url,
                "note": "doctor checks endpoint configuration offline without issuing network requests",
            })
        }
        None => json!({
            "ok": true,
            "mode": "offline_local_verifier_ready",
            "note": "M0 offline receipt sealing and verification use fwaste-sealer and fwaste-verify; set FWASTE_SEALER_URL when a remote sealer is provisioned",
        }),
    };

    // 5. Runtime obligation & leak detector check (`fwaste-runtime` / `asupersync` LabRuntime).
    // `run_lab_protocol` starts a shared ledger balance at 1_000 and credits/debits symmetrically (+delta/-delta),
    // so exact conservation requires `final_balance == 1_000`.
    let lab_report = run_lab_protocol(0xD0C7_0001, 2, 2);
    let leak_detected = check_lab_detects_planted_obligation_leak(0xD0C7_0002);
    let runtime_ok = lab_report.quiescent
        && lab_report.invariant_violations.is_empty()
        && lab_report.temporal_invariant_failures.is_empty()
        && lab_report.final_balance == 1_000
        && leak_detected;
    if !runtime_ok {
        all_ok = false;
    }
    let runtime_check = json!({
        "ok": runtime_ok,
        "lab_quiescent": lab_report.quiescent,
        "lab_invariant_violations": lab_report.invariant_violations.len(),
        "lab_temporal_failures": lab_report.temporal_invariant_failures.len(),
        "lab_final_balance": lab_report.final_balance,
        "planted_leak_detected": leak_detected,
    });

    let exit = if all_ok {
        ExitCode::Ok
    } else {
        ExitCode::VerificationFailure
    };

    let result = json!({
        "kind": "report",
        "healthy": all_ok,
        "checks": {
            "install": install_check,
            "pins": pins_check,
            "mirror": mirror_check,
            "sealer": sealer_check,
            "runtime": runtime_check,
        },
    });

    let mut env = base_envelope("doctor", world, as_of, exit, Some(result));
    env.refusals = refusals;
    if all_ok {
        env.next_actions = vec![
            NextAction::cmd(&["fwaste"], "return to operational triage"),
            NextAction::cmd(
                &["fwaste", "wastedb", "query", "--closure"],
                "inspect exact 1.000 composition closure and MRF paper-removal conservation oracle",
            ),
            NextAction::cmd(
                &["fwaste", "robot-docs", "study"],
                "review flight-school discipline and runnable self-check drills",
            ),
        ];
    } else if recovery_actions.is_empty() {
        env.next_actions = vec![NextAction::cmd(
            &["fwaste", "robot-docs", "verb", "list"],
            "inspect registered and built verbs",
        )];
    } else {
        env.next_actions = recovery_actions;
    }
    env
}

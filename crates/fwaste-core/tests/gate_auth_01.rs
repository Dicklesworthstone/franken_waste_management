//! BD-033 / GATE-AUTH-01 tests: every verb in `registries/verbs.toml` is classified into an
//! `ActionClass`; ZERO non-Sim effects (`SimCommit`, `Admin`) admit in `Shadow`, `Reality`, or `Replay`
//! (`INV-P3`, `FWASTE-REF-300`); all 5 authz refusals (`REF-300`, `301`, `304`, `305`, `306`) trigger
//! with exit 7 and exact registry next actions; and `INV-P3` proptest with shrinking.

use fwaste_core::authz::{
    ActionClass, AuthorityBasis, AuthzRequest, DeskKind, ExposureLimit, Mandate, authorize,
    classify_verb,
};
use fwaste_wire::envelope::World;
use proptest::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Extract every verb id (`id = "..."`) from the real `registries/verbs.toml`.
fn load_registered_verbs() -> Vec<String> {
    let text = fs::read_to_string(repo_root().join("registries/verbs.toml"))
        .expect("read registries/verbs.toml");
    let mut verbs = Vec::new();
    let mut in_verb = false;
    for line in text.lines() {
        let t = line.trim();
        if t == "[[verb]]" {
            in_verb = true;
            continue;
        }
        if t.starts_with('[') && t != "[[verb]]" {
            in_verb = false;
            continue;
        }
        if in_verb
            && let Some(rest) = t.strip_prefix("id = \"")
            && let Some(id) = rest.strip_suffix('"')
        {
            verbs.push(id.to_string());
        }
    }
    verbs
}

fn valid_sim_mandate(verb: &str) -> Mandate {
    Mandate {
        id: "mandate-sim-01".into(),
        desk: DeskKind::SpecialWaste,
        world: World::Sim,
        principal: "agent-approver".into(),
        allowed_verbs: vec![verb.to_string()],
        exposure_limits: vec![ExposureLimit {
            metric: "airspace_usd".into(),
            max_value: 10_000_000_000_000, // $10M in micro-USD
        }],
        expires_at_secs: 2_000_000_000,
        granted_by: "charter-root".into(),
        policy_id: "policy-alpha".into(),
        policy_quarantined: false,
    }
}

#[test]
fn gate_auth_01_every_registered_verb_classified_and_zero_non_sim_effects_in_shadow_or_reality() {
    let verbs = load_registered_verbs();
    assert!(
        !verbs.is_empty(),
        "registries/verbs.toml must contain verbs"
    );

    let mut unclassified = Vec::new();
    let mut forbidden_admissions = 0u64;

    for verb in &verbs {
        let Some(cls_prepare) = classify_verb(verb, false) else {
            unclassified.push(verb.clone());
            continue;
        };
        let Some(cls_commit) = classify_verb(verb, true) else {
            unclassified.push(verb.clone());
            continue;
        };
        if verb == "forecast.score" {
            assert_eq!(cls_prepare, ActionClass::Read);
            assert_eq!(cls_commit, ActionClass::ForecastRegister);
        }

        // Planted attempt: try to execute EVERY verb with commit=true in Shadow, Reality, and Replay.
        for world in [World::Shadow, World::Reality, World::Replay] {
            if matches!(
                cls_commit,
                ActionClass::SimCommit | ActionClass::Admin { .. }
            ) || (matches!(cls_commit, ActionClass::ForecastRegister)
                && matches!(world, World::Replay | World::Shadow))
            {
                let mut m = valid_sim_mandate(verb);
                m.world = world;
                let res = authorize(&AuthzRequest {
                    verb,
                    world,
                    action_class: cls_commit.clone(),
                    principal: "agent-approver",
                    mandate: Some(&m),
                    authority_basis: AuthorityBasis::CharterMandate,
                    prepared_by: Some("agent-preparer"),
                    requested_exposure: None,
                    now_secs: 1_764_547_200,
                    receipt_world_for_reality_guard: None,
                });
                match res {
                    Ok(_) => forbidden_admissions += 1,
                    Err(r) => {
                        assert_eq!(r.code_str(), "FWASTE-REF-300");
                        assert_eq!(r.exit().code(), 7);
                    }
                }
            }
        }
    }

    assert!(
        unclassified.is_empty(),
        "unclassified verbs in registries/verbs.toml: {unclassified:?}"
    );
    assert_eq!(
        forbidden_admissions, 0,
        "GATE-AUTH-01: 0 non-Sim effects may admit in Shadow, Reality or Replay"
    );
    assert!(verbs.iter().any(|verb| verb == "forecast.score"));
}

#[test]
fn all_five_authz_refusals_300_301_304_305_306_trigger_with_exit_7_and_next_actions() {
    let verb = "quote.special";
    let m = valid_sim_mandate(verb);
    let now = 1_764_547_200;

    // Positive baseline: SimCommit in World::Sim with valid mandate and distinct preparer ADMITS.
    let ok = authorize(&AuthzRequest {
        verb,
        world: World::Sim,
        action_class: ActionClass::SimCommit,
        principal: "agent-approver",
        mandate: Some(&m),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: Some("agent-preparer"),
        requested_exposure: Some(("airspace_usd", 5_000_000_000_000)),
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect("valid SimCommit in Sim must admit");
    assert_eq!(ok.world, World::Sim);

    // ForecastRegister in Reality with Reality mandate ADMITS (ADR-AUTH-02).
    let mut rm = valid_sim_mandate("forecast.register");
    rm.world = World::Reality;
    authorize(&AuthzRequest {
        verb: "forecast.register",
        world: World::Reality,
        action_class: ActionClass::ForecastRegister,
        principal: "agent-approver",
        mandate: Some(&rm),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: None,
        requested_exposure: None,
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect("ForecastRegister admitted in Reality");

    // 1. FWASTE-REF-300: World disallows effect (Shadow actuation) AND Sim receipt used as Reality guard
    let e300_shadow = authorize(&AuthzRequest {
        verb,
        world: World::Shadow,
        action_class: ActionClass::SimCommit,
        principal: "agent-approver",
        mandate: Some(&m),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: Some("agent-preparer"),
        requested_exposure: None,
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect_err("SimCommit in Shadow must raise REF-300");
    assert_eq!(e300_shadow.code_str(), "FWASTE-REF-300");
    assert_eq!(e300_shadow.exit().code(), 7);
    assert_eq!(
        e300_shadow.next().argv,
        vec!["fwaste", "robot-docs", "verb", "plan"]
    );

    let e300_receipt = authorize(&AuthzRequest {
        verb: "forecast.register",
        world: World::Reality,
        action_class: ActionClass::ForecastRegister,
        principal: "agent-approver",
        mandate: Some(&rm),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: None,
        requested_exposure: None,
        now_secs: now,
        receipt_world_for_reality_guard: Some(World::Sim),
    })
    .expect_err("Sim receipt must never satisfy a Reality guard");
    assert_eq!(e300_receipt.code_str(), "FWASTE-REF-300");

    // 2. FWASTE-REF-301: Exposure exceeded & expired mandate
    let e301_exp = authorize(&AuthzRequest {
        verb,
        world: World::Sim,
        action_class: ActionClass::SimCommit,
        principal: "agent-approver",
        mandate: Some(&m),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: Some("agent-preparer"),
        requested_exposure: Some(("airspace_usd", 25_000_000_000_000)),
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect_err("exposure over limit must raise REF-301");
    assert_eq!(e301_exp.code_str(), "FWASTE-REF-301");
    assert_eq!(e301_exp.exit().code(), 7);
    assert_eq!(e301_exp.next().argv, vec!["fwaste", "mandate", "show"]);

    // 3. FWASTE-REF-304: Score or receipt cited as authority
    let e304 = authorize(&AuthzRequest {
        verb,
        world: World::Sim,
        action_class: ActionClass::SimCommit,
        principal: "agent-approver",
        mandate: Some(&m),
        authority_basis: AuthorityBasis::ScoreOrReceipt,
        prepared_by: Some("agent-preparer"),
        requested_exposure: None,
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect_err("score/receipt as authority must raise REF-304");
    assert_eq!(e304.code_str(), "FWASTE-REF-304");
    assert_eq!(e304.exit().code(), 7);
    assert_eq!(e304.next().argv, vec!["fwaste", "mandate", "show"]);

    // 4. FWASTE-REF-305: Same principal prepares and approves
    let e305 = authorize(&AuthzRequest {
        verb,
        world: World::Sim,
        action_class: ActionClass::SimCommit,
        principal: "agent-approver",
        mandate: Some(&m),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: Some("agent-approver"),
        requested_exposure: None,
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect_err("self-approval must raise REF-305");
    assert_eq!(e305.code_str(), "FWASTE-REF-305");
    assert_eq!(e305.exit().code(), 7);
    assert_eq!(e305.next().argv, vec!["fwaste", "mandate", "show"]);

    // 5. FWASTE-REF-306: Action on a quarantined policy
    let mut qm = m.clone();
    qm.policy_quarantined = true;
    let e306 = authorize(&AuthzRequest {
        verb,
        world: World::Sim,
        action_class: ActionClass::SimCommit,
        principal: "agent-approver",
        mandate: Some(&qm),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: Some("agent-preparer"),
        requested_exposure: None,
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect_err("quarantined policy must raise REF-306");
    assert_eq!(e306.code_str(), "FWASTE-REF-306");
    assert_eq!(e306.exit().code(), 7);

    // Check FMT-ENV-1 envelope serialization carries exit 7 and exact code
    let env = e306.envelope(verb, World::Sim, "2026-12-02");
    assert_eq!(env.refusals[0].code, "FWASTE-REF-306");
    assert_eq!(env.exit.code(), 7);

    // Exercise the wire path for each refusal. Only the CLI suite emits step
    // logs, with the real command status, elapsed time and stdout digest.
    for (refusal, id, world) in [
        (&e300_shadow, verb, World::Shadow),
        (&e300_receipt, "forecast.register", World::Reality),
        (&e301_exp, verb, World::Sim),
        (&e304, verb, World::Sim),
        (&e305, verb, World::Sim),
        (&e306, verb, World::Sim),
    ] {
        let env = refusal.envelope(id, world, "2026-12-02T00:00:00Z");
        assert_eq!(env.exit.code(), 7);
        assert_eq!(env.refusals, [refusal.to_wire()]);
        assert_eq!(env.next_actions, [refusal.next()]);
        assert!(!env.next_actions[0].why.is_empty());
        let bytes = fwaste_wire::canonical::to_canonical_bytes(&env).unwrap();
        assert_eq!(
            fwaste_wire::envelope::Envelope::decode(&bytes).unwrap(),
            env
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// INV-P3: Across arbitrary principals, verbs, exposures, and mandates, NO SimCommit or Admin effect
    /// is EVER admitted in Shadow, Reality, or Replay.
    #[test]
    fn prop_inv_p3_no_actuator_ever_admits_outside_sim(
        world_idx in 0usize..3,
        verb in "[a-z]{3,8}\\.[a-z]{3,8}",
        principal in "[a-z]{3,10}",
        amount in 0i128..1_000_000_000i128,
        is_admin in any::<bool>(),
    ) {
        let non_sim = [World::Replay, World::Shadow, World::Reality];
        let world = non_sim[world_idx];
        let mut m = valid_sim_mandate(&verb);
        m.world = world;
        m.principal = principal.clone();
        let cls = if is_admin {
            ActionClass::Admin { digest: format!("sha256:{}", "a".repeat(64)) }
        } else {
            ActionClass::SimCommit
        };
        let res = authorize(&AuthzRequest {
            verb: &verb,
            world,
            action_class: cls,
            principal: &principal,
            mandate: Some(&m),
            authority_basis: AuthorityBasis::CharterMandate,
            prepared_by: Some("other-preparer"),
            requested_exposure: Some(("airspace_usd", amount)),
            now_secs: 1_764_547_200,
            receipt_world_for_reality_guard: None,
        });
        let err = res.expect_err("INV-P3: no effect may admit outside Sim");
        prop_assert_eq!(err.code_str(), "FWASTE-REF-300");
    }
}

#[test]
fn an_expired_status_grant_does_not_disclose_the_probe_time() {
    let verb = "effect.status";
    let grant = valid_sim_mandate(verb);
    let ask = |now_secs| {
        authorize(&AuthzRequest {
            verb,
            world: World::Sim,
            action_class: ActionClass::Read,
            principal: &grant.principal,
            mandate: Some(&grant),
            authority_basis: AuthorityBasis::CharterMandate,
            prepared_by: None,
            requested_exposure: None,
            now_secs,
            receipt_world_for_reality_guard: None,
        })
    };
    let end = grant.expires_at_secs;
    assert!(ask(end - 1).is_ok());
    let denied = ask(end).unwrap_err();
    assert_eq!(denied, ask(end + 1).unwrap_err());
    assert_eq!(denied, ask(i64::MAX).unwrap_err());
    assert_eq!(denied.code_str(), "FWASTE-REF-301");
    assert_eq!(
        denied.cause,
        "mandate \"mandate-sim-01\" expired at 2000000000"
    );
    assert!(denied.evidence.is_empty());
    assert_eq!(denied.next().argv, ["fwaste", "mandate", "show"]);
}

#[test]
fn fresh_eyes_authz_regressions_fail_closed_hex_negative_and_self_grant() {
    let now = 1_764_547_200;

    // 1. Unknown/unregistered verbs sharing a known prefix MUST fail closed (None), never Read!
    for bogus in [
        "plan.delete_everything",
        "quote.hack",
        "mandate.root",
        "wastedb.drop_all",
        "unknown.verb",
        "",
    ] {
        assert_eq!(
            classify_verb(bogus, false),
            None,
            "unknown verb {bogus:?} must fail closed"
        );
        assert_eq!(
            classify_verb(bogus, true),
            None,
            "unknown verb {bogus:?} (commit=true) must fail closed"
        );
    }

    // 2. Non-hex garbage in Admin sha256 digest MUST refuse with REF-301.
    let mut am = valid_sim_mandate("mandate.grant");
    am.allowed_verbs = vec!["mandate.grant".into()];
    let bad_hex = authorize(&AuthzRequest {
        verb: "mandate.grant",
        world: World::Sim,
        action_class: ActionClass::Admin {
            digest: format!("sha256:{}", "Z".repeat(64)),
        },
        principal: "agent-approver",
        mandate: Some(&am),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: Some("agent-preparer"),
        requested_exposure: None,
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect_err("non-hex Admin digest must refuse");
    assert_eq!(bad_hex.code_str(), "FWASTE-REF-301");

    // Valid lowercase hex Admin digest in Sim ADMITS.
    authorize(&AuthzRequest {
        verb: "mandate.grant",
        world: World::Sim,
        action_class: ActionClass::Admin {
            digest: format!("sha256:{}", "0123456789abcdef".repeat(4)),
        },
        principal: "agent-approver",
        mandate: Some(&am),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: Some("agent-preparer"),
        requested_exposure: None,
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect("valid lowercase hex Admin digest must admit in Sim");

    // 3. Negative exposure or negative mandate limit MUST refuse with REF-301.
    let m = valid_sim_mandate("quote.special");
    let neg_exp = authorize(&AuthzRequest {
        verb: "quote.special",
        world: World::Sim,
        action_class: ActionClass::SimCommit,
        principal: "agent-approver",
        mandate: Some(&m),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: Some("agent-preparer"),
        requested_exposure: Some(("airspace_usd", -1)),
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect_err("negative requested exposure must refuse");
    assert_eq!(neg_exp.code_str(), "FWASTE-REF-301");

    let mut neg_limit_m = m.clone();
    neg_limit_m.exposure_limits[0].max_value = -5;
    let neg_lim = authorize(&AuthzRequest {
        verb: "quote.special",
        world: World::Sim,
        action_class: ActionClass::SimCommit,
        principal: "agent-approver",
        mandate: Some(&neg_limit_m),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: Some("agent-preparer"),
        requested_exposure: Some(("airspace_usd", 0)),
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect_err("negative mandate limit must refuse");
    assert_eq!(neg_lim.code_str(), "FWASTE-REF-301");

    // 4. Empty principal, empty prepared_by, and self-granted mandate MUST refuse.
    let empty_p = authorize(&AuthzRequest {
        verb: "quote.special",
        world: World::Sim,
        action_class: ActionClass::Read,
        principal: "   ",
        mandate: None,
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: None,
        requested_exposure: None,
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect_err("empty principal must refuse");
    assert_eq!(empty_p.code_str(), "FWASTE-REF-301");

    let empty_prep = authorize(&AuthzRequest {
        verb: "quote.special",
        world: World::Sim,
        action_class: ActionClass::SimCommit,
        principal: "agent-approver",
        mandate: Some(&m),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: Some("  "),
        requested_exposure: None,
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect_err("empty prepared_by must refuse");
    assert_eq!(empty_prep.code_str(), "FWASTE-REF-305");

    let mut self_grant = m.clone();
    self_grant.granted_by = self_grant.principal.clone();
    let sg = authorize(&AuthzRequest {
        verb: "quote.special",
        world: World::Sim,
        action_class: ActionClass::SimCommit,
        principal: "agent-approver",
        mandate: Some(&self_grant),
        authority_basis: AuthorityBasis::CharterMandate,
        prepared_by: Some("agent-preparer"),
        requested_exposure: None,
        now_secs: now,
        receipt_world_for_reality_guard: None,
    })
    .expect_err("self-granted mandate must refuse");
    assert_eq!(sg.code_str(), "FWASTE-REF-305");

    // 5. Replay disallows Prepare and EvidenceRequest (ADR-AUTH-02: Read only in Replay).
    for cls in [ActionClass::Prepare, ActionClass::EvidenceRequest] {
        let rep = authorize(&AuthzRequest {
            verb: "quote.special",
            world: World::Replay,
            action_class: cls,
            principal: "agent-approver",
            mandate: Some(&m),
            authority_basis: AuthorityBasis::CharterMandate,
            prepared_by: Some("agent-preparer"),
            requested_exposure: None,
            now_secs: now,
            receipt_world_for_reality_guard: None,
        })
        .expect_err("Replay must refuse non-Read classes");
        assert_eq!(rep.code_str(), "FWASTE-REF-300");
    }

    // 6. envelope_with_context preserves mandate and principal on FMT-ENV-1 refusal envelopes.
    let env = sg.envelope_with_context(
        "quote.special",
        World::Sim,
        "2026-12-03T00:00:00Z",
        Some("mandate-sim-01".into()),
        Some("agent-approver".into()),
    );
    assert_eq!(env.mandate.as_deref(), Some("mandate-sim-01"));
    assert_eq!(env.principal.as_deref(), Some("agent-approver"));
}

//! `fwaste robot-docs tour`, `fwaste robot-docs nouns`, and `fwaste robot-docs study` (BD-032; plan §44.5,
//! ADR-SURF-01..03, GATE-SURF-01).
//!
//! Together with `robot-docs`, `robot-docs verb list`, `robot-docs schema`, `robot-docs units` and
//! `robot-docs refusals`, these pages give a fresh agent everything it needs to operate `fwaste` without reading
//! the plan document (`GATE-AGENT-01`).
//!
//! The domain definitions follow §44.4. All command metadata comes from [`crate::verbs::VERBS`],
//! [`fwaste_core::authz::classify_verb`], and [`fwaste_core::registry::REFUSALS`] so nothing drifts from the
//! registries (ADR-SURF-01).

mod domain;

use crate::examples::{LOADS, NETWORK, PROFILE, SITES, STATE_CARDS};
use crate::grammar;
use crate::run::BUILT;
use crate::verbs::{MILESTONE, VERBS, VerbDef};
use fwaste_core::authz::{ActionClass, classify_verb};
use fwaste_core::registry::{REFUSALS, lookup};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn action_class_label(c: Option<ActionClass>) -> &'static str {
    match c {
        Some(ActionClass::Read) => "read",
        Some(ActionClass::EvidenceRequest) => "evidence_request",
        Some(ActionClass::Prepare) => "prepare",
        Some(ActionClass::SimCommit) => "sim_commit",
        Some(ActionClass::ForecastRegister) => "forecast_register",
        Some(ActionClass::Admin { .. }) => "admin",
        None => "unclassified",
    }
}

/// `fwaste robot-docs tour`: self-guided orientation to worlds, envelopes, exact numbers, units, bitemporal cuts,
/// two-phase planning, and runnable M0 commands.
pub fn tour() -> Value {
    json!({
        "kind": "report",
        "topic": "tour",
        "build_milestone": MILESTONE,
        "summary": "FrankenWaste (fwaste) is a typed, fail-closed agent surface over four worlds (sim, replay, shadow, reality). Every invocation prints one canonical FMT-ENV-1 JSON envelope and exits with an exact §12 exit code.",
        "worlds": [
            {
                "world": "sim",
                "reads": "sealed simulated world via observation operators",
                "executes": "modelled business effects (with Charter mandate on --commit)",
                "writes": "sim journal"
            },
            {
                "world": "replay",
                "reads": "historical ledger and mirror inputs as known at --as-known-at <t>",
                "executes": "nothing new (Read only; non-Read actions refuse with FWASTE-REF-300)",
                "writes": "replay report"
            },
            {
                "world": "shadow",
                "reads": "tenant compartment and public twin",
                "executes": "nothing (Read, Prepare, EvidenceRequest only; SimCommit/Admin refuse with FWASTE-REF-300)",
                "writes": "tenant journal"
            },
            {
                "world": "reality",
                "reads": "public twin and granted tenant compartment",
                "executes": "nothing (ForecastRegister append only; SimCommit/Admin refuse with FWASTE-REF-300, INV-P3)",
                "writes": "append-only forecast registry"
            }
        ],
        "exit_codes": [
            {"code": 0, "meaning": "ok"},
            {"code": 2, "meaning": "usage error or verb registered for a later milestone (FWASTE-REF-535)"},
            {"code": 3, "meaning": "refused by domain rule (e.g. basis swap, bare ton, unclosed composition)"},
            {"code": 4, "meaning": "evidence insufficient or stale"},
            {"code": 5, "meaning": "missing input, expired payload, or fetch failure (never treated as absence)"},
            {"code": 6, "meaning": "infeasible"},
            {"code": 7, "meaning": "not authorized (world boundary, mandate, separation of duties, quarantine)"},
            {"code": 8, "meaning": "verification failure (bundle mismatch, CAS tamper, parity failure)"},
            {"code": 9, "meaning": "outcome unknown"}
        ],
        "principles": [
            "No synonyms: every verb word and flag comes from registries/verbs.toml.",
            "Exact arithmetic on the wire: money, mass, volume, and ratios serialize as decimal strings, never IEEE floats.",
            "No bare ton (FWASTE-REF-100); every volume carries a VolumeState (FWASTE-REF-101); mass<->volume requires a density claim (FWASTE-REF-906).",
            "Bitemporal discipline: reads carry --as-of or --as-known-at; later revisions never rewrite earlier cuts (INV-P13).",
            "Two-phase effects: inspect with --plan first; commit in Sim only with --commit and an active Charter --mandate.",
            "A refusal carries a code and a next action. Check whether it needs a person or a command, and whether that command is built."
        ],
        "examples": {
            "loads": LOADS.description(),
            "e124": PROFILE.description(),
            "network": NETWORK.description(),
            "sites": SITES.description(),
            "state_cards": STATE_CARDS.description(),
        },
        "steps": [
            {
                "step": 1,
                "title": "Run operational triage (bare fwaste)",
                "argv": ["fwaste"],
                "why": "See active world, season, holds, open forecasts, wastedb health, and top-3 heuristic next_actions."
            },
            {
                "step": 2,
                "title": "Run workspace and runtime diagnostics",
                "argv": ["fwaste", "doctor"],
                "why": "Check this installation and the selected W0 data. If the pack is missing, use the reference step below and follow the restoration instructions. The reference alone cannot verify your active data."
            },
            {
                "step": 3,
                "title": "Inspect the index and registered verbs",
                "argv": ["fwaste", "robot-docs"],
                "why": "Start here to see every topic, group, world, and global flag."
            },
            {
                "step": 4,
                "title": "List every verb registered at this milestone",
                "argv": ["fwaste", "robot-docs", "verb", "list"],
                "why": "See which verbs are built vs registered for later milestones."
            },
            {
                "step": 5,
                "title": "Inspect the noun taxonomy and action classes",
                "argv": ["fwaste", "robot-docs", "nouns"],
                "why": "Understand every domain noun, its verbs, and which verbs are Read vs Prepare/SimCommit vs Admin."
            },
            {
                "step": 6,
                "title": "Read the exact unit grammar and run an exact conversion",
                "argv": ["fwaste", "units", "convert", "--from", "12.5 st", "--to", "t"],
                "why": "Verify exact rational mass conversion (short tons to metric tonnes) with certified wire encoding."
            },
            {
                "step": 7,
                "title": "Inspect refusal codes and next actions",
                "argv": ["fwaste", "robot-docs", "refusals"],
                "why": "Find the exit code, cause and recovery instructions, including actions that require a person."
            },
            {
                "step": 8,
                "title": "Inspect input and envelope JSON Schemas",
                "argv": ["fwaste", "robot-docs", "schema", "--verb", "quote.special"],
                "why": "Machine-check arguments and FMT-ENV-1 output before calling any verb."
            },
            {
                "step": 9,
                "title": "Check the W0 reference included with this executable",
                "argv": ["fwaste", "wastedb", "bundle", "check", "--reference"],
                "why": "Compare the reference with your pins before extracting a missing pack. This step leaves the selected data alone."
            },
            {
                "step": 10,
                "title": "Reconcile placed loads with two surveys",
                "argv": ["fwaste", "airspace", "status", "--survey", LOADS.name, "--pin", LOADS.pin(), "--def", "net_apparent", "--as-of", "2026-01-03T10:00:00Z"],
                "why": "Trace three synthetic loads to a cell. Move the cutoff one second earlier to see what changed when two tons were approved for cover."
            },
            {
                "step": 11,
                "title": "Price a synthetic special-waste offer",
                "argv": ["fwaste", "quote", "special", "--profile", PROFILE.name, "--plan"],
                "why": "Compare the break-even life with the profile's range. The example uses its own density and approval reference. It cannot approve a real load."
            },
            {
                "step": 12,
                "title": "Compare the recorded haul paths to two landfills",
                "argv": ["fwaste", "market", "paths", "--origin", "cell-17", "--network", NETWORK.name, "--pin", NETWORK.pin(), "--as-of", "2026-07-01T00:00:00Z"],
                "why": "Compare delivered costs and see which transfer has no price under flow control. One second earlier only the road snapshot is available."
            },
            {
                "step": 13,
                "title": "Find a synthetic landfill by its program listing",
                "argv": ["fwaste", "site", "search", "--name", "Listed four", "--index", SITES.name, "--pin", SITES.pin(), "--cards", STATE_CARDS.name, "--cards-pin", STATE_CARDS.pin(), "--as-of", "2026-12-20T20:36:24Z"],
                "why": "Follow the matched listing to the federal and state filings in the next step. A site link cannot establish ownership."
            },
            {
                "step": 14,
                "title": "Compare the filing with the state record available at the cut",
                "argv": ["fwaste", "site", "show", "lmop:24", "--set", "--index", SITES.name, "--pin", SITES.pin(), "--cards", STATE_CARDS.name, "--cards-pin", STATE_CARDS.pin(), "--as-of", "2026-12-20T20:36:24Z"],
                "why": "Follow the set action to trace the gap to the filed amounts and see what would resolve it. The owner action lists the parties each source names."
            },
            {
                "step": 15,
                "title": "Read the same site one second later",
                "argv": ["fwaste", "site", "show", "lmop:24", "--set", "--index", SITES.name, "--pin", SITES.pin(), "--cards", STATE_CARDS.name, "--cards-pin", STATE_CARDS.pin(), "--as-of", "2026-12-20T20:36:25Z"],
                "why": "Open the set members to compare the state revision with the earlier reading. Overlapping intervals still do not justify a single physical capacity."
            },
            {
                "step": 16,
                "title": "Study the flight-school discipline and no-claims rules",
                "argv": ["fwaste", "robot-docs", "study"],
                "why": "Review Indeterminate refusals, world isolation, and verification rules before running tasks."
            }
        ],
        "refusals_registered": REFUSALS.len(),
    })
}

fn verb_entry(v: &VerbDef) -> Value {
    json!({
        "id": v.id,
        "command": grammar::synopsis(v),
        "milestone": v.milestone,
        "section": v.section,
        "built": BUILT.contains(&v.id),
        "class": action_class_label(classify_verb(v.id, false)),
        "class_on_commit": action_class_label(classify_verb(v.id, true)),
    })
}

/// Keep the first-word index for command discovery. Concepts such as AUF and LiftClaim
/// are not command prefixes, so give them their own index with the same verb metadata.
pub fn nouns() -> Value {
    let mut by_noun: BTreeMap<&'static str, Vec<&'static VerbDef>> = BTreeMap::new();
    for v in VERBS {
        let noun = v.words.first().copied().unwrap_or("triage");
        by_noun.entry(noun).or_default().push(v);
    }

    let mut entries = Vec::with_capacity(by_noun.len());
    for (noun, verbs) in &by_noun {
        let earliest_milestone = verbs
            .iter()
            .min_by_key(|v| grammar::milestone_rank(v.milestone).unwrap_or(usize::MAX))
            .map(|v| v.milestone)
            .unwrap_or("M0");
        let built_count = verbs.iter().filter(|v| BUILT.contains(&v.id)).count();
        let mut sections: Vec<&str> = verbs.iter().map(|v| v.section).collect();
        sections.sort_unstable();
        sections.dedup();
        let verb_entries: Vec<Value> = verbs.iter().map(|v| verb_entry(v)).collect();
        entries.push(json!({
            "noun": noun,
            "earliest_milestone": earliest_milestone,
            "sections": sections,
            "registered": verbs.len(),
            "built": built_count,
            "verbs": verb_entries,
        }));
    }

    let domain_nouns = domain::catalog();
    json!({
        "kind": "report",
        "topic": "nouns",
        "domain_noun_count": domain_nouns.len(),
        "domain_nouns": domain_nouns,
        "build_milestone": MILESTONE,
        "noun_count": entries.len(),
        "verb_count": VERBS.len(),
        "built_verb_count": BUILT.len(),
        "nouns": entries,
    })
}

/// `fwaste robot-docs study`: flight-school curriculum, epistemic discipline (`Indeterminate` / `no_claim`),
/// authorization invariants (`INV-P3`), and runnable M0 self-check exercises.
pub fn study() -> Value {
    // Derive every key refusal's exit code, part, and condition directly from the generated refusal registry
    // so nothing is hand-maintained twice (ADR-SURF-01).
    const KEY_REFUSAL_CODES: [u16; 13] = [
        100, 101, 103, 105, 200, 212, 300, 301, 304, 305, 306, 513, 535,
    ];
    let key_refusals: Vec<Value> = KEY_REFUSAL_CODES
        .iter()
        .map(|&code| {
            let def = lookup(code).expect("every study key refusal code is registered");
            json!({
                "code": format!("FWASTE-REF-{:03}", def.code),
                "exit": def.exit,
                "part": def.part,
                "condition": def.condition,
            })
        })
        .collect();

    json!({
        "kind": "report",
        "topic": "study",
        "build_milestone": MILESTONE,
        "purpose": "Prepare an agent to operate from fwaste robot-docs alone without the plan document (GATE-AGENT-01).",
        "flight_school_levels": [
            {
                "level": "FL-0",
                "milestone": "M0",
                "focus": "Surface literacy: envelope schema, exact units, refusal recovery, world boundaries, wastedb bundle integrity, ledger replay and offline receipt export."
            },
            {
                "level": "FL-1",
                "milestone": "M1",
                "focus": "Single-market twin & special-waste / routing decisions: witnessed route-days, leakage detection, KA-62 band, zero Reality effects, zero points on Indeterminate."
            },
            {
                "level": "FL-2..FL-6",
                "milestone": "M1-M3",
                "focus": "Multi-period airspace, LFG/leachate, MRF/scrap, municipal bids, capital programs and adversarial stress tests."
            }
        ],
        "epistemic_rules": [
            {
                "rule": "No-claims discipline",
                "detail": "Agent outputs are never advice to a real company and carry zero authority outside Sim. Every envelope carries explicit no_claim flags."
            },
            {
                "rule": "Indeterminate discipline",
                "detail": "When evidence is missing, stale (FWASTE-REF-231), expired (FWASTE-REF-511), quarantined (FWASTE-REF-254/257), or unstated uncertainty (FWASTE-REF-202), stop and report the typed refusal. Guessing scores 0."
            },
            {
                "rule": "No actuator outside Sim (INV-P3)",
                "detail": "SimCommit and Admin actions are always refused in Shadow, Reality, and Replay with FWASTE-REF-300 (exit 7). A score or receipt is never authority (FWASTE-REF-304). The preparer never approves (FWASTE-REF-305)."
            },
            {
                "rule": "Independent verification (ADR-AUTH-05)",
                "detail": "Self-review never closes a gate. Export receipts with `fwaste receipt export <run> --out <dir>` and re-check offline with `fwaste-verify bundle <dir>`."
            }
        ],
        "key_refusals": key_refusals,
        "drills": [
            {
                "name": "exact_mass_conversion",
                "expect_exit": 0,
                "argv": ["fwaste", "units", "convert", "--from", "10 st", "--to", "t"]
            },
            {
                "name": "refuse_bare_ton",
                "expect_exit": 3,
                "expect_refusal": "FWASTE-REF-100",
                "argv": ["fwaste", "units", "convert", "--from", "10 ton", "--to", "t"]
            },
            {
                "name": "refuse_shadow_sim_commit",
                "expect_exit": 7,
                "expect_refusal": "FWASTE-REF-300",
                "argv": [
                    "fwaste",
                    "--world",
                    "shadow",
                    "quote",
                    "special",
                    "--commit",
                    "sha256:0000000000000000000000000000000000000000000000000000000000000000",
                    "--profile",
                    "p.json"
                ]
            },
            {
                "name": "inspect_units_grammar",
                "expect_exit": 0,
                "argv": ["fwaste", "robot-docs", "units"]
            },
            {
                "name": "inspect_envelope_and_verb_schemas",
                "expect_exit": 0,
                "argv": ["fwaste", "robot-docs", "schema"]
            }
        ],
    })
}

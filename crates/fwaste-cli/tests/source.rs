//! Offline agent consumer of the byte-exact BD-037 mirror fixture.
#[path = "support/cli_step.rs"]
mod cli_step;
#[path = "../../../tests/e2e/bd-037/fixture.rs"]
mod fixture;

use fixture::{CUT, ISOLATED, PUBLIC, digest, expected};
use fwaste_core::time::TxTime;
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

struct Files(PathBuf);

impl Files {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("source-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn save(&self, catalog: &Value, rights: &Value) -> String {
        let bytes = serde_json::to_vec(catalog).unwrap();
        fs::write(self.0.join("catalog.json"), &bytes).unwrap();
        fs::write(
            self.0.join("rights.json"),
            serde_json::to_vec(rights).unwrap(),
        )
        .unwrap();
        digest(&bytes)
    }

    fn argv(folder: &str, pin: &str, cut: &str, args: &[&str]) -> Vec<String> {
        ["--world", "replay", "--as-of", cut, "source"]
            .into_iter()
            .chain(args.iter().copied())
            .chain(["--catalog", folder, "--pin", pin])
            .map(str::to_owned)
            .collect()
    }

    fn inspect(&self, pin: &str, cut: &str, args: &[&str]) -> Envelope {
        let env = fwaste_cli::run(
            &Self::argv(self.0.to_str().unwrap(), pin, cut, args),
            TxTime::parse(CUT).unwrap(),
        );
        env.check().unwrap();
        env
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!(
                "could not remove test catalog {}: {error}",
                self.0.display()
            );
        }
    }
}

fn relay(name: &str, bytes: &[u8]) {
    use std::fmt::Write as _;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut encoded, "{byte:02x}").unwrap();
    }
    println!("BD037-OUTPUT {name} {encoded}");
}

fn unpack(encoded: &str, expected: &[u8]) -> Vec<u8> {
    assert_eq!(encoded.len(), expected.len() * 2);
    assert!(encoded.is_ascii());
    let bytes: Vec<_> = (0..encoded.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&encoded[i..i + 2], 16).unwrap())
        .collect();
    assert_eq!(bytes, expected, "foreign synthetic handoff");
    bytes
}

#[test]
fn source_catalog_handoff() {
    let dir = Files::new("handoff");
    let (catalog, rights) = expected();
    let catalog_bytes = serde_json::to_vec(&catalog).unwrap();
    let rights_bytes = serde_json::to_vec(&rights).unwrap();
    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".to_owned());
    let folder = dir.0.join("catalog");
    fs::create_dir(&folder).unwrap();

    // A standalone workspace test exercises the reader on the independently
    // assembled pair. Only a real worker transfer emits the two receipts
    // required by run.sh and the offline reader.
    let handoff = std::env::var_os("FWASTE_E2E_SOURCE_FILES");
    let (catalog_bytes, rights_bytes) = match &handoff {
        Some(value) => {
            let (a, b) = value.to_str().unwrap().split_once(':').unwrap();
            (unpack(a, &catalog_bytes), unpack(b, &rights_bytes))
        }
        None => (catalog_bytes, rights_bytes),
    };
    for (name, file, bytes) in [
        ("received-catalog", "catalog/catalog.json", &catalog_bytes),
        ("received-rights", "catalog/rights.json", &rights_bytes),
    ] {
        fs::write(dir.0.join(file), bytes).unwrap();
        if handoff.is_some() {
            let start = Instant::now();
            let copy = Command::new("cat")
                .current_dir(&dir.0)
                .arg(file)
                .output()
                .unwrap();
            assert_eq!(copy.status.code(), Some(0));
            assert!(copy.stderr.is_empty());
            assert_eq!(&copy.stdout, bytes);
            relay(name, &copy.stdout);
            let line = json!({"log":"ADR-VER-04","gate":"GATE-SURF-01","bead":"BD-037",
                "run_id":run_id,"step":name,"command":format!("cat {file}"),"exit_code":0,
                "duration_ms":u64::try_from(start.elapsed().as_millis()).unwrap(),
                "envelope_digest":digest(&copy.stdout),"refusal_codes":[],"next_actions":[]})
            .to_string();
            assert_eq!(fwaste_verify::e2e::check_steps(&line, &run_id).unwrap(), 1);
            println!("{line}");
        }
    }
    let pin = digest(&catalog_bytes);
    let step = |name: &str, cut: &str, args: &[&str], exit: i32, refusal: &str| {
        let argv = Files::argv("catalog", &pin, cut, args);
        let start = Instant::now();
        let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
            .current_dir(&dir.0)
            .args(&argv)
            .env_remove("FWASTE_E2E_SOURCE_FILES")
            .output()
            .unwrap();
        assert!(out.stderr.is_empty(), "{name}: unexpected diagnostics");
        let words: Vec<_> = argv.iter().map(String::as_str).collect();
        let (code, env, _, _) =
            cli_step::checked("GATE-SURF-01", "BD-037", name, &words, &run_id, start, &out);
        let mut canonical = env.to_canonical_bytes().unwrap();
        canonical.push(b'\n');
        assert_eq!(out.stdout, canonical);
        assert_eq!(code, exit, "{name}: {env:?}");
        assert_eq!(i32::from(env.exit.code()), exit);
        assert_eq!(env.world, fwaste_wire::envelope::World::Replay);
        assert_eq!(env.as_of, cut);
        let codes: Vec<_> = env.refusals.iter().map(|r| r.code.as_str()).collect();
        assert_eq!(
            codes,
            if refusal.is_empty() {
                vec![]
            } else {
                vec![refusal]
            }
        );
        if let Some(report) = &env.result {
            assert!(fwaste_wire::claimcheck::check_result(report).is_empty());
            if args.contains(&"--plan") {
                assert_eq!(report["plan"]["pin"], pin);
            } else {
                assert_eq!(report["catalog_digest"], pin);
                assert_eq!(report["rights_digest"], digest(&rights_bytes));
            }
        }
        relay(name, &out.stdout);
        env.result.unwrap_or(Value::Null)
    };
    let status = ["status", PUBLIC];
    let before = step(
        "before",
        "2026-01-02T11:59:59Z",
        &status,
        5,
        "FWASTE-REF-253",
    );
    assert!(before.is_null());
    let first = "2026-01-02T12:00:00Z";
    let at = step("at", first, &status, 0, "");
    assert_eq!(at["source"]["latest"], catalog["snapshots"][0]);
    let after = step("after", "2026-01-02T12:00:01Z", &status, 0, "");
    assert_eq!(after["source"], at["source"]);
    let outage = step(
        "outage",
        "2026-01-03T12:00:00Z",
        &status,
        5,
        "FWASTE-REF-256",
    );
    assert_eq!(outage["source"]["last_successful_known_from"], first);
    assert!(outage["source"]["latest"]["payload_sha256"].is_null());
    let quarantine = step(
        "quarantine",
        "2026-01-04T12:00:00Z",
        &["drift", PUBLIC],
        4,
        "FWASTE-REF-254",
    );
    assert_eq!(quarantine["source"]["last_successful_known_from"], first);
    assert_eq!(
        quarantine["source"]["changed"],
        json!(["valid_from", "status"])
    );
    let recovered = step(
        "recovered",
        "2026-01-05T12:00:00Z",
        &["drift", PUBLIC],
        0,
        "",
    );
    assert_eq!(
        recovered["source"]["changed"],
        json!(["valid_from", "parser_version", "status", "payload_sha256"])
    );
    assert_eq!(recovered["source"]["latest"]["parser_version"], "v2");
    let history = step("history", CUT, &["snapshots", PUBLIC], 0, "");
    assert_eq!(
        history["source"]["snapshots"],
        json!(&catalog["snapshots"].as_array().unwrap()[..5])
    );
    let sentinels = step("sentinels", CUT, &["sentinel"], 0, "");
    assert_eq!(sentinels["sources"].as_array().unwrap().len(), 2);
    assert_eq!(
        sentinels["sources"][1]["latest"]["status"],
        "valid_but_contradictory"
    );
    let backdate = ["snapshots", PUBLIC, "--valid-at", "2026-01-01"];
    let old_cut = "2026-01-05T12:00:00Z";
    assert!(step("valid-only", old_cut, &backdate, 5, "FWASTE-REF-253").is_null());
    let late = step(
        "released-backdate",
        "2026-01-06T12:00:00Z",
        &backdate,
        0,
        "",
    );
    assert_eq!(
        late["source"]["snapshots"],
        json!([catalog["snapshots"][4]])
    );
    let earlier = step(
        "earlier-release",
        old_cut,
        &["snapshots", PUBLIC, "--valid-at", "2026-01-05"],
        0,
        "",
    );
    assert_eq!(
        earlier["source"]["snapshots"],
        json!(&catalog["snapshots"].as_array().unwrap()[..4])
    );
    let stale = step(
        "stale",
        CUT,
        &["status", PUBLIC, "--max-age-days", "6"],
        4,
        "FWASTE-REF-231",
    );
    assert_eq!(stale["source"]["latest"], catalog["snapshots"][4]);
    let limit = step(
        "at-limit",
        CUT,
        &["status", PUBLIC, "--max-age-days", "7"],
        0,
        "",
    );
    assert_eq!(limit["source"]["latest"], stale["source"]["latest"]);
    let blocked = step(
        "isolated",
        CUT,
        &["rights", ISOLATED, "--use", "internal_t1_lane"],
        7,
        "FWASTE-REF-252",
    );
    assert!(blocked.is_null());
    let denied = step(
        "redistribution",
        CUT,
        &["rights", ISOLATED, "--use", "redistribute_derived_database"],
        7,
        "FWASTE-REF-250",
    );
    assert!(denied.is_null());
    let local = step("local", CUT, &["rights", ISOLATED], 0, "");
    assert_eq!(local["source"]["use"], "internal_t3_isolated_lane");
    assert_eq!(
        local["source"]["rights"]["attributions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let preview = ["rights", ISOLATED, "--plan"];
    let plan = step("checked-preview", CUT, &preview, 0, "");
    assert_eq!(plan["plan"]["ready"], true);
    assert_eq!(plan["plan"]["commit_supported"], false);
    fs::write(folder.join("rights.json"), b"{}").unwrap();
    let swapped = step("replaced", CUT, &status, 7, "FWASTE-REF-250");
    assert!(swapped.is_null());
    assert!(step("changed-preview", CUT, &preview, 7, "FWASTE-REF-250").is_null());
    fs::write(folder.join("rights.json"), &rights_bytes).unwrap();
    assert_eq!(step("reopened", CUT, &["rights", ISOLATED], 0, ""), local);
    assert_eq!(
        fs::read(folder.join("catalog.json")).unwrap(),
        catalog_bytes
    );
    assert_eq!(fs::read(folder.join("rights.json")).unwrap(), rights_bytes);
}

#[test]
fn independent_business_and_publication_cuts() {
    let dir = Files::new("cuts");
    let (mut catalog, rights) = expected();
    // A release backdated by the publisher must still wait for the actual retrieval.
    catalog["snapshots"][4]["retrieval_time"] = json!("2026-01-08T00:00:00Z");
    let pin = dir.save(&catalog, &rights);
    for publication in 1..=9 {
        let cut = format!("2026-01-{publication:02}T12:00:00Z");
        for business in 1..=9 {
            let valid = format!("2026-01-{business:02}");
            let env = dir.inspect(&pin, &cut, &["snapshots", PUBLIC, "--valid-at", &valid]);
            let expected: Vec<_> = [(2, 2), (3, 3), (4, 4), (5, 5), (8, 1)]
                .into_iter()
                .enumerate()
                .filter(|(_, (p, v))| *p <= publication && *v <= business)
                .map(|(i, _)| &catalog["snapshots"][i])
                .collect();
            if expected.is_empty() {
                assert_eq!(env.refusals[0].code, "FWASTE-REF-253");
                assert!(env.result.is_none());
            } else {
                let result = env.result.unwrap();
                assert_eq!(result["source"]["snapshots"], json!(expected));
                assert_eq!(result["as_known_at"], cut.as_str().min(CUT));
            }
        }
    }
}

#[test]
fn drift_covers_every_page_and_preserves_release_obligations() {
    let dir = Files::new("pages");
    let (mut catalog, mut rights) = expected();
    let first = catalog["snapshots"][0].clone();
    let mut pages = Vec::new();
    for (id, day, payload) in [(1, 2, 'a'), (2, 2, 'b'), (3, 3, 'c'), (4, 3, 'b')] {
        let mut page = first.clone();
        page["id"] = json!(format!("snap:{id:024x}"));
        page["known_from"] = json!(format!("2026-01-{day:02}T12:00:00Z"));
        page["payload_sha256"] = json!(payload.to_string().repeat(64));
        pages.push(page);
    }
    catalog["snapshots"] = json!(pages);
    let pin = dir.save(&catalog, &rights);
    let drift = dir.inspect(&pin, CUT, &["drift", PUBLIC]).result.unwrap();
    assert_eq!(drift["source"]["changed"], json!(["payload_sha256"]));
    assert_eq!(drift["source"]["previous"], json!(&pages[..2]));
    assert_eq!(drift["source"]["current"], json!(&pages[2..]));
    let other = "rights:epa.ghgrp_hh_tt@different";
    rights[other] = rights[fixture::PUBLIC_REF].clone();
    rights[other]["attributions"] = json!(["additional notice"]);
    catalog["snapshots"][2]["rights_ref"] = json!(other);
    catalog["rights_digest"] = json!(digest(&serde_json::to_vec(&rights).unwrap()));
    let pin = dir.save(&catalog, &rights);
    let mixed = dir.inspect(&pin, CUT, &["rights", PUBLIC]);
    assert_eq!(mixed.refusals[0].code, "FWASTE-REF-250");
    assert!(mixed.result.is_none());
}

#[test]
fn a_new_catalog_pin_cannot_turn_a_malformed_key_into_a_grant() {
    let dir = Files::new("release-key");
    let args = ["rights", PUBLIC];
    for invalid in [
        "rights:epa.ghgrp_hh_tt@",
        "rights:epa.ghgrp_hh_tt@ry2023@other",
        "rights:epa.ghgrp_hh_tt@ry2023 ",
        "rights:epa.lmop@ry2023",
    ] {
        let (mut catalog, mut rights) = expected();
        let policy = rights
            .as_object_mut()
            .unwrap()
            .remove(fixture::PUBLIC_REF)
            .unwrap();
        rights[invalid] = policy;
        for row in catalog["snapshots"].as_array_mut().unwrap() {
            if row["source"] == PUBLIC {
                row["rights_ref"] = json!(invalid);
            }
        }
        catalog["rights_digest"] = json!(digest(&serde_json::to_vec(&rights).unwrap()));
        let pin = dir.save(&catalog, &rights);
        let env = dir.inspect(&pin, CUT, &args);
        assert_eq!(env.exit.code(), 7);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-250");
        assert!(env.result.is_none());
    }
    let (catalog, rights) = expected();
    let restored = dir.save(&catalog, &rights);
    assert!(dir.inspect(&restored, CUT, &args).ok);
}

#[test]
fn immutable_cut_failures_never_suggest_repeating_the_failed_command() {
    let dir = Files::new("recovery");
    let (catalog, rights) = expected();
    let pin = dir.save(&catalog, &rights);
    let status = ["status", PUBLIC];
    for (cut, args, code, remedy) in [
        ("2026-01-02T11:59:59Z", &status[..], "253", "dated mirror"),
        ("2026-01-03T12:00:00Z", &status, "256", "fetch"),
        ("2026-01-04T12:00:00Z", &status, "254", "quarantined"),
        (
            CUT,
            &["status", PUBLIC, "--max-age-days", "6"],
            "231",
            "recent",
        ),
        (
            CUT,
            &[
                "rights",
                ISOLATED,
                "--use",
                "internal_t1_lane",
                "--max-age-days",
                "0",
            ],
            "252",
            "recent",
        ),
    ] {
        let reply = dir.inspect(&pin, cut, args);
        assert_eq!(reply.refusals[0].code, format!("FWASTE-REF-{code}"));
        assert_eq!(reply.next_actions, [reply.refusals[0].next.clone()]);
        assert!(reply.next_actions[0].argv.is_empty());
        assert!(reply.next_actions[0].why.contains(remedy));
    }
    let args = ["rights", ISOLATED, "--plan"];
    fs::write(dir.0.join("rights.json"), b"{}").unwrap();
    let broken = dir.inspect(&pin, CUT, &args);
    assert_eq!(broken.refusals[0].code, "FWASTE-REF-250");
    assert!(
        broken
            .next_actions
            .iter()
            .all(|a| a.argv.is_empty() && a.why.contains("Re-export"))
    );
    assert_eq!(dir.save(&catalog, &rights), pin);
    assert!(dir.inspect(&pin, CUT, &args).ok);
}

#[test]
fn a_new_pin_cannot_rewrite_the_terms_of_a_registered_release() {
    let dir = Files::new("grants");
    let (mut catalog, original) = expected();
    let local = "internal_t3_isolated_lane";
    let sharing = "redistribute_derived_database";
    let public = fixture::PUBLIC_REF;
    let isolated = fixture::ISOLATED_REF;
    for (reference, change) in [
        (public, json!({"licence":"unresolved"})),
        (public, json!({"licence":"invented"})),
        (public, json!({"licence":"commercial_restricted"})),
        (public, json!({"licence":"odbl"})),
        (
            public,
            json!({"permitted_uses":["internal_t1_lane","internal_t1_lane"]}),
        ),
        (public, json!({"open_geo_1_review_required":true})),
        (public, json!({"theme":"transportation"})),
        (public, json!({"release":"other-year"})),
        (isolated, json!({"tier":"T2"})),
        (isolated, json!({"attributions":[" "]})),
        (isolated, json!({"attributions":[]})),
        (isolated, json!({"attributions":["some other release"]})),
        (
            isolated,
            json!({"permitted_uses":[local,"commercial_internal",sharing]}),
        ),
        (
            isolated,
            json!({"t3_isolated_lane":false,"route":"standard_permissive",
                         "permitted_uses":["internal_t1_lane",local,"commercial_internal"]}),
        ),
    ] {
        let mut rights = original.clone();
        rights[reference]
            .as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        catalog["rights_digest"] = json!(digest(&serde_json::to_vec(&rights).unwrap()));
        let pin = dir.save(&catalog, &rights);
        for args in [
            &["rights", ISOLATED, "--use", sharing][..],
            &["status", PUBLIC],
            &["snapshots", PUBLIC],
            &["sentinel"],
            &["drift", PUBLIC],
            &["rights", ISOLATED, "--plan"],
        ] {
            let env = dir.inspect(&pin, CUT, args);
            assert_eq!(env.exit.code(), 7, "{change} {args:?}");
            assert_eq!(env.refusals[0].code, "FWASTE-REF-250");
            assert!(env.result.is_none() && !env.next_actions.is_empty());
        }
    }
    let (catalog, rights) = expected();
    let pin = dir.save(&catalog, &rights);
    assert!(dir.inspect(&pin, CUT, &["rights", ISOLATED, "--plan"]).ok);
    assert!(
        dir.inspect(&pin, CUT, &["rights", PUBLIC, "--use", sharing])
            .ok
    );
    assert!(dir.inspect(&pin, CUT, &["rights", ISOLATED]).ok);
}

#[test]
fn every_m0_release_keeps_its_own_route_and_uses_in_the_offline_reader() {
    use fwaste_core::rights::builtin_m0;
    use fwaste_wire::source::{USES, rights_source};

    let dir = Files::new("registry");
    let (fixture, terms) = expected();
    let mut tested = 0;
    for record in builtin_m0() {
        let key = &record.rights_ref;
        let source = rights_source(key).unwrap();
        let mut snapshot = fixture["snapshots"][0].clone();
        snapshot["rights_ref"] = json!(key);
        snapshot["source"] = json!(source);
        let mut catalog = fixture.clone();
        catalog["snapshots"] = json!([snapshot]);
        let save = |mut policy: Value| {
            policy["source"] = json!(source);
            let rights = json!({(key): policy});
            let mut c = catalog.clone();
            c["rights_digest"] = json!(digest(&serde_json::to_vec(&rights).unwrap()));
            dir.save(&c, &rights)
        };
        let projection = record.catalog_release(source);
        if matches!(
            source,
            "paid.eref" | "tenant.private_rates" | "unresolved.pending_review"
        ) {
            assert!(projection.is_err());
            // A repinned public grant cannot reclassify a withheld source.
            let pin = save(terms[fixture::PUBLIC_REF].clone());
            let env = dir.inspect(&pin, CUT, &["rights", source]);
            assert_eq!(env.refusals[0].code, "FWASTE-REF-250");
            assert!(env.result.is_none());
            continue;
        }
        let mut policy = serde_json::to_value(projection.unwrap()).unwrap();
        let pin = save(policy.clone());
        let isolated = source == ISOLATED;
        let open_road = matches!(source, "overture.transportation" | "ms.building_footprints");
        assert_eq!(policy["share_alike_odbl"], open_road);
        assert_eq!(policy["open_geo_1_review_required"], open_road);
        assert_eq!(policy["t3_isolated_lane"], isolated);
        assert_eq!(
            policy["route"],
            if open_road {
                "isolated_open_road_odbl"
            } else if isolated {
                "isolated_t3_lane"
            } else {
                "standard_permissive"
            }
        );
        for usage in USES {
            let env = dir.inspect(&pin, CUT, &["rights", source, "--use", usage]);
            if isolated && !matches!(usage, "internal_t3_isolated_lane" | "commercial_internal") {
                assert_eq!(env.exit.code(), 7);
                assert_eq!(
                    env.refusals[0].code,
                    if usage == "internal_t1_lane" {
                        "FWASTE-REF-252"
                    } else {
                        "FWASTE-REF-250"
                    }
                );
            } else {
                assert!(env.ok, "{source} {usage}");
                assert_eq!(env.result.unwrap()["source"]["rights"], policy);
            }
            tested += 1;
        }
        // Supply a coherent alternate route *and* a matching pin. Even
        // valid combinations of fields must match this release exactly.
        if open_road {
            policy["route"] = json!("standard_permissive");
            policy["share_alike_odbl"] = json!(false);
            policy["open_geo_1_review_required"] = json!(false);
            policy["licence"] = json!("cdla_permissive_2");
        } else {
            policy["release"] = json!("another-revision");
        }
        let env = dir.inspect(&save(policy), CUT, &["rights", source]);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-250");
    }
    assert_eq!(tested, 10 * USES.len());
}

#[test]
fn stale_tied_partial_and_invalid_inputs() {
    let dir = Files::new("invalid");
    let (mut catalog, mut rights) = expected();
    let pin = dir.save(&catalog, &rights);
    let status = ["status", PUBLIC];
    assert!(
        dir.inspect(&pin, CUT, &["status", PUBLIC, "--max-age-days", "7"])
            .ok
    );
    assert_eq!(
        dir.inspect(&pin, CUT, &["status", PUBLIC, "--max-age-days", "6"])
            .refusals[0]
            .code,
        "FWASTE-REF-231"
    );
    let invalid = dir.inspect("sha256:wrong", CUT, &status);
    assert_eq!(invalid.refusals[0].code, "FWASTE-REF-530");
    assert!(invalid.result.is_none());
    for bad in [["--max-age-days", "-1"], ["--valid-at", "2026-02-30"]] {
        assert_eq!(
            dir.inspect(&pin, CUT, &["status", PUBLIC, bad[0], bad[1]])
                .exit
                .code(),
            2
        );
    }
    let swapped = dir.0.join("rights.json");
    rights[fixture::ISOLATED_REF]["permitted_uses"] = json!(["external_export"]);
    fs::write(swapped, serde_json::to_vec(&rights).unwrap()).unwrap();
    for args in [
        &status[..],
        &["snapshots", PUBLIC],
        &["rights", ISOLATED],
        &["sentinel"],
        &["drift", PUBLIC],
    ] {
        let env = dir.inspect(&pin, CUT, args);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-250");
        assert!(env.result.is_none());
    }

    let (_, rights) = expected();
    catalog["snapshots"][3]["known_from"] = catalog["snapshots"][4]["known_from"].clone();
    catalog["snapshots"][3]["payload_sha256"] = Value::Null;
    for (state, code) in [
        ("semantic_change", "FWASTE-REF-257"),
        ("incomplete_export", "FWASTE-REF-256"),
    ] {
        catalog["snapshots"][3]["status"] = json!(state);
        let pin = dir.save(&catalog, &rights);
        let env = dir.inspect(&pin, CUT, &["sentinel"]);
        assert_eq!(env.refusals[0].code, code);
        assert_eq!(
            env.result.unwrap()["sources"][1]["last_successful_known_from"],
            "2026-01-02T12:00:00Z"
        );
    }
    catalog["snapshots"][3]["status"] = json!("admitted");
    catalog["snapshots"][3]["expired"] = json!(true);
    let pin = dir.save(&catalog, &rights);
    assert_eq!(
        dir.inspect(&pin, CUT, &status).refusals[0].code,
        "FWASTE-REF-511"
    );
    for (key, value) in [("format", json!("future")), ("extra", json!(true))] {
        let mut bad = catalog.clone();
        bad[key] = value;
        let pin = dir.save(&bad, &rights);
        assert_eq!(
            dir.inspect(&pin, CUT, &status).refusals[0].code,
            "FWASTE-REF-530"
        );
    }
    catalog["snapshots"][0]["rights_ref"] = json!(fixture::ISOLATED_REF);
    let pin = dir.save(&catalog, &rights);
    assert_eq!(
        dir.inspect(&pin, CUT, &status).refusals[0].code,
        "FWASTE-REF-250"
    );
}

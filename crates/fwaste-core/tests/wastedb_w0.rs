//! BD-050 & BD-055 / GATE-MAT-03 tests: W0 claim tables + `wastedb-ext` sidecar,
//! deterministic double-build parity, sidecar share <= 40%, ALL 6/6 negatives (basis swap,
//! authority-as-measured, price in pack, missing axis, JSON manifest, false friend), inseparable
//! `WasteMaterialBundle` binding (REF-513), exact `1.000` composition closure with `Other = 2.9%`
//! and no renormalization (REF-105), MRF paper-removal conservation oracle, Buswell & LFG unit
//! oracles, and proptest conservation over generated MRF capture fractions.

use fwaste_core::ratio::Ratio;
use fwaste_core::wastedb::{
    DryMethaneBalance, MAX_W0_SIDECAR_SHARE_BPS, QueryPurpose, WastedbQuery, WastedbRefusal,
    buswell_cellulose_ch4_l_per_g, compile_bundle_once, compile_bundle_twice,
    compile_packaged_twice, gas_yield_m3_per_mg_to_ft3_per_st, parse_exact_decimal_ratio,
};
use fwaste_wire::canonical::canonical_digest;
use proptest::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

#[path = "wastedb_w0/sidecar.rs"]
mod sidecar;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let base = Path::new(env!("CARGO_TARGET_TMPDIR"));
        fs::create_dir_all(base).expect("target temp directory");
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!("fwaste-wastedb-{tag}-{}-{n}", std::process::id()));
        fs::create_dir(&dir).expect("create fresh temp dir");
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

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn w0_paths() -> (PathBuf, PathBuf) {
    let root = repo_root();
    (
        root.join("wastedb/packs/waste-v1"),
        root.join("wastedb/sidecar/wastedb-ext.json"),
    )
}

const PACKS: (&str, &str) = ("GATE-MAT-01", "BD-050");
const CLOSURE: (&str, &str) = ("GATE-MAT-03", "BD-055");

fn record(
    (gate, bead): (&str, &str),
    step: &str,
    started: Instant,
    result: Result<Value, &WastedbRefusal>,
) {
    let elapsed = started.elapsed().as_millis();
    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into());
    let (exit, codes, actions, evidence) = match result {
        Ok(value) => (0, vec![], vec![], value),
        Err(r) => {
            r.next().check().expect("a refusal names the next action");
            (
                r.exit().code(),
                vec![r.code_str()],
                vec![r.next()],
                json!(r.to_wire()),
            )
        }
    };
    let line = json!({
        "log": "ADR-VER-04",
        "gate": gate,
        "bead": bead,
        "run_id": run_id,
        "step": step,
        "command": "cargo test -j 1 --locked -p fwaste-core --test wastedb_w0 -- --nocapture --test-threads 1",
        "exit_code": exit,
        "envelope_digest": canonical_digest(&evidence).unwrap(),
        "evidence": evidence,
        "duration_ms": elapsed,
        "refusal_codes": codes,
        "next_actions": actions,
    });
    // Libtest can print "test NAME ... " without a line break.
    println!("\n{line}");
}

#[test]
fn bd_050_w0_packs_compile_digest_equal_twice_and_sidecar_under_40_percent() {
    let started = Instant::now();
    let (packs, sidecar) = w0_paths();
    let bundle =
        compile_bundle_twice(&packs, &sidecar).expect("W0 packs must compile digest-equal twice");

    assert_eq!(
        bundle.pack_files.len(),
        5,
        "all 5 W0 pack families must be present"
    );
    assert!(bundle.bundle_digest.starts_with("sha256:"));
    assert!(bundle.pack_root_digest.starts_with("sha256:"));
    assert!(bundle.sidecar_root_digest.starts_with("sha256:"));
    assert!(
        bundle.sidecar_share_bps <= MAX_W0_SIDECAR_SHARE_BPS,
        "sidecar share {} bps exceeds 4000 bps (40%) cap",
        bundle.sidecar_share_bps
    );
    assert!(
        u128::from(bundle.total_sidecar_items) * 10_000
            <= u128::from(bundle.total_claims) * u128::from(MAX_W0_SIDECAR_SHARE_BPS),
        "check the cap before truncation to whole basis points"
    );

    // Verify every MSW 2018 member closes to exact 1 with Other = 2.9% (29/1000).
    let other_claim = bundle
        .claims
        .get("msw2018.other.frac")
        .expect("Other 2.9% present");
    assert_eq!(
        parse_exact_decimal_ratio(&other_claim.value).unwrap(),
        Ratio::new(29, 1000).unwrap()
    );

    // Positive queries across all W0 families work with bound sidecar entries.
    let mut axes = BTreeMap::new();
    axes.insert("volume_state".into(), "loose".into());
    let ans = bundle
        .query(&WastedbQuery {
            material_id: "msw_mixed".into(),
            property: "bulk_density_loose".into(),
            requested_basis: "as_received_wet".into(),
            required_axes: axes,
            purpose: QueryPurpose::PhysicalMeasurement,
            indispensable_sidecar_kind: Some("us_source_literal".into()),
            require_validated: false,
            bulk_or_in_place_density_query: true,
        })
        .expect("bulk_density_loose query with sidecar literal succeeds");
    assert_eq!(ans.claim.value, "133.5");
    assert_eq!(ans.sidecar_entries.len(), 1);
    assert_eq!(ans.sidecar_entries[0].payload["literal"], "225 lb/cy");

    // Market index link returns opaque publisher:series id with zero price.
    let mut mkt_axes = BTreeMap::new();
    mkt_axes.insert("publisher".into(), "bls-ppi".into());
    let mkt = bundle
        .query(&WastedbQuery {
            material_id: "aluminum_scrap".into(),
            property: "market_index_link".into(),
            requested_basis: "index_opaque".into(),
            required_axes: mkt_axes,
            purpose: QueryPurpose::PhysicalMeasurement,
            indispensable_sidecar_kind: Some("market_index_link".into()),
            require_validated: false,
            bulk_or_in_place_density_query: false,
        })
        .expect("market_index_link query succeeds");
    assert_eq!(
        mkt.sidecar_entries[0].payload["opaque_id"],
        "bls-ppi:WPU102302"
    );

    record(
        PACKS,
        "compile_w0_twice_and_sidecar_share",
        started,
        Ok(json!({
            "pack_files": bundle.pack_files,
            "pack_root_digest": bundle.pack_root_digest,
            "sidecar_root_digest": bundle.sidecar_root_digest,
            "bundle_digest": bundle.bundle_digest,
            "total_claims": bundle.total_claims,
            "total_sidecar_items": bundle.total_sidecar_items,
            "sidecar_share_bps": bundle.sidecar_share_bps,
            "loose_density": ans.claim.value,
            "us_literal": ans.sidecar_entries[0].payload["literal"],
            "market_link": mkt.sidecar_entries[0].payload["opaque_id"],
        })),
    );
}

#[test]
fn bd_050_all_six_negatives_refused_with_exact_codes_and_next_actions() {
    let (packs, sidecar) = w0_paths();
    let bundle = compile_bundle_twice(&packs, &sidecar).unwrap();

    // Negative 1: Basis swap (moisture dry vs wet, and BMP per VS vs per dry mass) -> FWASTE-REF-103 (exit 3)
    let mut axes1 = BTreeMap::new();
    axes1.insert("moisture_basis_known".into(), "true".into());
    let started = Instant::now();
    let e1 = bundle
        .query(&WastedbQuery {
            material_id: "msw_paper".into(),
            property: "moisture_content_dry_basis".into(),
            requested_basis: "dry_mass".into(),
            required_axes: axes1,
            purpose: QueryPurpose::PhysicalMeasurement,
            indispensable_sidecar_kind: None,
            require_validated: false,
            bulk_or_in_place_density_query: false,
        })
        .expect_err("moisture basis swap must be refused");
    assert_eq!(e1.code_str(), "FWASTE-REF-103");
    assert_eq!(e1.exit().code(), 3);
    record(PACKS, "basis_swap", started, Err(&e1));

    // Negative 2: Authority-as-measured -> FWASTE-REF-200 (exit 3, next `fwaste lfg authority --purpose`)
    let tmp_auth = TempDir::new("neg-auth");
    let auth_packs = tmp_auth.path().join("packs");
    fs::create_dir_all(&auth_packs).unwrap();
    fs::write(
        auth_packs.join("authority.tsv"),
        "claim_id\tmaterial_id\tfamily\tproperty\tbasis\taxis\tvalue\tunit\tuncertainty_low\tuncertainty_high\tevidence_class\tlicence_tier\tsource_ref\n\
         auth.landgem.k\tlandgem_conv\tauthority_parameter_set\tfod_k\tauthority_convention\tauthority_class=caa_nsps;year_basis=Julian365_25\t5.703856e-6\t1/h\t5.703856e-6\t5.703856e-6\tEstimated\tT-OPEN\t40CFR60-WWW\n",
    )
    .unwrap();
    let auth_sidecar = tmp_auth.path().join("sidecar.json");
    fs::write(
        &auth_sidecar,
        r#"{"schema_version":"wastedb-ext-v1","evaluator_version":"fwaste-wastedb-v1","closure_groups":[],"entries":[]}"#,
    )
    .unwrap();
    let auth_bundle = compile_bundle_once(&auth_packs, &auth_sidecar).unwrap();
    let mut auth_axes = BTreeMap::new();
    auth_axes.insert("authority_class".into(), "caa_nsps".into());
    let started = Instant::now();
    let e2 = auth_bundle
        .query(&WastedbQuery {
            material_id: "landgem_conv".into(),
            property: "fod_k".into(),
            requested_basis: "authority_convention".into(),
            required_axes: auth_axes.clone(),
            purpose: QueryPurpose::PhysicalMeasurement,
            indispensable_sidecar_kind: None,
            require_validated: false,
            bulk_or_in_place_density_query: false,
        })
        .expect_err("authority parameter queried as measurement must refuse with REF-200");
    assert_eq!(e2.code_str(), "FWASTE-REF-200");
    assert_eq!(e2.exit().code(), 3);
    assert_eq!(
        e2.next().argv,
        vec!["fwaste", "lfg", "authority", "--purpose"]
    );
    record(PACKS, "authority_as_measurement", started, Err(&e2));
    // Same claim succeeds when explicitly queried with RegulatoryPurpose!
    auth_bundle
        .query(&WastedbQuery {
            material_id: "landgem_conv".into(),
            property: "fod_k".into(),
            requested_basis: "authority_convention".into(),
            required_axes: auth_axes,
            purpose: QueryPurpose::RegulatoryPurpose,
            indispensable_sidecar_kind: None,
            require_validated: false,
            bulk_or_in_place_density_query: false,
        })
        .expect("authority parameter answers RegulatoryPurpose query");

    // Negative 3: Price inside a pack -> FWASTE-REF-203 (exit 3)
    let tmp_price = TempDir::new("neg-price");
    let price_packs = tmp_price.path().join("packs");
    fs::create_dir_all(&price_packs).unwrap();
    fs::write(
        price_packs.join("bad_price.tsv"),
        "claim_id\tmaterial_id\tfamily\tproperty\tbasis\taxis\tvalue\tunit\tuncertainty_low\tuncertainty_high\tevidence_class\tlicence_tier\tsource_ref\n\
         bad.price\tocc_11\tmarkets\tspot_price\tas_received\tregion=US\t110.0\tUSD/Mg\t90.0\t130.0\tEstimated\tT-OPEN\tBadFixture\n",
    )
    .unwrap();
    let started = Instant::now();
    let e3 = compile_bundle_once(&price_packs, &auth_sidecar)
        .expect_err("price in pack must refuse with REF-203");
    assert_eq!(e3.code_str(), "FWASTE-REF-203");
    assert_eq!(e3.exit().code(), 3);
    record(PACKS, "price_in_pack", started, Err(&e3));

    // Negative 4: Missing required axis -> FWASTE-REF-100 (exit 3)
    let started = Instant::now();
    let e4 = bundle
        .query(&WastedbQuery {
            material_id: "msw_mixed".into(),
            property: "bulk_density_loose".into(),
            requested_basis: "as_received_wet".into(),
            required_axes: BTreeMap::new(),
            purpose: QueryPurpose::PhysicalMeasurement,
            indispensable_sidecar_kind: None,
            require_validated: false,
            bulk_or_in_place_density_query: true,
        })
        .expect_err("missing volume_state axis must refuse with REF-100");
    assert_eq!(e4.code_str(), "FWASTE-REF-100");
    assert_eq!(e4.exit().code(), 3);
    record(PACKS, "missing_axis", started, Err(&e4));

    // Negative 5: JSON manifest inside packs directory -> FWASTE-REF-205 (exit 8)
    let tmp_json = TempDir::new("neg-json");
    let json_packs = tmp_json.path().join("packs");
    fs::create_dir_all(&json_packs).unwrap();
    fs::write(json_packs.join("manifest.json"), r#"{"claims":[]}"#).unwrap();
    let started = Instant::now();
    let e5 = compile_bundle_once(&json_packs, &auth_sidecar)
        .expect_err("JSON manifest inside packs must refuse with REF-205");
    assert_eq!(e5.code_str(), "FWASTE-REF-205");
    assert_eq!(e5.exit().code(), 8);
    assert_eq!(e5.next().argv, vec!["fwaste", "wastedb", "parity"]);
    assert!(e5.cause.contains("manifest.json"));
    assert!(!e5.cause.contains(json_packs.to_str().unwrap()));
    record(PACKS, "json_manifest", started, Err(&e5));

    // Negative 6: False friend (Al solid density 2,700 kg/m³ as bulk/in-place) -> FWASTE-REF-212 (exit 3)
    let mut ff_axes = BTreeMap::new();
    ff_axes.insert("volume_state".into(), "loose".into());
    let started = Instant::now();
    let e6 = bundle
        .query(&WastedbQuery {
            material_id: "aluminum_solid".into(),
            property: "bulk_density_loose".into(),
            requested_basis: "as_received_wet".into(),
            required_axes: ff_axes,
            purpose: QueryPurpose::PhysicalMeasurement,
            indispensable_sidecar_kind: None,
            require_validated: false,
            bulk_or_in_place_density_query: true,
        })
        .expect_err(
            "Al 2700 kg/m3 solid density must be refused for bulk query (G-FALSE-FRIEND-W)",
        );
    assert_eq!(e6.code_str(), "FWASTE-REF-212");
    assert_eq!(e6.exit().code(), 3);
    record(PACKS, "solid_as_bulk", started, Err(&e6));

    // Also confirm INV-MAT-2 (`Estimated` ceiling): demanding Validated refuses with FWASTE-REF-201.
    let mut v_axes = BTreeMap::new();
    v_axes.insert("volume_state".into(), "loose".into());
    let started = Instant::now();
    let ev = bundle
        .query(&WastedbQuery {
            material_id: "msw_mixed".into(),
            property: "bulk_density_loose".into(),
            requested_basis: "as_received_wet".into(),
            required_axes: v_axes,
            purpose: QueryPurpose::PhysicalMeasurement,
            indispensable_sidecar_kind: None,
            require_validated: true,
            bulk_or_in_place_density_query: true,
        })
        .expect_err("Estimated ceiling refuses require_validated=true");
    assert_eq!(ev.code_str(), "FWASTE-REF-201");
    assert_eq!(ev.exit().code(), 3);
    record(PACKS, "estimated_ceiling", started, Err(&ev));
}

#[test]
fn bd_055_gate_mat_03_bundle_binding_closure_no_renorm_and_mrf_paper_removal() {
    let (packs, sidecar) = w0_paths();
    let bundle = compile_bundle_twice(&packs, &sidecar).unwrap();

    // 1. WasteMaterialBundle binding mismatch -> FWASTE-REF-513 (exit 8, next `fwaste wastedb bundle check`)
    let started = Instant::now();
    let e_bind = bundle
        .verify_binding(
            "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            &bundle.sidecar_root_digest,
        )
        .expect_err("mismatched bundle digest must raise REF-513");
    assert_eq!(e_bind.code_str(), "FWASTE-REF-513");
    assert_eq!(e_bind.exit().code(), 8);
    assert_eq!(
        e_bind.next().argv,
        vec!["fwaste", "wastedb", "bundle", "check"]
    );
    record(CLOSURE, "binding_mismatch", started, Err(&e_bind));

    // 2. Indispensable sidecar field missing -> FWASTE-REF-513 (never defaults!)
    let mut axes = BTreeMap::new();
    axes.insert("volume_state".into(), "cart".into());
    let started = Instant::now();
    let e_indisp = bundle
        .query(&WastedbQuery {
            material_id: "msw_mixed".into(),
            property: "bulk_density_cart".into(),
            requested_basis: "as_received_wet".into(),
            required_axes: axes,
            purpose: QueryPurpose::PhysicalMeasurement,
            indispensable_sidecar_kind: Some("us_source_literal".into()),
            require_validated: false,
            bulk_or_in_place_density_query: true,
        })
        .expect_err("missing indispensable sidecar field must raise REF-513");
    assert_eq!(e_indisp.code_str(), "FWASTE-REF-513");
    assert_eq!(e_indisp.exit().code(), 8);
    record(CLOSURE, "missing_sidecar_field", started, Err(&e_indisp));

    // 3. Unclosed composition (rev 1 97.1% omitting Other) refused with FWASTE-REF-105!
    let tmp_unclosed = TempDir::new("unclosed-971");
    let u_packs = tmp_unclosed.path().join("packs");
    fs::create_dir_all(&u_packs).unwrap();
    fs::copy(
        packs.join("msw_composition_2018.tsv"),
        u_packs.join("msw_composition_2018.tsv"),
    )
    .unwrap();
    let u_sidecar = tmp_unclosed.path().join("sidecar.json");
    fs::write(
        &u_sidecar,
        r#"{
          "schema_version":"wastedb-ext-v1",
          "evaluator_version":"fwaste-wastedb-v1",
          "closure_groups":[{
            "group_id":"bad_971",
            "basis":"as_generated_wet",
            "other_member_claim_id":"msw2018.paper.frac",
            "allow_renormalization":false,
            "member_claim_ids":[
              "msw2018.paper.frac","msw2018.food.frac","msw2018.plastics.frac",
              "msw2018.yard.frac","msw2018.rlt.frac","msw2018.metals.frac",
              "msw2018.wood.frac","msw2018.glass.frac"
            ]
          }],
          "entries":[]
        }"#,
    )
    .unwrap();
    let started = Instant::now();
    let e_unclosed = compile_bundle_once(&u_packs, &u_sidecar)
        .expect_err("97.1% composition without Other must refuse with REF-105");
    assert_eq!(e_unclosed.code_str(), "FWASTE-REF-105");
    assert_eq!(e_unclosed.exit().code(), 3);
    record(CLOSURE, "unclosed_composition", started, Err(&e_unclosed));

    // 4. GATE-MAT-03: MRF removes 60% of paper from 10,000 kg MSW.
    let started = Instant::now();
    let mrf = bundle
        .mrf_remove_paper_oracle(10_000, Ratio::new(3, 5).unwrap())
        .expect("MRF paper removal succeeds");
    // 10,000 * 0.231 * 0.6 = 1,386 kg recovered paper; 8,614 kg residual!
    assert_eq!(mrf.recovered_paper_kg, Ratio::int(1_386).unwrap());
    assert_eq!(mrf.residual_total_kg, Ratio::int(8_614).unwrap());
    assert_eq!(
        mrf.recovered_paper_kg
            .checked_add(mrf.residual_total_kg)
            .unwrap(),
        mrf.input_mass_kg
    );
    // Paper share drops from 23.1% to 924 / 8614 (~10.73%), Other stays conserved (290 kg -> 290/8614 ~ 3.37%).
    assert_eq!(mrf.residual_masses["msw_other"], Ratio::int(290).unwrap());
    assert_eq!(
        mrf.residual_fractions["msw_paper"],
        Ratio::new(924, 8614).unwrap()
    );
    assert!(
        (mrf.residual_dry_bmp_m3_per_mg - mrf.upstream_dry_bmp_m3_per_mg).abs() > 1.0,
        "removing high-BMP paper must shift downstream dry BMP: upstream={} residual={}",
        mrf.upstream_dry_bmp_m3_per_mg,
        mrf.residual_dry_bmp_m3_per_mg
    );

    // Recompute from dry mass and CH4 litres, independent of the implementation's summation order.
    assert!((mrf.upstream_dry_bmp_m3_per_mg - 789_450.0 / 7_502.1).abs() < 1e-10);
    assert!((mrf.residual_dry_bmp_m3_per_mg - 564_918.0 / 6_254.7).abs() < 1e-10);
    for (balance, tenths_kg, litres, shown) in [
        (mrf.upstream_dry_balance, 75_021, 789_450, "105.2305"),
        (mrf.residual_dry_balance, 62_547, 564_918, "90.3190"),
    ] {
        assert_eq!(balance.dry_mass_kg, Ratio::new(tenths_kg, 10).unwrap());
        assert_eq!(balance.methane_potential_l, Ratio::int(litres).unwrap());
        assert_eq!(
            balance.bmp_m3_per_mg,
            Ratio::new(10 * litres, tenths_kg).unwrap()
        );
        assert_eq!(balance.display_bmp().unwrap().to_string(), shown);
    }
    assert_eq!(mrf.inputs.len(), 9);
    let components: Vec<_> = mrf
        .inputs
        .iter()
        .map(|(key, claim)| {
            json!({
                "material_id": key,
                "fraction_claim_id": claim.fraction_claim_id,
                "moisture_claim_id": claim.moisture_claim_id,
                "bmp_claim_id": claim.bmp_claim_id,
                "input_kg": mrf.upstream_masses[key].to_string(),
                "residual_kg": mrf.residual_masses[key].to_string(),
            })
        })
        .collect();
    record(
        CLOSURE,
        "gate_mat_03_closure_and_mrf_conservation",
        started,
        Ok(json!({
            "bundle_digest": bundle.bundle_digest,
            "input_mass_kg": mrf.input_mass_kg.to_string(),
            "recovered_paper_kg": mrf.recovered_paper_kg.to_string(),
            "residual_total_kg": mrf.residual_total_kg.to_string(),
            "upstream_dry_balance": mrf.upstream_dry_balance,
            "residual_dry_balance": mrf.residual_dry_balance,
            "bmp_rounding": DryMethaneBalance::ROUNDING,
            "upstream_dry_bmp_m3_per_mg": mrf.upstream_dry_balance.display_bmp().unwrap(),
            "residual_dry_bmp_m3_per_mg": mrf.residual_dry_balance.display_bmp().unwrap(),
            "components": components,
        })),
    );

    // 5. First oracles (§47.4): Buswell cellulose and LFG gas yield unit conversion.
    let buswell = buswell_cellulose_ch4_l_per_g();
    assert!(
        (buswell - 0.4147).abs() < 0.0002,
        "Buswell cellulose oracle expected ~0.4147 L CH4/g, got {buswell}"
    );
    let ft3_st = gas_yield_m3_per_mg_to_ft3_per_st(100.0);
    assert!(
        (ft3_st - 3_203.69).abs() < 0.02,
        "100 m3/Mg expected ~3203.69 ft3/st, got {ft3_st}"
    );
}

#[test]
fn a_grade_keeps_its_limits_on_the_same_material_as_its_density() {
    let (packs, sidecar) = w0_paths();
    let bundle = compile_bundle_twice(&packs, &sidecar).unwrap();
    for (property, basis, axis, value) in [
        (
            "bulk_density_baled",
            "as_received_wet",
            "volume_state",
            "baled",
        ),
        (
            "moisture_content_wet_basis",
            "wet_mass",
            "moisture_basis_known",
            "true",
        ),
        (
            "prohibitives_max_mass_fraction",
            "as_received_wet",
            "limit",
            "max",
        ),
    ] {
        let limit = property == "prohibitives_max_mass_fraction";
        let answer = bundle
            .query(&WastedbQuery {
                material_id: "srpn_56".into(),
                property: property.into(),
                requested_basis: basis.into(),
                required_axes: BTreeMap::from([
                    ("grade".into(), "SRPN-56".into()),
                    (axis.into(), value.into()),
                ]),
                purpose: QueryPurpose::PhysicalMeasurement,
                indispensable_sidecar_kind: limit.then(|| "categorical".into()),
                require_validated: false,
                bulk_or_in_place_density_query: property == "bulk_density_baled",
            })
            .unwrap();
        if limit {
            assert_eq!(answer.claim.value, "0.020");
            assert_eq!(
                answer.sidecar_entries[0].payload["sortable_class"],
                "fiber_srpn"
            );
        }
    }

    // Exercise the cross-row check independently of the categorical sidecar.
    let mut ext: Value = serde_json::from_slice(&fs::read(sidecar).unwrap()).unwrap();
    ext["entries"] = json!([]);
    ext["closure_groups"] = json!([]);
    let bytes = serde_json::to_vec(&ext).unwrap();
    for (file, from, to, code) in [
        (
            "paper_occ_grades.tsv",
            "prohibitives\tsrpn_56\t",
            "prohibitives\tsrpn56\t",
            513,
        ),
        ("paper_occ_grades.tsv", ";grade=SRPN-56", "", 100),
        (
            "ferrous_grades.tsv",
            "grade=ReMA-200",
            "grade=ReMA-201",
            513,
        ),
        ("ferrous_grades.tsv", "\thms_1\t", "\thms_2\t", 513),
    ] {
        let text = fs::read_to_string(packs.join(file)).unwrap();
        compile_packaged_twice(&[(file, &text)], &bytes).unwrap();
        let changed = text.replacen(from, to, 1);
        assert_ne!(changed, text);
        let err = compile_packaged_twice(&[(file, &changed)], &bytes).unwrap_err();
        assert_eq!(err.code, code, "{from:?} to {to:?}");
        assert!(err.cause.contains("grade"));
    }
}

const COMPOSITION_PACK: &str = "msw_composition_2018.tsv";

fn composition_inputs() -> (String, Value) {
    let (packs, sidecar) = w0_paths();
    let text = fs::read_to_string(packs.join(COMPOSITION_PACK)).unwrap();
    // Isolate the real composition pack with its closure group. The other
    // four families' literal and market-link entries have no targets here.
    let mut ext: Value = serde_json::from_slice(&fs::read(sidecar).unwrap()).unwrap();
    ext["entries"] = json!([]);
    (text, ext)
}

#[test]
fn recovery_uses_only_estimates_applicable_to_the_whole_mixture() {
    let (table, ext) = composition_inputs();
    let sidecar = serde_json::to_vec(&ext).unwrap();
    let balance = |text: &str| {
        compile_packaged_twice(&[(COMPOSITION_PACK, text)], &sidecar)
            .unwrap()
            .mrf_remove_paper_oracle(10_000, Ratio::new(3, 5).unwrap())
    };
    let base = balance(&table).unwrap();
    for id in ["msw2018.food.moist", "msw2018.paper.bmp"] {
        let row = table.lines().find(|line| line.starts_with(id)).unwrap();
        let original = row.split('\t').nth(5).unwrap();
        let with_condition = |condition: &str| {
            let edited = row.replacen(original, &format!("{condition};{original}"), 1);
            table.replacen(row, &edited, 1)
        };
        for condition in ["year=2018", "region=US", "region = US ; year = 2018"] {
            let same = balance(&with_condition(condition)).unwrap();
            assert_eq!(same.upstream_dry_balance, base.upstream_dry_balance);
            assert_eq!(same.residual_dry_balance, base.residual_dry_balance);
        }
        for condition in ["year=2019", "region=CA", "state=CA", "season=winter"] {
            let err = balance(&with_condition(condition)).unwrap_err();
            assert_eq!(err.code, 204);
            assert!(err.cause.contains(id) && err.cause.contains(condition));
        }
    }
}

#[test]
fn an_exact_total_does_not_make_incompatible_fractions_one_composition() {
    let (table, ext) = composition_inputs();
    let sidecar = serde_json::to_vec(&ext).unwrap();
    let compile = |data: &str| compile_packaged_twice(&[(COMPOSITION_PACK, data)], &sidecar);
    let base = compile(&table).unwrap();
    let capture = Ratio::new(3, 5).unwrap();
    let original = base.mrf_remove_paper_oracle(10_000, capture).unwrap();
    let id = "msw2018.other.frac";
    let row = table.lines().find(|s| s.starts_with(id)).unwrap();
    let edit = |index: usize, value| {
        let mut fields: Vec<_> = row.split('\t').collect();
        assert_ne!(fields[index], value);
        fields[index] = value;
        table.replacen(row, &fields.join("\t"), 1)
    };
    let reordered = compile(&edit(5, "region = US ; year = 2018")).unwrap();
    let balance = reordered.mrf_remove_paper_oracle(10_000, capture).unwrap();
    assert_ne!(reordered.bundle_digest, base.bundle_digest);
    assert_eq!(balance.upstream_masses, original.upstream_masses);
    assert_eq!(balance.residual_masses, original.residual_masses);
    assert_eq!(balance.upstream_dry_balance, original.upstream_dry_balance);
    assert_eq!(balance.residual_dry_balance, original.residual_dry_balance);
    for (material, inputs) in &original.inputs {
        let selected = &balance.inputs[material];
        assert_eq!(selected.fraction_claim_id, inputs.fraction_claim_id);
        assert_eq!(selected.moisture_claim_id, inputs.moisture_claim_id);
        assert_eq!(selected.bmp_claim_id, inputs.bmp_claim_id);
    }

    for (column, value, code) in [
        (2, "authority_parameter_set", 200),
        (2, "bulk_density", 204),
        (3, "moisture_content_wet_basis", 105),
        (5, "year=2018", 100),
        (5, "region=US", 100),
        (5, "year=2019;region=US", 204),
        (5, "year=2018;region=CA", 204),
        (5, "year=2018;region=US;state=CA", 204),
        (5, "year=2018;region=US;season=fall", 204),
        (5, "year=2018;region=US;authority_class=rule", 200),
        (7, "kg/m3", 204),
    ] {
        let error = compile(&edit(column, value)).unwrap_err();
        assert_eq!(error.code, code, "{value}");
        assert!(error.cause.contains(id), "{error}");
    }

    // An in-memory bundle may change after compilation.
    let mut narrowed = base;
    let other = narrowed.claims.get_mut(id).unwrap();
    other.axis.push_str(";state=CA");
    let error = narrowed
        .mrf_remove_paper_oracle(10_000, capture)
        .unwrap_err();
    assert_eq!(error.code, 204);
    assert!(error.cause.contains(id));
}

#[test]
fn w0_checks_component_domains_and_the_binding_to_other_even_when_the_sum_is_one() {
    let (text, ext) = composition_inputs();
    let compile = |data: &str, sc: &Value| {
        compile_packaged_twice(
            &[(COMPOSITION_PACK, data)],
            &serde_json::to_vec(sc).unwrap(),
        )
    };
    let capture = Ratio::new(3, 5).unwrap();
    let base = compile(&text, &ext).unwrap();
    let source = base.mrf_remove_paper_oracle(10_000, capture).unwrap();

    let mut redirected = ext.clone();
    redirected["closure_groups"][0]["other_member_claim_id"] = json!("msw2018.paper.frac");
    assert_eq!(compile(&text, &redirected).unwrap_err().code, 105);
    let mut duplicate = ext.clone();
    duplicate["closure_groups"]
        .as_array_mut()
        .unwrap()
        .push(ext["closure_groups"][0].clone());
    assert_eq!(compile(&text, &duplicate).unwrap_err().code, 513);
    // The eight remaining members can still add to one if all the glass
    // is reassigned to food. This is a different physical mixture.
    let mut no_glass = ext.clone();
    no_glass["closure_groups"][0]["member_claim_ids"]
        .as_array_mut()
        .unwrap()
        .retain(|cid| cid != "msw2018.glass.frac");
    let redistributed = text.replacen(
        "0.216\tkg/kg\t0.195\t0.237",
        "0.258\tkg/kg\t0.195\t0.260",
        1,
    );
    assert_ne!(text, redistributed);
    let missing = compile(&redistributed, &no_glass).unwrap_err();
    assert_eq!(missing.code, 105);
    assert!(missing.cause.contains("nine materials"));
    let substitute = text.replace("\tmsw_glass\t", "\tmsw_unknown\t");
    assert_ne!(text, substitute);
    assert_eq!(compile(&substitute, &ext).unwrap_err().code, 105);
    let shifted = text
        .replacen("\t0.231\t", "\t0.230\t", 1)
        .replacen("\t0.029\t", "\t0.030\t", 1);
    assert!(shifted.contains("\t0.230\t") && shifted.contains("\t0.030\t"));
    let error = compile(&shifted, &ext).unwrap_err();
    assert_eq!(error.code, 105);
    assert!(error.cause.contains("Other"));

    // Keep each interval ordered so the oracle has to check the physical domain.
    // Inversions that round to equality are tested separately at both boundaries.
    for (old, new) in [
        ("0.100\tkg/kg\t0.060\t0.160", "1.10\tkg/kg\t1.01\t1.20"),
        ("0.100\tkg/kg\t0.060\t0.160", "-0.1\tkg/kg\t-0.2\t0.1"),
        ("0.100\tkg/kg\t0.060\t0.160", "-1e-500\tkg/kg\t-0.1\t0.1"),
        (
            "0.100\tkg/kg\t0.060\t0.160",
            "1.000000000000000001\tkg/kg\t0.1\t1.1",
        ),
        ("0.231\tkg/kg\t0.215\t0.247", "0.231\tkg/kg\t-0.1\t0.247"),
        (
            "180.0\tm3_CH4/Mg\t130.0\t230.0",
            "180.0\tm3_CH4/Mg\t-1\t230",
        ),
        (
            "180.0\tm3_CH4/Mg\t130.0\t230.0",
            "-1.0\tm3_CH4/Mg\t-2.0\t0.0",
        ),
        (
            "180.0\tm3_CH4/Mg\t130.0\t230.0",
            "1e308\tm3_CH4/Mg\t1e308\t1e308",
        ),
    ] {
        let changed = text.replacen(old, new, 1);
        assert_ne!(changed, text);
        let pack = compile(&changed, &ext).unwrap();
        assert_ne!(base.bundle_digest, pack.bundle_digest);
        let error = pack.mrf_remove_paper_oracle(10_000, capture).unwrap_err();
        assert_eq!(error.code_str(), "FWASTE-REF-204", "{new}");
    }

    let scientific = text.replacen("\t0.100\tkg/kg\t", "\t1E-1\tkg/kg\t", 1);
    assert_ne!(text, scientific);
    let same = compile(&scientific, &ext)
        .unwrap()
        .mrf_remove_paper_oracle(10_000, capture)
        .unwrap();
    assert_eq!(
        same.upstream_dry_bmp_m3_per_mg,
        source.upstream_dry_bmp_m3_per_mg
    );
    assert_eq!(
        same.residual_dry_bmp_m3_per_mg,
        source.residual_dry_bmp_m3_per_mg
    );

    // A supported change to the paper yield must affect both answers,
    // in proportion to the paper dry mass that is actually present.
    let higher = text.replacen("\t180.0\tm3_CH4/Mg\t", "\t190.0\tm3_CH4/Mg\t", 1);
    let updated = compile(&higher, &ext)
        .unwrap()
        .mrf_remove_paper_oracle(10_000, capture)
        .unwrap();
    assert_eq!(updated.residual_masses, source.residual_masses);
    let delta_in = updated.upstream_dry_bmp_m3_per_mg - source.upstream_dry_bmp_m3_per_mg;
    let delta_out = updated.residual_dry_bmp_m3_per_mg - source.residual_dry_bmp_m3_per_mg;
    assert!((delta_in - 10.0 * 2_079.0 / 7_502.1).abs() < 1e-10);
    assert!((delta_out - 10.0 * 831.6 / 6_254.7).abs() < 1e-10);
}

#[test]
fn only_paper_has_dry_mass_even_though_its_moisture_rounds_to_one_in_binary() {
    let (packs, sidecar) = w0_paths();
    let name = "msw_composition_2018.tsv";
    let data = fs::read_to_string(packs.join(name)).unwrap();
    let mut ext: Value = serde_json::from_slice(&fs::read(sidecar).unwrap()).unwrap();
    ext["entries"] = json!([]);
    let wet = |paper| {
        let text = data
            .lines()
            .map(|row| {
                let mut fields: Vec<_> = row.split('\t').collect();
                if fields[0].ends_with(".moist") {
                    fields[6] = if fields[1] == "msw_paper" { paper } else { "1" };
                    fields[9] = "1";
                }
                fields.join("\t")
            })
            .collect::<Vec<_>>()
            .join("\n");
        compile_packaged_twice(&[(name, &text)], &serde_json::to_vec(&ext).unwrap()).unwrap()
    };
    let capture = Ratio::new(3, 5).unwrap();
    let almost = wet("0.999999999999999999");
    let result = almost.mrf_remove_paper_oracle(10_000, capture).unwrap();
    assert_eq!(result.upstream_dry_bmp_m3_per_mg, 180.0);
    assert_eq!(result.residual_dry_bmp_m3_per_mg, 180.0);
    for (balance, wet_kg) in [
        (result.upstream_dry_balance, 2310),
        (result.residual_dry_balance, 924),
    ] {
        let dry = Ratio::new(wet_kg, 1_000_000_000_000_000_000).unwrap();
        assert_eq!(balance.dry_mass_kg, dry);
        assert_eq!(balance.bmp_m3_per_mg, Ratio::int(180).unwrap());
        assert_eq!(
            balance.methane_potential_l,
            dry.checked_mul(balance.bmp_m3_per_mg).unwrap()
        );
        assert_eq!(balance.display_bmp().unwrap().to_string(), "180.0000");
    }
    for (mix, remove) in [(almost, Ratio::ONE), (wet("1"), capture)] {
        let error = mix.mrf_remove_paper_oracle(10_000, remove).unwrap_err();
        assert_eq!(error.code, 204);
        assert!(error.cause.contains("dry mass"));
    }
}

#[test]
fn compilation_compares_stated_bounds_even_when_binary_floats_tie() {
    let (table, ext) = composition_inputs();
    let sidecar = serde_json::to_vec(&ext).unwrap();
    let base = compile_packaged_twice(&[(COMPOSITION_PACK, &table)], &sidecar).unwrap();
    let row = table
        .lines()
        .find(|s| s.starts_with("msw2018.paper.moist\t"))
        .unwrap();
    let compile = |low: &str, value: &str, high: &str| {
        let mut fields: Vec<_> = row.split('\t').collect();
        fields[6] = value;
        fields[8] = low;
        fields[9] = high;
        let input = table.replacen(row, &fields.join("\t"), 1);
        assert_ne!(input, table);
        compile_packaged_twice(&[(COMPOSITION_PACK, &input)], &sidecar)
    };
    for (low, value, high) in [
        ("0.099999999999999999", "0.100", "0.100000000000000001"),
        ("1e-1", ".100", "10.0E-2"),
        ("-0.0", "0", "0e-2147483648"),
        ("unstated", "0.100", "0.1000"),
        (".1", "1e-1", "Unstated"),
    ] {
        let accepted = compile(low, value, high).unwrap();
        assert_ne!(accepted.bundle_digest, base.bundle_digest);
        let claim = &accepted.claims["msw2018.paper.moist"];
        assert_eq!(claim.value, value);
        assert_eq!(claim.uncertainty_low, low);
        assert_eq!(claim.uncertainty_high, high);
    }
    for (low, value, high, bad) in [
        ("0", "-1e-500", "0.1", "uncertainty_low"),
        ("0.1", "1.000000000000000001", "1", "uncertainty_high"),
        ("0.100000000000000001", "0.1", "0.16", "uncertainty_low"),
        ("0", "0.1", "0.099999999999999999", "uncertainty_high"),
        ("0.100000000000000001", "0.100", "0.160", "uncertainty_low"),
        ("0.060", "0.100", "0.099999999999999999", "uncertainty_high"),
        (
            "1.00000000000000001E-1",
            ".1",
            "Unstated",
            "uncertainty_low",
        ),
        (
            "unstated",
            "1E-1",
            "9.9999999999999999e-2",
            "uncertainty_high",
        ),
        ("1e-500", "0", "1", "uncertainty_low"),
        ("0", "-1e-500", "1", "uncertainty_low"),
    ] {
        let bound = if bad == "uncertainty_low" { low } else { high };
        assert_eq!(bound.parse::<f64>().unwrap(), value.parse::<f64>().unwrap());
        let error = compile(low, value, high).unwrap_err();
        assert_eq!(error.code, 204);
        assert!(error.cause.contains("msw2018.paper.moist"));
        assert!(error.cause.contains(bad));

        // A caller can still supply an in-memory bundle whose bounds have
        // changed after compilation. The oracle must check them itself.
        let mut changed = base.clone();
        let claim = changed.claims.get_mut("msw2018.paper.moist").unwrap();
        claim.value = value.into();
        claim.uncertainty_low = low.into();
        claim.uncertainty_high = high.into();
        let capture = Ratio::new(3, 5).unwrap();
        if low.eq_ignore_ascii_case("unstated") || high.eq_ignore_ascii_case("unstated") {
            // Point use requires both bounds. Supply only the missing one
            // after checking NoClaim, leaving the inversion in place.
            let absent = changed
                .mrf_remove_paper_oracle(10_000, capture)
                .unwrap_err();
            assert_eq!(absent.code_str(), "FWASTE-REF-202");
            assert_eq!(absent.exit().code(), 4);
            assert!(absent.cause.contains("msw2018.paper.moist"));
            let claim = changed.claims.get_mut("msw2018.paper.moist").unwrap();
            if low.eq_ignore_ascii_case("unstated") {
                claim.uncertainty_low = "0".into();
            } else {
                claim.uncertainty_high = "1".into();
            }
        }
        let error = changed
            .mrf_remove_paper_oracle(10_000, capture)
            .unwrap_err();
        assert_eq!(error.code_str(), "FWASTE-REF-204", "{low} {value} {high}");
        assert_eq!(error.exit().code(), 3);
    }
}

#[test]
fn exact_decimals_preserve_the_scale_across_exponents_and_reject_overflow() {
    for (text, n, d) in [
        ("0.000", 0, 1),
        ("-0.01230", -123, 10000),
        ("+1200", 1200, 1),
        ("00015.00e-2", 3, 20),
        ("1.8E+2", 180, 1),
        (".04e1", 2, 5),
        ("5.703856e-6", 5_703_856, 1_000_000_000_000),
    ] {
        assert_eq!(
            parse_exact_decimal_ratio(text).unwrap(),
            Ratio::new(n, d).unwrap(),
            "{text}"
        );
    }
    for invalid in [
        "1e",
        "e0",
        "0e+",
        "1E2E3",
        "1e-500",
        "1e2147483647",
        "1e-2147483648",
        "2e38",
    ] {
        assert_eq!(
            parse_exact_decimal_ratio(invalid).unwrap_err().code,
            205,
            "{invalid}"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Conservation property: for ANY positive input mass and ANY paper capture fraction in [0, 1],
    /// MRF paper removal conserves total mass and every non-paper component exactly, and closes
    /// downstream residual fractions to exact 1/1.
    #[test]
    fn prop_mrf_paper_removal_conserves_mass_and_simplex_closure(
        mass_kg in 100i128..1_000_000i128,
        capture_pct in 0i128..=100i128,
    ) {
        let (packs, sidecar) = w0_paths();
        let bundle = compile_bundle_once(&packs, &sidecar).unwrap();
        let cap = Ratio::new(capture_pct, 100).unwrap();
        let res = bundle.mrf_remove_paper_oracle(mass_kg, cap).unwrap();
        prop_assert_eq!(res.recovered_paper_kg.checked_add(res.residual_total_kg).unwrap(), res.input_mass_kg);
        prop_assert_eq!(res.residual_masses["msw_other"], res.upstream_masses["msw_other"]);
        let mut frac_sum = Ratio::ZERO;
        for f in res.residual_fractions.values() {
            frac_sum = frac_sum.checked_add(*f).unwrap();
        }
        prop_assert_eq!(frac_sum, Ratio::ONE);
    }
}

#[test]
fn fresh_eyes_wastedb_multi_claim_disambiguation_and_compile_validation() {
    let (packs, sidecar) = w0_paths();
    let bundle = compile_bundle_twice(&packs, &sidecar).unwrap();

    // 1. Multi-claim disambiguation on `occ_11` + `bulk_density_baled` (TWO claims share material+property+basis!):
    //    - Ambiguous `{volume_state=baled}` alone MUST refuse with FWASTE-REF-100!
    let mut ambig_axes = BTreeMap::new();
    ambig_axes.insert("volume_state".into(), "baled".into());
    let e_ambig = bundle
        .query(&WastedbQuery {
            material_id: "occ_11".into(),
            property: "bulk_density_baled".into(),
            requested_basis: "as_received_wet".into(),
            required_axes: ambig_axes.clone(),
            purpose: QueryPurpose::PhysicalMeasurement,
            indispensable_sidecar_kind: None,
            require_validated: false,
            bulk_or_in_place_density_query: true,
        })
        .expect_err("ambiguous multi-claim query must refuse");
    assert_eq!(e_ambig.code_str(), "FWASTE-REF-100");

    //    - Disambiguated with `grade=OCC-11` selects `paper.occ11.bale_density` cleanly!
    let mut occ_grade_axes = ambig_axes.clone();
    occ_grade_axes.insert("grade".into(), "OCC-11".into());
    let grade_ans = bundle
        .query(&WastedbQuery {
            material_id: "occ_11".into(),
            property: "bulk_density_baled".into(),
            requested_basis: "as_received_wet".into(),
            required_axes: occ_grade_axes,
            purpose: QueryPurpose::PhysicalMeasurement,
            indispensable_sidecar_kind: None,
            require_validated: false,
            bulk_or_in_place_density_query: true,
        })
        .expect("grade=OCC-11 disambiguates cleanly");
    assert_eq!(grade_ans.claim.claim_id, "paper.occ11.bale_density");

    //    - Disambiguated with `role=prior` selects `bd.occ.baled` cleanly!
    let mut occ_prior_axes = ambig_axes;
    occ_prior_axes.insert("role".into(), "prior".into());
    let prior_ans = bundle
        .query(&WastedbQuery {
            material_id: "occ_11".into(),
            property: "bulk_density_baled".into(),
            requested_basis: "as_received_wet".into(),
            required_axes: occ_prior_axes,
            purpose: QueryPurpose::PhysicalMeasurement,
            indispensable_sidecar_kind: None,
            require_validated: false,
            bulk_or_in_place_density_query: true,
        })
        .expect("role=prior disambiguates cleanly");
    assert_eq!(prior_ans.claim.claim_id, "bd.occ.baled");

    // 2. Reject NaN/inf values, inverted uncertainty brackets, non-SI units (`scf`, `ft3/st`), malformed axes,
    //    and duplicate-key sidecar JSON at compile time.
    let tmp = TempDir::new("compile-guards");
    let valid_sidecar = tmp.path().join("sidecar.json");
    fs::write(
        &valid_sidecar,
        r#"{"schema_version":"wastedb-ext-v1","evaluator_version":"fwaste-wastedb-v1","closure_groups":[],"entries":[]}"#,
    )
    .unwrap();

    for (tag, row, want_code) in [
        (
            "nan_value",
            "c1\tm1\tf1\tp1\tas_received\tk=v\tNaN\tkg/m3\tunstated\tunstated\tEstimated\tT-OPEN\tS1",
            "FWASTE-REF-205",
        ),
        (
            "bad_uncertainty",
            "c2\tm1\tf1\tp1\tas_received\tk=v\t100.0\tkg/m3\t120.0\t150.0\tEstimated\tT-OPEN\tS1",
            "FWASTE-REF-205",
        ),
        (
            "non_si_scf",
            "c3\tm1\tf1\tp1\tas_received\tk=v\t100.0\tscf\t90.0\t110.0\tEstimated\tT-OPEN\tS1",
            "FWASTE-REF-100",
        ),
        (
            "malformed_axis",
            "c4\tm1\tf1\tp1\tas_received\tgarbage_no_eq\t100.0\tkg/m3\t90.0\t110.0\tEstimated\tT-OPEN\tS1",
            "FWASTE-REF-100",
        ),
    ] {
        let pdir = tmp.path().join(tag);
        fs::create_dir_all(&pdir).unwrap();
        fs::write(
            pdir.join("test.tsv"),
            format!(
                "claim_id\tmaterial_id\tfamily\tproperty\tbasis\taxis\tvalue\tunit\tuncertainty_low\tuncertainty_high\tevidence_class\tlicence_tier\tsource_ref\n{row}\n"
            ),
        )
        .unwrap();
        let err = compile_bundle_once(&pdir, &valid_sidecar)
            .expect_err(&format!("{tag} must fail compile"));
        assert_eq!(err.code_str(), want_code, "case {tag}");
    }

    // Duplicate JSON key in sidecar rejected by strict canonical JSON parser!
    let dup_sidecar = tmp.path().join("dup_sidecar.json");
    fs::write(
        &dup_sidecar,
        r#"{"schema_version":"v1","schema_version":"v2","evaluator_version":"e","closure_groups":[],"entries":[]}"#,
    )
    .unwrap();
    let e_dup = compile_bundle_once(&packs, &dup_sidecar)
        .expect_err("duplicate key in sidecar JSON must refuse");
    assert_eq!(e_dup.code_str(), "FWASTE-REF-513");
}

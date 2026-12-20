//! Independently assembled synthetic catalog. The mirror test must produce exactly these
//! bytes, and the CLI test must consume them without accessing the operator's store.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const PUBLIC: &str = "epa.ghgrp_hh_tt";
pub const ISOLATED: &str = "eip.ghgrp_ry2024";
pub const PUBLIC_REF: &str = "rights:epa.ghgrp_hh_tt@ry2023";
pub const ISOLATED_REF: &str = "rights:eip.ghgrp_ry2024@foia-2026";
pub const URL: &str = "https://example.invalid/private-query?secret=withheld";
pub const CUT: &str = "2026-01-08T12:00:00Z";

// Source, January publication day, business day, status, parser, synthetic body.
pub const ROWS: [(&str, u8, u8, &str, &str, &str); 6] = [
    (PUBLIC, 2, 2, "admitted", "v1", "original"),
    (PUBLIC, 3, 3, "fetch_failed", "v1", "outage"),
    (PUBLIC, 4, 4, "parser_incompatible", "v1", "bad schema"),
    (PUBLIC, 5, 5, "admitted", "v2", "restored"),
    (
        PUBLIC,
        6,
        1,
        "valid_but_contradictory",
        "v2",
        "late revision",
    ),
    (ISOLATED, 7, 7, "admitted", "v1", "isolated"),
];

pub fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

pub fn expected() -> (Value, Value) {
    let rights = json!({
        (PUBLIC_REF): {
            "source": PUBLIC, "tier":"T1", "release":"epa-ghgrp-ry2023", "theme": null,
            "licence":"public_domain_us_federal", "route":"standard_permissive",
            "attributions":[], "share_alike_odbl":false, "open_geo_1_review_required":false,
            "t3_isolated_lane":false,
            "permitted_uses":["internal_t1_lane","internal_t3_isolated_lane","commercial_internal",
                              "redistribute_derived_database","redistribute_produced_work",
                              "external_export","aggregate_external_export"]
        },
        (ISOLATED_REF): {
            "source": ISOLATED, "tier":"T3", "release":"eip-ghgrp-ry2024-foia-2026", "theme": null,
            "licence":"foia_copy", "route":"isolated_t3_lane",
            "attributions":["Environmental Integrity Project FOIA release of EPA GHGRP RY2024"],
            "share_alike_odbl":false, "open_geo_1_review_required":false, "t3_isolated_lane":true,
            "permitted_uses":["internal_t3_isolated_lane","commercial_internal"]
        }
    });
    let mut snapshots = Vec::new();
    for (src, day, valid, status, parser, body) in ROWS {
        let known = format!("2026-01-{day:02}T12:00:00Z");
        let date = format!("2026-01-{valid:02}");
        let sha = format!("{:x}", Sha256::digest(body.as_bytes()));
        let raw = [
            "fwaste",
            "mirror_snapshot_id",
            "v1",
            src,
            URL,
            &sha,
            &date,
            &known,
            parser,
            status,
            "",
        ]
        .join("\0");
        let id = format!("snap:{}", &digest(raw.as_bytes())[7..31]);
        snapshots.push(json!({
            "id":id, "source":src, "parser_version":parser, "valid_from":date,
            "known_from":known, "retrieval_time":known, "status":status, "expired":false,
            "rights_ref": if src == PUBLIC { PUBLIC_REF } else { ISOLATED_REF },
            "payload_sha256": matches!(status, "admitted" | "valid_but_contradictory").then_some(sha)
        }));
    }
    let catalog = json!({"format":"fwaste-source-v1","as_known_at":CUT,
        "rights_digest":digest(&serde_json::to_vec(&rights).unwrap()),"snapshots":snapshots});
    (catalog, rights)
}

//! Synthetic file drops. A successful read authenticates neither a real operator nor its DPA.
use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::field::connector::{
    CompartmentReadTarget, ConnectorGrant, ConsentStatus, CredentialScope, DropState, ExportDrop,
    ExportKind, TenantCompartment, admit_drop_to_compartment, ingest_file_drop, map_drop_schema,
    parse_connector_grant_json,
};
use fwaste_ingest::refusals::IngestResult;

fn instant(day: u8) -> TxTime {
    TxTime::parse(&format!("2027-02-{day:02}T12:00:00Z")).unwrap()
}

fn grant() -> ConnectorGrant {
    ConnectorGrant::new(
        "grant-1",
        "t",
        "scales",
        [ExportKind::ScaleHouseTickets].into(),
        CredentialScope::ReadOnlyFileDrop,
        ConsentStatus::Consented {
            agreement_ref: "synthetic".into(),
            signed_date: Date::new(2027, 2, 1).unwrap(),
            retention_days: 14,
            dpa_sha256: format!("sha256:{}", "ab".repeat(32)),
        },
        instant(2),
    )
    .unwrap()
}

fn receive(bytes: &[u8]) -> ExportDrop {
    ingest_file_drop(
        &grant(),
        "batch",
        ExportKind::ScaleHouseTickets,
        bytes,
        instant(3),
    )
    .unwrap()
}

fn admit(bytes: &[u8]) -> ExportDrop {
    let mapped = map_drop_schema(&receive(bytes), "map-1", true, "").unwrap();
    admit_drop_to_compartment(&grant(), &mapped).unwrap()
}

fn target() -> CompartmentReadTarget {
    CompartmentReadTarget::SameTenantShadow {
        tenant_id: "t".into(),
    }
}

fn refusal<T: std::fmt::Debug>(result: IngestResult<T>, code: u16, exit: u8) {
    let error = result.expect_err("must refuse");
    let value = error.refusal().expect("registered refusal");
    assert_eq!(value.code, code);
    assert_eq!(value.exit().code(), exit);
    assert!(!value.next().why.is_empty());
}

#[test]
fn rechecks_authority_between_arrival_and_admission() {
    let mapped = map_drop_schema(&receive(b"v"), "map-1", true, "").unwrap();
    let mut revoked = grant();
    revoked.revoked = true;
    let mut replacement = grant();
    replacement.grant_id = "later-grant".into();
    let mut narrower = grant();
    narrower.allowed_kinds = [ExportKind::BillingAccounts].into();
    let mut future = grant();
    future.issued_at = instant(4);
    let mut late_consent = grant();
    if let ConsentStatus::Consented { signed_date, .. } = &mut late_consent.consent {
        *signed_date = Date::new(2027, 2, 4).unwrap();
    }
    for changed in [revoked, replacement, narrower, future, late_consent] {
        refusal(admit_drop_to_compartment(&changed, &mapped), 250, 7);
    }
    let mut write = grant();
    write.scope = CredentialScope::parse_strict("write");
    refusal(admit_drop_to_compartment(&write, &mapped), 303, 7);
    let mut other = grant();
    other.tenant_id = "other".into();
    refusal(admit_drop_to_compartment(&other, &mapped), 705, 7);
}

#[test]
fn no_grant_before_issue() {
    refusal(
        ingest_file_drop(
            &grant(),
            "b",
            ExportKind::ScaleHouseTickets,
            b"v",
            instant(1),
        ),
        250,
        7,
    );
}

#[test]
fn admission_binds_state_and_mapping_and_only_canonical_retries_work() {
    let raw = receive(b"a");
    let mapped = map_drop_schema(&raw, "map-1", true, "").unwrap();
    let admitted = admit_drop_to_compartment(&grant(), &mapped).unwrap();
    assert_ne!(raw.receipt_digest, mapped.receipt_digest);
    assert_ne!(mapped.receipt_digest, admitted.receipt_digest);
    assert_eq!(map_drop_schema(&mapped, "map-1", true, "").unwrap(), mapped);
    assert_eq!(
        admit_drop_to_compartment(&grant(), &admitted).unwrap(),
        admitted
    );
    refusal(map_drop_schema(&mapped, "map-2", true, ""), 254, 4);
    refusal(map_drop_schema(&admitted, "map-1", true, ""), 254, 4);
    refusal(admit_drop_to_compartment(&grant(), &raw), 254, 4);
    let mut tampered = admitted;
    tampered.schema_map = Some("map-2".into());
    refusal(tampered.verify_provenance(), 530, 8);
}

#[test]
fn an_unmapped_drop_cannot_appear_admitted() {
    let mut raw = receive(b"x");
    raw.state = DropState::Admitted {
        compartment: "t".into(),
    };
    raw.receipt_digest = raw.compute_receipt_digest().unwrap();
    refusal(
        TenantCompartment::new("t").unwrap().insert_admitted(raw),
        254,
        4,
    );
}

#[test]
fn immutable_identity_preserves_first_receipt_and_bytes() {
    let mut c = TenantCompartment::new("t").unwrap();
    let a = admit(b"a");
    c.insert_admitted(a.clone()).unwrap();
    c.insert_admitted(a.clone()).unwrap();
    refusal(c.insert_admitted(admit(b"b")), 532, 6);
    assert_eq!(c.read_drop(&target(), "batch").unwrap(), &a);
}

#[test]
fn a_deserialized_compartment_rechecks_each_receipt_and_key() {
    let mut c = TenantCompartment::new("t").unwrap();
    let original = admit(b"x");
    c.insert_admitted(original.clone()).unwrap();
    let mut changed = original.clone();
    changed.byte_len += 1;
    c.drops.insert("batch".into(), changed);
    refusal(c.read_drop(&target(), "batch"), 530, 8);
    c.drops.insert("alias".into(), original.clone());
    refusal(c.read_drop(&target(), "alias"), 530, 8);
    c.drops.insert("batch".into(), receive(b"x"));
    refusal(c.read_drop(&target(), "batch"), 254, 4);
    let mut tenant = TenantCompartment::new("wrong").unwrap();
    tenant.drops.insert("batch".into(), original);
    let request = CompartmentReadTarget::SameTenantShadow {
        tenant_id: "wrong".into(),
    };
    refusal(tenant.read_drop(&request, "batch"), 705, 7);
}

#[test]
fn reject_unknown_scope_members_and_non_hex_consent() {
    let original = serde_json::to_value(grant()).unwrap();
    let mut unsigned = grant();
    unsigned.consent = ConsentStatus::NotConsented;
    let mut unsigned_json = serde_json::to_value(&unsigned).unwrap();
    assert_eq!(
        parse_connector_grant_json(&serde_json::to_vec(&unsigned_json).unwrap()).unwrap(),
        unsigned
    );
    unsigned_json["consent"]["extra"] = true.into();
    assert!(parse_connector_grant_json(&serde_json::to_vec(&unsigned_json).unwrap()).is_err());
    for field in ["scope", "consent"] {
        let mut changed = original.clone();
        changed[field]["also_write"] = true.into();
        assert!(parse_connector_grant_json(&serde_json::to_vec(&changed).unwrap()).is_err());
    }
    let mut malformed = original;
    malformed["consent"]["dpa_sha256"] = format!("sha256:{}", "z".repeat(64)).into();
    assert!(parse_connector_grant_json(&serde_json::to_vec(&malformed).unwrap()).is_err());
}

#[test]
fn approved_bytes_require_current_access_and_a_visible_authentic_drop() {
    use fwaste_ingest::field::connector::DropRead;
    let mut compartment = TenantCompartment::new("t").unwrap();
    let delivery = admit(b"scale");
    let fresh = grant();
    let valid_until = instant(10);
    let approved_digest = delivery.approval_digest(&fresh, valid_until).unwrap();
    let check = DropRead {
        grant: &fresh,
        drop_id: "batch",
        approved_digest: &approved_digest,
        valid_until,
        checked_at: instant(9),
        as_of: instant(3),
    };
    let bytes = b"scale";
    refusal(compartment.verify_bytes(check, bytes), 253, 5);
    compartment.insert_admitted(delivery.clone()).unwrap();
    assert_eq!(compartment.verify_bytes(check, bytes).unwrap(), &delivery);
    refusal(compartment.verify_bytes(check, b"stale"), 530, 8);
    refusal(compartment.verify_bytes(check, b"scal"), 530, 8);
    refusal(
        compartment.verify_bytes(
            DropRead {
                as_of: instant(2),
                ..check
            },
            bytes,
        ),
        253,
        5,
    );
    refusal(
        compartment.verify_bytes(
            DropRead {
                as_of: instant(10),
                ..check
            },
            bytes,
        ),
        250,
        7,
    );
    refusal(
        compartment.verify_bytes(
            DropRead {
                checked_at: valid_until,
                ..check
            },
            bytes,
        ),
        511,
        5,
    );
    refusal(
        compartment.verify_bytes(
            DropRead {
                valid_until: instant(11),
                ..check
            },
            bytes,
        ),
        250,
        7,
    );
    refusal(delivery.approval_digest(&fresh, instant(3)), 250, 7);
    refusal(delivery.approval_digest(&fresh, instant(18)), 250, 7);
    assert!(delivery.approval_digest(&fresh, instant(17)).is_ok());
    let mut revoked = grant();
    revoked.revoked = true;
    let mut replaced = grant();
    replaced.connector_name = "same-id-but-different-source".into();
    let mut extended = grant();
    if let ConsentStatus::Consented { retention_days, .. } = &mut extended.consent {
        *retention_days = 15;
    }
    for changed in [&revoked, &replaced, &extended] {
        refusal(
            compartment.verify_bytes(
                DropRead {
                    grant: changed,
                    ..check
                },
                bytes,
            ),
            250,
            7,
        );
    }
    // Internal consistency of the entire substituted compartment is insufficient.
    let mut substitute = TenantCompartment::new("t").unwrap();
    substitute.insert_admitted(admit(b"stale")).unwrap();
    refusal(substitute.verify_bytes(check, b"stale"), 250, 7);
}

#[test]
fn refused_scope_never_echoes_untrusted_grant_contents() {
    let mut write = grant();
    write.scope = CredentialScope::parse_strict("should-remain-private");
    let denied = write.validate_read_only().unwrap_err();
    assert_eq!(denied.refusal().unwrap().code, 303);
    assert!(!format!("{denied:?}").contains("should-remain-private"));
}

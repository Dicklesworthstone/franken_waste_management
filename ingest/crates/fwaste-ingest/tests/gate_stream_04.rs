//! Cross-workspace tests. All inputs and authority records here are synthetic.
use fwaste_core::claim::{EvidenceClass, MethodFlag};
use fwaste_core::ids::{RefId, SiteId, SourceId};
use fwaste_core::stream::quickstart::{TICKET_MONTH_HEADER, TicketMonthScope};
use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::field::connector::{
    ConnectorGrant, ConsentStatus, CredentialScope, DropRead, ExportKind, TenantCompartment,
    admit_drop_to_compartment, ingest_file_drop, map_drop_schema,
};
use fwaste_ingest::field::join_report::ticket_month::{
    TicketPreflight, reported_tickets, synthetic_tickets, ticket_schema_map,
};
use fwaste_ingest::refusals::IngestResult;
use fwaste_wire::canonical::canonical_digest;
use fwaste_wire::envelope::World;
use fwaste_wire::exact::Decimal;
use fwaste_wire::noclaim::NoClaimFlags;

const FIRST: &str = "2027-04-01T00:00:00Z";
const FIX: &str = "2027-04-02T00:00:00Z";
const UNTIL: &str = "2027-04-05T00:00:00Z";

fn clock(text: &str) -> TxTime {
    TxTime::parse(text).unwrap()
}

fn scope() -> TicketMonthScope {
    TicketMonthScope {
        site_id: SiteId::new("site-1").unwrap(),
        month: "2027-03".into(),
        source: EvidenceClass::Reported {
            reporter: SourceId::new("scale-1").unwrap(),
            method: MethodFlag::Scales,
        },
        auf_lo_st_per_cy: Some(Decimal::parse("0.50").unwrap()),
        auf_hi_st_per_cy: Some(Decimal::parse("0.90").unwrap()),
    }
}

fn sim() -> TicketMonthScope {
    TicketMonthScope {
        source: EvidenceClass::Synthetic {
            world: RefId::new("qa").unwrap(),
        },
        ..scope()
    }
}

fn csv() -> String {
    let row = "T1,2027-03-14,120,L1,certified_static,weighed,V1,A1,commercial,gate_fee_paid,,41000.0,21000.0,20000.0";
    format!(
        "{TICKET_MONTH_HEADER},placement_role,site_id,known_at,corrects_known_at\n\
             {row},24000.0,0.00,0,waste,site-1,{FIRST},\n\
             {row},20000.0,0.00,0,adc,site-1,{FIX},{FIRST}\n"
    )
}

struct Example {
    tenant: TenantCompartment,
    grant: ConnectorGrant,
    digest: String,
}

impl Example {
    fn new(source: &TicketMonthScope, bytes: &[u8], kind: ExportKind, received: &str) -> Self {
        let grant = ConnectorGrant::new(
            "synthetic-grant",
            "synthetic-tenant",
            "synthetic-collector",
            [kind].into(),
            CredentialScope::ReadOnlyFileDrop,
            ConsentStatus::Consented {
                agreement_ref: "example".into(),
                retention_days: 7,
                signed_date: Date::new(2027, 3, 30).unwrap(),
                dpa_sha256: format!("sha256:{}", "01".repeat(32)),
            },
            clock(FIRST),
        )
        .unwrap();
        let raw = ingest_file_drop(&grant, "example", kind, bytes, clock(received)).unwrap();
        let mapped = map_drop_schema(&raw, ticket_schema_map(source).unwrap(), true, "").unwrap();
        let admitted = admit_drop_to_compartment(&grant, &mapped).unwrap();
        let digest = admitted.approval_digest(&grant, clock(UNTIL)).unwrap();
        let mut tenant = TenantCompartment::new(&grant.tenant_id).unwrap();
        tenant.insert_admitted(admitted).unwrap();
        Self {
            tenant,
            grant,
            digest,
        }
    }

    fn access(&self) -> DropRead<'_> {
        DropRead {
            grant: &self.grant,
            drop_id: "example",
            approved_digest: &self.digest,
            checked_at: clock(FIX),
            as_of: clock(FIX),
            valid_until: clock(UNTIL),
        }
    }
}

fn denied(result: IngestResult<TicketPreflight>, code: u16) {
    let error = result.unwrap_err();
    let refusal = error.refusal().unwrap();
    assert_eq!(refusal.code, code);
    assert!(!refusal.next().why.is_empty());
    refusal.to_wire().check().unwrap();
}

#[test]
fn preflight_keeps_evidence_class_and_contrast_boundaries() {
    let text = csv();
    let bytes = text.as_bytes();
    let demo = Example::new(&scope(), bytes, ExportKind::ScaleHouseTickets, FIX);
    let field = reported_tickets(&demo.tenant, demo.access(), scope(), bytes).unwrap();
    let synthetic = synthetic_tickets(bytes, sim(), clock(FIX)).unwrap();
    let before = synthetic_tickets(bytes, sim(), clock(FIRST)).unwrap();
    assert_eq!(field.world(), &World::Shadow);
    assert_eq!(synthetic.world(), &World::Sim);
    assert_eq!(field.reading().source(), &scope().source);
    assert_eq!(synthetic.reading().source(), &sim().source);
    assert_eq!(field.reading().report(), synthetic.reading().report());
    assert_ne!(
        field.reading().replay_digest(),
        synthetic.reading().replay_digest()
    );
    assert_ne!(field.digest().unwrap(), synthetic.digest().unwrap());
    assert_eq!(field.reading().corrections_applied(), 1);
    assert_eq!(before.reading().report().monitor_events.len(), 1);
    assert_eq!(
        before.reading().report().airspace_burn_cy_hi.to_string(),
        "20.00"
    );
    assert_eq!(
        field.reading().report().airspace_burn_cy_hi.to_string(),
        "0.00"
    );
    assert_eq!(
        field.reading().report().total_scaled_in_ug,
        before.reading().report().total_scaled_in_ug
    );
    assert_eq!(field.reading().report().total_signed_residual_ug, 0);
    for p in [&field, &synthetic, &before] {
        let value = serde_json::to_value(p).unwrap();
        assert_eq!(canonical_digest(&value).unwrap(), p.digest().unwrap());
        assert_eq!(value["validates_financial_lift"], false);
        assert_eq!(
            value["supportable"],
            serde_json::json!(["ticket_month_mass_balance"])
        );
        assert_eq!(value["unsupported"].as_array().unwrap().len(), 3);
        assert_eq!(p.reading().report().leakages.len(), 1);
        assert_eq!(p.reading().report().no_claim, NoClaimFlags::NONE);
    }
    assert_eq!(
        serde_json::to_value(&field).unwrap()["collection"]["approved_digest"],
        demo.digest
    );
    assert!(serde_json::to_value(&synthetic).unwrap()["collection"].is_null());
}

#[test]
fn changing_the_site_source_or_volume_assumption_needs_a_new_approval() {
    let text = csv();
    let bytes = text.as_bytes();
    let demo = Example::new(&scope(), bytes, ExportKind::ScaleHouseTickets, FIX);
    for changed in [
        sim(),
        TicketMonthScope {
            site_id: SiteId::new("site-2").unwrap(),
            ..scope()
        },
        TicketMonthScope {
            month: "2027-04".into(),
            ..scope()
        },
        TicketMonthScope {
            auf_hi_st_per_cy: Some(Decimal::parse("1.00").unwrap()),
            ..scope()
        },
        TicketMonthScope {
            source: EvidenceClass::Reported {
                reporter: SourceId::new("scale-2").unwrap(),
                method: MethodFlag::Scales,
            },
            ..scope()
        },
    ] {
        denied(
            reported_tickets(&demo.tenant, demo.access(), changed, bytes),
            254,
        );
    }
    denied(synthetic_tickets(bytes, scope(), clock(FIX)), 254);
    for (s, kind) in [
        (sim(), ExportKind::ScaleHouseTickets),
        (scope(), ExportKind::BillingAccounts),
    ] {
        let demo = Example::new(&s, bytes, kind, FIX);
        denied(reported_tickets(&demo.tenant, demo.access(), s, bytes), 254);
    }
}

#[test]
fn rights_and_receipt_checks_precede_csv_parsing() {
    let text = csv();
    let bytes = text.as_bytes();
    let demo = Example::new(&scope(), bytes, ExportKind::ScaleHouseTickets, FIX);
    let access = demo.access();
    denied(
        reported_tickets(&demo.tenant, access, scope(), b"\xff"),
        530,
    );
    denied(
        reported_tickets(
            &demo.tenant,
            DropRead {
                checked_at: clock(UNTIL),
                ..access
            },
            scope(),
            b"\xff",
        ),
        511,
    );
    denied(
        reported_tickets(
            &demo.tenant,
            DropRead {
                as_of: clock(FIRST),
                ..access
            },
            scope(),
            bytes,
        ),
        253,
    );
    let early = Example::new(&scope(), bytes, ExportKind::ScaleHouseTickets, FIRST);
    denied(
        reported_tickets(&early.tenant, early.access(), scope(), bytes),
        254,
    );
    let mut changed = demo.grant.clone();
    changed.revoked = true;
    denied(
        reported_tickets(
            &demo.tenant,
            DropRead {
                grant: &changed,
                ..access
            },
            scope(),
            b"\xff",
        ),
        250,
    );
    changed.revoked = false;
    changed.tenant_id = "other".into();
    denied(
        reported_tickets(
            &demo.tenant,
            DropRead {
                grant: &changed,
                ..access
            },
            scope(),
            b"\xff",
        ),
        705,
    );
}

#[test]
fn preserves_core_refusals_and_rejects_unreadable_csv() {
    for (input, code) in [
        (csv().replace("net_lb", "net_tons"), 100),
        (csv().replace("certified_static", "estimated"), 109),
        (csv().replace("41000.0", "41001.0"), 146),
        (csv().replace(",commercial,", ",special,"), 808),
        (csv().replace(FIX, FIRST), 532),
    ] {
        denied(synthetic_tickets(input.as_bytes(), sim(), clock(FIX)), code);
    }
    denied(synthetic_tickets(b"\xff", sim(), clock(FIX)), 254);
    denied(
        synthetic_tickets(
            csv().as_bytes(),
            TicketMonthScope {
                auf_lo_st_per_cy: None,
                ..sim()
            },
            clock(FIX),
        ),
        906,
    );
}

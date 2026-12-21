//! Read-only field export connectors, quarantine pipeline, tenant compartment wall, Shadow study
//! boundary checks, and Rust-lexer static read-only call-graph lint (`BD-135`, `GATE-FIELD-01`,
//! `ADR-FIELD-01`, `ADR-FIELD-03`, `ADR-FIELD-04`, `INV-FIELD-1`, `INV-FIELD-2`, `INV-P3`).
//!
//! Guarantees:
//! - **Read-only by construction (`INV-FIELD-1`, `INV-P3`):** Zero write handles or write-scoped
//!   credentials exist in `fwaste-ingest::field`. Any write-scoped credential request is refused
//!   with `FWASTE-REF-303` (exit 7, next `fwaste field connector status`).
//! - **`OPEN-FIELD-1` fail-closed default:** File drops only; vendor API write transports refused.
//! - **`OPEN-FIELD-2` fail-closed default:** Unconsented tenants cannot admit drops into a compartment.
//! - **Quarantine before admission (`ADR-FIELD-01`):** Every export drop enters `Quarantined`,
//!   passes schema mapping (`Mapped`), and only then enters `Admitted { compartment }`.
//! - **Tenant compartment wall (`ADR-FIELD-04`, `INV-FIELD-2`):** Shadow bytes carry `tenant_id`
//!   from drop to receipt. Any read targeting `PublicTwin` or another tenant is refused with
//!   `FWASTE-REF-705` (exit 7, human: `block and audit`).
//! - **Shadow study boundaries (`ADR-FIELD-03`):** Missing design propagates `FWASTE-REF-444`
//!   (exit 3, next `fwaste robot-docs study`); causal lift without a preregistered cluster/exposure
//!   design propagates `FWASTE-REF-445` (exit 3, human: `report a contrast`).

use crate::compile::tx_time_rfc3339;
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::time::{Date, TxTime};
use fwaste_wire::canonical::to_canonical_bytes;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn sha256_prefixed(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn is_digest(text: &str) -> bool {
    text.strip_prefix("sha256:")
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

// An internally tagged unit variant ordinarily discards the rest of its object.
// A credential or consent declaration must not silently discard extra capabilities.
fn empty_fields<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<(), D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    Empty::deserialize(deserializer).map(|_| ())
}

/// Maximum connector grant JSON payload size (1 MiB).
pub const MAX_GRANT_JSON_BYTES: usize = 1024 * 1024;

/// Supported read-only operator export kinds (`ADR-FIELD-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportKind {
    ScaleHouseTickets,
    TelematicsStops,
    BillingAccounts,
    /// M2 extension (`ADR-FIELD-01`).
    ServiceOrders,
    /// M2 extension (`ADR-FIELD-01`).
    MaintenanceRecords,
    /// M2 extension (`ADR-FIELD-01`).
    SurveyEpochs,
}

impl ExportKind {
    /// Parse a canonical snake_case export kind.
    pub fn parse(raw: &str) -> IngestResult<Self> {
        match raw.trim() {
            "scale_house_tickets" => Ok(Self::ScaleHouseTickets),
            "telematics_stops" => Ok(Self::TelematicsStops),
            "billing_accounts" => Ok(Self::BillingAccounts),
            "service_orders" => Ok(Self::ServiceOrders),
            "maintenance_records" => Ok(Self::MaintenanceRecords),
            "survey_epochs" => Ok(Self::SurveyEpochs),
            other => Err(IngestError::Usage(format!(
                "unknown export kind {other:?}; expected one of scale_house_tickets, \
                 telematics_stops, billing_accounts, service_orders, maintenance_records, survey_epochs"
            ))),
        }
    }

    /// Whether this export kind is in the core M1 file-drop scope (`ADR-FIELD-01`).
    pub const fn is_m1_core(self) -> bool {
        matches!(
            self,
            Self::ScaleHouseTickets | Self::TelematicsStops | Self::BillingAccounts
        )
    }
}

/// Connector delivery transport (`OPEN-FIELD-1`: fail-closed default is `FileDropOnly`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportMode {
    FileDropOnly,
}

/// Credential scope requested for a field connector (`ADR-FIELD-01`, `GATE-FIELD-01`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CredentialScope {
    #[serde(deserialize_with = "empty_fields")]
    ReadOnlyFileDrop,
    /// Planted or requested write capability — ALWAYS refused with `FWASTE-REF-303` (exit 7).
    WriteCapability { scope: String },
}

impl CredentialScope {
    /// Classify a raw scope string strictly fail-closed: only explicit read-only file-drop
    /// scopes are admitted; any write, mutate, admin, wildcard, or unrecognized scope is
    /// classified as [`CredentialScope::WriteCapability`] and refused (`FWASTE-REF-303`).
    pub fn parse_strict(raw: &str) -> Self {
        let norm = raw.trim().to_ascii_lowercase();
        match norm.as_str() {
            "read_only" | "readonly" | "read_only_file_drop" | "file_drop:read" | "export:read" => {
                Self::ReadOnlyFileDrop
            }
            _ => Self::WriteCapability {
                scope: raw.trim().to_string(),
            },
        }
    }

    pub const fn is_read_only(&self) -> bool {
        matches!(self, Self::ReadOnlyFileDrop)
    }
}

/// Tenant consent and DPA retention status (`OPEN-FIELD-2`: fail-closed default `NotConsented`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum ConsentStatus {
    #[serde(deserialize_with = "empty_fields")]
    NotConsented,
    Consented {
        agreement_ref: String,
        signed_date: Date,
        retention_days: u32,
        dpa_sha256: String,
    },
}

impl ConsentStatus {
    pub fn validate(&self) -> IngestResult<()> {
        if let Self::Consented {
            agreement_ref,
            retention_days,
            dpa_sha256,
            ..
        } = self
        {
            if agreement_ref.trim().is_empty() {
                return Err(IngestError::Usage(
                    "consent agreement_ref must not be empty".into(),
                ));
            }
            if *retention_days == 0 {
                return Err(IngestError::Usage(
                    "consent retention_days must be > 0".into(),
                ));
            }
            if !is_digest(dpa_sha256) {
                return Err(IngestError::Usage(
                    "consent dpa_sha256 must be sha256:<64 hex>".into(),
                ));
            }
        }
        Ok(())
    }

    pub const fn is_consented(&self) -> bool {
        matches!(self, Self::Consented { .. })
    }
}

/// Read-only connector grant for a single tenant (`ADR-FIELD-01`, `GATE-FIELD-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectorGrant {
    pub grant_id: String,
    pub tenant_id: String,
    pub connector_name: String,
    pub allowed_kinds: BTreeSet<ExportKind>,
    pub transport: TransportMode,
    pub scope: CredentialScope,
    pub consent: ConsentStatus,
    #[serde(with = "tx_time_rfc3339")]
    pub issued_at: TxTime,
    pub revoked: bool,
}

impl ConnectorGrant {
    /// Construct and validate a strictly read-only [`ConnectorGrant`].
    ///
    /// Any write-scoped credential is refused with `FWASTE-REF-303` (exit 7, next
    /// `fwaste field connector status`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        grant_id: impl Into<String>,
        tenant_id: impl Into<String>,
        connector_name: impl Into<String>,
        allowed_kinds: BTreeSet<ExportKind>,
        scope: CredentialScope,
        consent: ConsentStatus,
        issued_at: TxTime,
    ) -> IngestResult<Self> {
        let grant = Self {
            grant_id: grant_id.into(),
            tenant_id: tenant_id.into(),
            connector_name: connector_name.into(),
            allowed_kinds,
            transport: TransportMode::FileDropOnly,
            scope,
            consent,
            issued_at,
            revoked: false,
        };
        grant.validate_read_only()?;
        Ok(grant)
    }

    /// Re-validate every read-only and structural invariant on this grant (guards against
    /// deserialized/tampered write-scoped credentials!).
    pub fn validate_read_only(&self) -> IngestResult<()> {
        if let CredentialScope::WriteCapability { .. } = &self.scope {
            return Err(IngestRefusal::new(
                codes::REF_CONNECTOR_WRITE_CAP,
                "the requested scope is outside read-only file drops (ADR-FIELD-01, INV-FIELD-1)",
            )
            .with_evidence("scope rejected by the read-only allowlist")
            .into());
        }
        if self.grant_id.trim().is_empty() {
            return Err(IngestError::Usage("grant_id must not be empty".into()));
        }
        if self.tenant_id.trim().is_empty() {
            return Err(IngestError::Usage("tenant_id must not be empty".into()));
        }
        if self.connector_name.trim().is_empty() {
            return Err(IngestError::Usage(
                "connector_name must not be empty".into(),
            ));
        }
        if self.allowed_kinds.is_empty() {
            return Err(IngestError::Usage(
                "connector grant must authorize at least one ExportKind".into(),
            ));
        }
        self.consent.validate()?;
        Ok(())
    }

    fn denied(&self, operation: &str) -> IngestError {
        IngestRefusal::new(
            codes::REF_RIGHTS_DENIED,
            "no active grant covers this export",
        )
        .with_arg("<src>", &self.tenant_id)
        .with_arg("<u>", operation)
        .into()
    }

    fn covers(&self, kind: ExportKind, received: TxTime) -> bool {
        !self.revoked && self.issued_at <= received && self.allowed_kinds.contains(&kind)
    }

    fn authorize_admission(&self, drop: &ExportDrop) -> IngestResult<()> {
        self.validate_read_only()?;
        if drop.tenant_id != self.tenant_id {
            return Err(IngestRefusal::new(
                codes::REF_SHADOW_TO_TWIN_OR_TENANT,
                "drop and grant belong to different tenants",
            )
            .into());
        }
        if self.grant_id != drop.grant_id || !self.covers(drop.kind, drop.received) {
            return Err(self.denied("shadow_compartment_admit"));
        }
        match &self.consent {
            ConsentStatus::Consented { signed_date, .. }
                if signed_date.days_since_epoch()
                    <= drop.received.unix_seconds().div_euclid(86_400) =>
            {
                Ok(())
            }
            _ => Err(self.denied("shadow_compartment_admit")),
        }
    }
}

/// Strict parser for [`ConnectorGrant`] JSON inputs (fuzz-hardened, validates read-only scope).
pub fn parse_connector_grant_json(bytes: &[u8]) -> IngestResult<ConnectorGrant> {
    if bytes.is_empty() {
        return Err(IngestError::Usage(
            "connector grant JSON must not be empty".into(),
        ));
    }
    if bytes.len() > MAX_GRANT_JSON_BYTES {
        return Err(IngestError::Usage(format!(
            "connector grant JSON ({} bytes) exceeds limit ({MAX_GRANT_JSON_BYTES})",
            bytes.len()
        )));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|e| IngestError::Usage(format!("connector grant JSON is not UTF-8: {e}")))?;
    let grant: ConnectorGrant = serde_json::from_str(text)
        .map_err(|e| IngestError::Usage(format!("invalid connector grant JSON: {e}")))?;
    grant.validate_read_only()?;
    Ok(grant)
}

/// Lifecycle state of an ingested [`ExportDrop`] (`ADR-FIELD-01`, §32.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum DropState {
    Quarantined { reason_code: u16, detail: String },
    Mapped { schema_map_ref: String },
    Admitted { compartment: String },
}

/// Content-addressed operator file drop carrying tenant provenance from arrival to receipt
/// (`ADR-FIELD-01`, `INV-FIELD-2`, §32.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportDrop {
    pub drop_id: String,
    pub grant_id: String,
    /// `INV-FIELD-2`: every Shadow byte carries its `tenant_id` from drop to receipt.
    pub tenant_id: String,
    pub kind: ExportKind,
    pub bytes_digest: String,
    pub byte_len: u64,
    #[serde(with = "tx_time_rfc3339")]
    pub received: TxTime,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_map: Option<String>,
    pub state: DropState,
    /// The v2 receipt binds the original drop, its mapping and its current admission state.
    pub receipt_digest: String,
}

impl ExportDrop {
    /// Recompute the deterministic receipt digest for provenance verification (`INV-FIELD-2`).
    pub fn compute_receipt_digest(&self) -> IngestResult<String> {
        let payload = serde_json::json!({
            "format": "fwaste.export_drop.v2",
            "drop_id": self.drop_id,
            "grant_id": self.grant_id,
            "tenant_id": self.tenant_id,
            "kind": self.kind,
            "bytes_digest": self.bytes_digest,
            "byte_len": self.byte_len,
            "received_unix": self.received.unix_seconds(),
            "schema_map": self.schema_map,
            "state": self.state,
        });
        let bytes = to_canonical_bytes(&payload)
            .map_err(|e| IngestError::Io(format!("canonical receipt payload: {e}")))?;
        Ok(sha256_prefixed(&bytes))
    }

    /// Compute the value a reviewer binds outside the delivered files. A locally recomputed
    /// digest alone is never evidence of consent. The collector supplies the current grant
    /// and the approved exclusive expiry, which may shorten the retention window.
    pub fn approval_digest(
        &self,
        grant: &ConnectorGrant,
        valid_until: TxTime,
    ) -> IngestResult<String> {
        grant.authorize_admission(self)?;
        self.verify_provenance()?;
        if !matches!(self.state, DropState::Admitted { .. }) {
            return Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                "approval needs an admitted drop",
            )
            .into());
        }
        let ConsentStatus::Consented { retention_days, .. } = grant.consent else {
            return Err(grant.denied("shadow_compartment_read"));
        };
        let duration = valid_until
            .unix_seconds()
            .checked_sub(self.received.unix_seconds());
        if !duration.is_some_and(|s| 0 < s && s <= i64::from(retention_days) * 86_400)
            || valid_until.to_rfc3339().is_none()
        {
            return Err(grant.denied("shadow_compartment_read"));
        }
        let canonical = to_canonical_bytes(&(
            "fwaste.drop_approval.v1",
            grant,
            &self.receipt_digest,
            valid_until.unix_seconds(),
        ))
        .map_err(|_| grant.denied("shadow_compartment_read"))?;
        Ok(sha256_prefixed(&canonical))
    }

    /// Verify internal provenance invariants (`tenant_id` present, receipt digest intact).
    pub fn verify_provenance(&self) -> IngestResult<()> {
        if self.drop_id.trim().is_empty()
            || self.grant_id.trim().is_empty()
            || self.tenant_id.trim().is_empty()
        {
            return Err(IngestError::Usage(
                "ExportDrop drop_id, grant_id, and tenant_id must not be empty".into(),
            ));
        }
        if let DropState::Admitted { compartment } = &self.state
            && compartment != &self.tenant_id
        {
            return Err(IngestRefusal::new(
                codes::REF_SHADOW_TO_TWIN_OR_TENANT,
                format!(
                    "drop {} belongs to tenant {} but compartment is {} (INV-FIELD-2)",
                    self.drop_id, self.tenant_id, compartment
                ),
            )
            .into());
        }
        let expected = self.compute_receipt_digest()?;
        if expected != self.receipt_digest || !is_digest(&self.bytes_digest) {
            return Err(IngestRefusal::new(
                codes::REF_CAS_MISMATCH,
                format!(
                    "export drop {} receipt digest mismatch (expected {expected}, found {})",
                    self.drop_id, self.receipt_digest
                ),
            )
            .into());
        }
        let map = self.schema_map.as_deref().filter(|s| !s.trim().is_empty());
        let coherent = match &self.state {
            DropState::Quarantined { .. } => self.schema_map.is_none(),
            DropState::Mapped { schema_map_ref } => map == Some(schema_map_ref.as_str()),
            DropState::Admitted { .. } => map.is_some(),
        };
        if !coherent {
            return Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                "drop state and schema mapping disagree",
            )
            .into());
        }
        Ok(())
    }
}

/// Receive a read-only file drop into quarantine (`ADR-FIELD-01`).
///
/// - Refuses write-scoped grants with `FWASTE-REF-303` (exit 7).
/// - Refuses revoked grants or unauthorized export kinds with `FWASTE-REF-250` (exit 7).
/// - Starts every drop in [`DropState::Quarantined`] so unmapped bytes never bypass quarantine.
pub fn ingest_file_drop(
    grant: &ConnectorGrant,
    drop_id: impl Into<String>,
    kind: ExportKind,
    raw_bytes: &[u8],
    received: TxTime,
) -> IngestResult<ExportDrop> {
    grant.validate_read_only()?;
    let drop_id = drop_id.into();
    if drop_id.trim().is_empty() {
        return Err(IngestError::Usage("drop_id must not be empty".into()));
    }
    if !grant.covers(kind, received) {
        return Err(grant.denied("field_drop_ingest"));
    }

    let bytes_digest = sha256_prefixed(raw_bytes);
    let mut drop = ExportDrop {
        drop_id,
        grant_id: grant.grant_id.clone(),
        tenant_id: grant.tenant_id.clone(),
        kind,
        bytes_digest,
        byte_len: raw_bytes.len() as u64,
        received,
        schema_map: None,
        state: DropState::Quarantined {
            reason_code: codes::REF_QUARANTINED,
            detail: "awaiting schema mapping and OPEN-FIELD-2 consent verification".into(),
        },
        receipt_digest: String::new(),
    };
    drop.receipt_digest = drop.compute_receipt_digest()?;
    Ok(drop)
}

/// Apply schema validation and mapping to a quarantined [`ExportDrop`].
///
/// If `schema_valid` is `false`, refuses with `FWASTE-REF-254` (exit 4, next
/// `fwaste field quarantine show`) and never promotes the drop out of quarantine.
pub fn map_drop_schema(
    drop: &ExportDrop,
    schema_map_ref: impl Into<String>,
    schema_valid: bool,
    drift_detail: &str,
) -> IngestResult<ExportDrop> {
    drop.verify_provenance()?;
    let schema_map_ref = schema_map_ref.into();
    if schema_map_ref.trim().is_empty() {
        return Err(IngestError::Usage(
            "schema_map_ref must not be empty".into(),
        ));
    }
    if !schema_valid {
        return Err(IngestRefusal::new(
            codes::REF_QUARANTINED,
            format!(
                "drop {} remains quarantined under schema {}: {drift_detail}",
                drop.drop_id, schema_map_ref
            ),
        )
        .with_evidence(format!(
            "drop_id={}, tenant_id={}, schema={}",
            drop.drop_id, drop.tenant_id, schema_map_ref
        ))
        .into());
    }
    match &drop.state {
        DropState::Quarantined { .. } => {}
        DropState::Mapped {
            schema_map_ref: existing,
        } if existing == &schema_map_ref => {
            return Ok(drop.clone());
        }
        _ => {
            return Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                "cannot replace an existing mapping or reopen an admitted drop",
            )
            .into());
        }
    }
    let mut mapped = drop.clone();
    mapped.schema_map = Some(schema_map_ref.clone());
    mapped.state = DropState::Mapped { schema_map_ref };
    mapped.receipt_digest = mapped.compute_receipt_digest()?;
    Ok(mapped)
}

/// Admit a mapped [`ExportDrop`] into its tenant compartment (`ADR-FIELD-01`, `OPEN-FIELD-2`).
///
/// Refuses:
/// - `FWASTE-REF-303` (exit 7): if grant carries write capability;
/// - `FWASTE-REF-705` (exit 7): if `drop.tenant_id != grant.tenant_id` (cross-tenant wall);
/// - `FWASTE-REF-250` (exit 7): if `OPEN-FIELD-2` consent is `NotConsented` (fail-closed default);
/// - `FWASTE-REF-254` (exit 4): if the drop is still `Quarantined` (unmapped).
pub fn admit_drop_to_compartment(
    grant: &ConnectorGrant,
    drop: &ExportDrop,
) -> IngestResult<ExportDrop> {
    grant.authorize_admission(drop)?;
    drop.verify_provenance()?;

    match &drop.state {
        DropState::Quarantined { detail, .. } => Err(IngestRefusal::new(
            codes::REF_QUARANTINED,
            format!(
                "drop {} is still quarantined ({detail}); map schema before admitting",
                drop.drop_id
            ),
        )
        .into()),
        DropState::Mapped { .. } | DropState::Admitted { .. } => {
            let mut admitted = drop.clone();
            admitted.state = DropState::Admitted {
                compartment: grant.tenant_id.clone(),
            };
            admitted.receipt_digest = admitted.compute_receipt_digest()?;
            Ok(admitted)
        }
    }
}

/// Destination lane requesting access to a [`TenantCompartment`] (`ADR-FIELD-04`, `INV-FIELD-2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "target", rename_all = "snake_case")]
pub enum CompartmentReadTarget {
    SameTenantShadow { tenant_id: String },
    PublicTwin,
    OtherTenant { tenant_id: String },
}

/// Trusted collector inputs for a single use. The current access time is independent of
/// the historical observation cut. These do not come from the ticket file.
#[derive(Debug, Clone, Copy)]
pub struct DropRead<'a> {
    pub grant: &'a ConnectorGrant,
    pub drop_id: &'a str,
    pub approved_digest: &'a str,
    pub valid_until: TxTime,
    pub checked_at: TxTime,
    pub as_of: TxTime,
}

/// Isolated per-tenant Shadow compartment enforcing `ADR-FIELD-04` and `INV-FIELD-2`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TenantCompartment {
    pub tenant_id: String,
    pub drops: BTreeMap<String, ExportDrop>,
}

impl TenantCompartment {
    pub fn new(tenant_id: impl Into<String>) -> IngestResult<Self> {
        let tenant_id = tenant_id.into();
        if tenant_id.trim().is_empty() {
            return Err(IngestError::Usage("tenant_id must not be empty".into()));
        }
        Ok(Self {
            tenant_id,
            drops: BTreeMap::new(),
        })
    }

    /// Check both at insertion and on reads, including reads from a restored compartment.
    fn check_member(&self, drop: &ExportDrop) -> IngestResult<()> {
        drop.verify_provenance()?;
        if drop.tenant_id != self.tenant_id {
            return Err(IngestRefusal::new(
                codes::REF_SHADOW_TO_TWIN_OR_TENANT,
                format!(
                    "cross-tenant access refused: drop {} belongs to {} not compartment {}",
                    drop.drop_id, drop.tenant_id, self.tenant_id
                ),
            )
            .into());
        }
        match &drop.state {
            DropState::Admitted { compartment } if compartment == &self.tenant_id => Ok(()),
            DropState::Quarantined { .. } | DropState::Mapped { .. } => Err(IngestRefusal::new(
                codes::REF_QUARANTINED,
                format!(
                    "only Admitted drops may enter compartment {} (drop {} is {:?})",
                    self.tenant_id, drop.drop_id, drop.state
                ),
            )
            .into()),
            DropState::Admitted { compartment } => Err(IngestRefusal::new(
                codes::REF_SHADOW_TO_TWIN_OR_TENANT,
                format!(
                    "compartment mismatch: drop {} admitted to {} not {}",
                    drop.drop_id, compartment, self.tenant_id
                ),
            )
            .into()),
        }
    }

    /// A delivery retry is idempotent only if it reproduces the full original receipt.
    pub fn insert_admitted(&mut self, drop: ExportDrop) -> IngestResult<()> {
        self.check_member(&drop)?;
        if let Some(original) = self.drops.get(&drop.drop_id) {
            self.check_member(original)?;
            if original != &drop {
                return Err(IngestRefusal::new(
                    532,
                    "drop ID reused with a different delivery or mapping",
                )
                .into());
            }
        } else {
            self.drops.insert(drop.drop_id.clone(), drop);
        }
        Ok(())
    }

    /// Recheck current rights, approval, receipt, time and actual bytes before parsing.
    /// Reading old data cannot reinstate a revoked or expired grant.
    pub fn verify_bytes(&self, read: DropRead<'_>, bytes: &[u8]) -> IngestResult<&ExportDrop> {
        let target = CompartmentReadTarget::SameTenantShadow {
            tenant_id: read.grant.tenant_id.clone(),
        };
        read.grant.validate_read_only()?;
        if read.grant.revoked
            || !read.grant.consent.is_consented()
            || read.as_of > read.checked_at
            || read.checked_at.to_rfc3339().is_none()
            || read.as_of.to_rfc3339().is_none()
        {
            return Err(read.grant.denied("shadow_compartment_read"));
        }
        let drop = self.read_drop(&target, read.drop_id).map_err(|e| match e {
            IngestError::Missing(_) => unavailable(read.drop_id),
            other => other,
        })?;
        if read.approved_digest != drop.approval_digest(read.grant, read.valid_until)? {
            return Err(read.grant.denied("shadow_compartment_read"));
        }
        if read.checked_at >= read.valid_until {
            return Err(
                IngestRefusal::new(codes::REF_EXPIRED, "retention authority expired").into(),
            );
        }
        if drop.received > read.as_of {
            return Err(unavailable(read.drop_id));
        }
        if bytes.len() as u64 != drop.byte_len || sha256_prefixed(bytes) != drop.bytes_digest {
            return Err(IngestRefusal::new(
                codes::REF_CAS_MISMATCH,
                "file differs from the approved receipt",
            )
            .into());
        }
        Ok(drop)
    }

    /// Read a drop receipt from this compartment. Refuses any read targeting `PublicTwin` or another
    /// tenant with `FWASTE-REF-705` (exit 7, human: `block and audit`).
    pub fn read_drop(
        &self,
        requester: &CompartmentReadTarget,
        drop_id: &str,
    ) -> IngestResult<&ExportDrop> {
        match requester {
            CompartmentReadTarget::SameTenantShadow { tenant_id }
                if tenant_id == &self.tenant_id => {}
            CompartmentReadTarget::PublicTwin => {
                return Err(IngestRefusal::new(
                    codes::REF_SHADOW_TO_TWIN_OR_TENANT,
                    format!(
                        "Shadow drop {drop_id} from tenant {} cannot cross into public fwaste-twin (ADR-FIELD-04, INV-FIELD-2)",
                        self.tenant_id
                    ),
                )
                .with_evidence(format!("compartment={}, target=public_twin", self.tenant_id))
                .into());
            }
            CompartmentReadTarget::OtherTenant { tenant_id }
            | CompartmentReadTarget::SameTenantShadow { tenant_id } => {
                return Err(IngestRefusal::new(
                    codes::REF_SHADOW_TO_TWIN_OR_TENANT,
                    format!(
                        "cross-tenant read refused: tenant {tenant_id} attempted to read drop {drop_id} \
                         from compartment {} (ADR-FIELD-04, INV-FIELD-2)",
                        self.tenant_id
                    ),
                )
                .with_evidence(format!(
                    "compartment={}, requester_tenant={tenant_id}",
                    self.tenant_id
                ))
                .into());
            }
        }
        let drop = self.drops.get(drop_id).ok_or_else(|| {
            IngestError::Missing(format!(
                "drop {drop_id:?} not found in compartment {}",
                self.tenant_id
            ))
        })?;
        self.check_member(drop)?;
        if drop_id != drop.drop_id {
            return Err(IngestRefusal::new(
                codes::REF_CAS_MISMATCH,
                "compartment key differs from the admitted drop ID",
            )
            .into());
        }
        Ok(drop)
    }
}

fn unavailable(drop_id: &str) -> IngestError {
    IngestRefusal::new(
        codes::REF_NO_SNAPSHOT,
        "no admitted file at the requested cut",
    )
    .with_arg("<src>", drop_id)
    .into()
}

// ============================================================================
// Shadow Evaluation Design Boundary Guards (ADR-FIELD-03: REF-444, REF-445)
// ============================================================================

/// Registered Shadow evaluation design (`ADR-FIELD-03`, review E22/X09).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ShadowStudyDesign {
    /// Contrast-only screen (never supports a causal-lift claim!).
    ContrastOnly { design_id: String },
    /// Preregistered cluster/switchback causal design with explicit exposure graph.
    PreregisteredCluster {
        design_id: String,
        prereg_forecast_id: String,
        exposure_graph_ref: String,
        assignment_unit: String,
    },
}

/// Kind of claim requested from a Shadow evaluation (`ADR-FIELD-03`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShadowClaimKind {
    ContrastOnly,
    CausalLift,
}

/// Check Shadow evaluation design boundary (`ADR-FIELD-03`), propagating `FWASTE-REF-444`
/// (missing design, exit 3, next `fwaste robot-docs study`) and `FWASTE-REF-445` (causal lift
/// from an unrandomized study, exit 3, human `report a contrast`) unchanged.
pub fn check_shadow_study_boundary(
    design: Option<&ShadowStudyDesign>,
    requested_claim: ShadowClaimKind,
) -> IngestResult<()> {
    let Some(design) = design else {
        return Err(IngestRefusal::new(
            codes::REF_SHADOW_NO_DESIGN,
            "Shadow effect claimed without an EvaluationDesign (ADR-FIELD-03)",
        )
        .with_evidence(format!("requested_claim={requested_claim:?}"))
        .into());
    };

    match (design, requested_claim) {
        (ShadowStudyDesign::ContrastOnly { design_id }, ShadowClaimKind::ContrastOnly) => {
            if design_id.trim().is_empty() {
                return Err(IngestError::Usage("design_id must not be empty".into()));
            }
            Ok(())
        }
        (ShadowStudyDesign::ContrastOnly { design_id }, ShadowClaimKind::CausalLift) => {
            Err(IngestRefusal::new(
                codes::REF_SHADOW_UNRANDOMIZED_CAUSAL,
                format!(
                    "causal lift claimed under unrandomized ContrastOnly design {design_id:?}; \
                     report a contrast or preregister a cluster/exposure design (ADR-FIELD-03)"
                ),
            )
            .with_evidence(format!("design_id={design_id}"))
            .into())
        }
        (
            ShadowStudyDesign::PreregisteredCluster {
                design_id,
                prereg_forecast_id,
                exposure_graph_ref,
                assignment_unit,
            },
            _,
        ) => {
            if design_id.trim().is_empty() {
                return Err(IngestError::Usage("design_id must not be empty".into()));
            }
            if prereg_forecast_id.trim().is_empty()
                || exposure_graph_ref.trim().is_empty()
                || assignment_unit.trim().is_empty()
            {
                return Err(IngestRefusal::new(
                    codes::REF_SHADOW_UNRANDOMIZED_CAUSAL,
                    format!(
                        "PreregisteredCluster design {design_id:?} is missing prereg_forecast_id, \
                         exposure_graph_ref, or assignment_unit (ADR-FIELD-03, review E22)"
                    ),
                )
                .into());
            }
            Ok(())
        }
    }
}

// ============================================================================
// Static Call-Graph / Source Read-Only Lint (GATE-FIELD-01, INV-FIELD-1, INV-P3)
// ============================================================================

/// Forbidden write-capable primitives scanned by [`lint_rust_source_read_only`] (`INV-FIELD-1`).
const FORBIDDEN_WRITE_PRIMITIVES: &[(&str, &str)] = &[
    (
        "fs::write",
        "filesystem write API forbidden in read-only connector code",
    ),
    (
        "File::create",
        "file creation write handle forbidden in read-only connector code",
    ),
    (
        "OpenOptions",
        "OpenOptions file handle forbidden in read-only connector code",
    ),
    (
        ".write(true)",
        "write open mode forbidden in read-only connector code",
    ),
    (
        ".append(true)",
        "append open mode forbidden in read-only connector code",
    ),
    (
        ".truncate(true)",
        "truncate open mode forbidden in read-only connector code",
    ),
    (
        "create_dir",
        "directory creation mutation forbidden in read-only connector code",
    ),
    (
        "remove_file",
        "file deletion forbidden in read-only connector code",
    ),
    (
        "remove_dir",
        "directory deletion forbidden in read-only connector code",
    ),
    (
        "fs::rename",
        "filesystem rename mutation forbidden in read-only connector code",
    ),
    (
        "fs::copy",
        "filesystem write copy forbidden in read-only connector code",
    ),
    (
        "hard_link",
        "filesystem hard_link mutation forbidden in read-only connector code",
    ),
    (
        "set_permissions",
        "filesystem permission mutation forbidden in read-only connector code",
    ),
    (
        "io::Write",
        "std::io::Write handle forbidden in read-only connector code",
    ),
    (
        ".write_all(",
        "byte-sink write_all call forbidden in read-only connector code",
    ),
    (
        ".write_fmt(",
        "byte-sink write_fmt call forbidden in read-only connector code",
    ),
    (
        "Command::new",
        "subprocess spawn forbidden in read-only connector code",
    ),
    (
        "TcpStream::connect",
        "outbound socket handle forbidden in read-only connector code",
    ),
    (
        "UdpSocket::bind",
        "network socket handle forbidden in read-only connector code",
    ),
    (
        ".post(",
        "HTTP POST write call forbidden in read-only connector code",
    ),
    (
        ".put(",
        "HTTP PUT write call forbidden in read-only connector code",
    ),
    (
        ".patch(",
        "HTTP PATCH write call forbidden in read-only connector code",
    ),
    (
        ".delete(",
        "HTTP DELETE write call forbidden in read-only connector code",
    ),
    (
        "Method::POST",
        "HTTP POST method forbidden in read-only connector code",
    ),
    (
        "Method::PUT",
        "HTTP PUT method forbidden in read-only connector code",
    ),
    (
        "Method::PATCH",
        "HTTP PATCH method forbidden in read-only connector code",
    ),
    (
        "Method::DELETE",
        "HTTP DELETE method forbidden in read-only connector code",
    ),
];

/// One static read-only violation discovered by [`lint_field_read_only`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadOnlyLintViolation {
    pub file: String,
    pub line: u32,
    pub symbol: String,
    pub reason: String,
}

/// Result of running the static read-only connector lint (`GATE-FIELD-01`, `INV-FIELD-1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadOnlyLintReport {
    pub root_dir: String,
    pub files_scanned: u32,
    pub passed: bool,
    pub violations: Vec<ReadOnlyLintViolation>,
    pub report_digest: String,
}

/// Strip Rust line comments, nested block comments, raw strings, string literals, and char
/// literals from `src`, returning `(1_based_line_number, stripped_code_line)` pairs so static
/// scanning inspects executable Rust tokens without false positives from docstrings or literals.
pub fn strip_rust_comments_and_strings(src: &str) -> Vec<(u32, String)> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut line: u32 = 1;
    let mut out: Vec<(u32, String)> = Vec::new();
    let mut cur = String::new();

    while i < len {
        let b = bytes[i];

        // Line comment: // ... \n
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        // Nested block comment: /* ... */
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if bytes[i] == b'\n' {
                    out.push((line, std::mem::take(&mut cur)));
                    line += 1;
                    i += 1;
                } else if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            cur.push(' ');
            continue;
        }

        // Raw string literal: r"...", r#"..."#, br"...", br#"..."#
        let raw_prefix = if b == b'r' {
            Some(i + 1)
        } else if b == b'b' && i + 1 < len && bytes[i + 1] == b'r' {
            Some(i + 2)
        } else {
            None
        };
        if let Some(mut j) = raw_prefix {
            let mut hashes = 0usize;
            while j < len && bytes[j] == b'#' {
                hashes += 1;
                j += 1;
            }
            if j < len && bytes[j] == b'"' {
                // Only treat as raw string if not immediately preceded by an identifier char!
                let prev_is_ident =
                    i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
                if !prev_is_ident {
                    i = j + 1;
                    while i < len {
                        if bytes[i] == b'\n' {
                            out.push((line, std::mem::take(&mut cur)));
                            line += 1;
                            i += 1;
                        } else if bytes[i] == b'"' {
                            let mut matched = 0usize;
                            while matched < hashes
                                && i + 1 + matched < len
                                && bytes[i + 1 + matched] == b'#'
                            {
                                matched += 1;
                            }
                            if matched == hashes {
                                i += 1 + hashes;
                                break;
                            }
                            i += 1;
                        } else {
                            i += 1;
                        }
                    }
                    cur.push(' ');
                    continue;
                }
            }
        }

        // Normal or byte string literal: "..." or b"..."
        if b == b'"' || (b == b'b' && i + 1 < len && bytes[i + 1] == b'"') {
            let prev_is_ident = b == b'b'
                && i > 0
                && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if !prev_is_ident {
                i += if b == b'b' { 2 } else { 1 };
                while i < len {
                    if bytes[i] == b'\\' && i + 1 < len {
                        if bytes[i + 1] == b'\n' {
                            out.push((line, std::mem::take(&mut cur)));
                            line += 1;
                        }
                        i += 2;
                    } else if bytes[i] == b'\n' {
                        out.push((line, std::mem::take(&mut cur)));
                        line += 1;
                        i += 1;
                    } else if bytes[i] == b'"' {
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                }
                cur.push(' ');
                continue;
            }
        }

        // Char literal: 'x' or '\n' (avoid confusing with lifetimes like `'a`!)
        if b == b'\'' {
            if i + 2 < len && bytes[i + 1] != b'\\' && bytes[i + 2] == b'\'' {
                i += 3;
                cur.push(' ');
                continue;
            }
            if i + 2 < len && bytes[i + 1] == b'\\' {
                // Skip both `\` and the immediately escaped byte (handles `'\''`, `'\\'`, `'\n'`, `'\xNN'`, `'\u{...}'`).
                let mut k = i + 3;
                while k < len && k <= i + 12 && bytes[k] != b'\'' && bytes[k] != b'\n' {
                    k += 1;
                }
                if k < len && bytes[k] == b'\'' {
                    i = k + 1;
                    cur.push(' ');
                    continue;
                }
            }
        }

        if b == b'\n' {
            out.push((line, std::mem::take(&mut cur)));
            line += 1;
            i += 1;
            continue;
        }

        // Preserve ASCII code tokens directly; skip non-ASCII safely via char boundary.
        if b.is_ascii() {
            cur.push(b as char);
            i += 1;
        } else {
            let rest = &src[i..];
            if let Some(ch) = rest.chars().next() {
                cur.push(ch);
                i += ch.len_utf8();
            } else {
                break;
            }
        }
    }
    if !cur.is_empty() {
        out.push((line, cur));
    }
    out
}

/// Lint one Rust source file string for forbidden write primitives (`INV-FIELD-1`).
pub fn lint_rust_source_read_only(file_label: &str, src: &str) -> Vec<ReadOnlyLintViolation> {
    let mut violations = Vec::new();
    for (line_no, code_line) in strip_rust_comments_and_strings(src) {
        // Collapse spaces around `::` and `.` so obfuscated spacing like `fs :: write` is caught too.
        let compact: String = code_line.chars().filter(|c| !c.is_whitespace()).collect();
        for &(symbol, reason) in FORBIDDEN_WRITE_PRIMITIVES {
            if code_line.contains(symbol) || compact.contains(symbol) {
                violations.push(ReadOnlyLintViolation {
                    file: file_label.to_string(),
                    line: line_no,
                    symbol: symbol.to_string(),
                    reason: reason.to_string(),
                });
            }
        }
    }
    violations
}

/// Recursively collect `.rs` files in sorted deterministic order (read-only directory scan).
fn collect_rs_files(dir: &Path, acc: &mut BTreeSet<PathBuf>) -> IngestResult<()> {
    let entries = fs::read_dir(dir)
        .map_err(|e| IngestError::Missing(format!("cannot read {}: {e}", dir.display())))?;
    for entry in entries {
        let entry = entry.map_err(|e| IngestError::Io(format!("read_dir entry: {e}")))?;
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, acc)?;
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            acc.insert(path);
        }
    }
    Ok(())
}

/// Run the static read-only connector lint across all `.rs` files under `field_src_dir`
/// (`GATE-FIELD-01`, `INV-FIELD-1`, `INV-P3`).
///
/// If any violation is found, `report.passed` is `false` and `report.violations` lists every
/// offending file, line, and symbol. Use [`enforce_field_read_only_lint`] to convert violations
/// into a typed `FWASTE-REF-303` refusal.
pub fn lint_field_read_only(field_src_dir: &Path) -> IngestResult<ReadOnlyLintReport> {
    let mut files = BTreeSet::new();
    collect_rs_files(field_src_dir, &mut files)?;
    if files.is_empty() {
        return Err(IngestError::Missing(format!(
            "no .rs source files found under {}",
            field_src_dir.display()
        )));
    }

    let mut violations = Vec::new();
    for file in &files {
        let src = fs::read_to_string(file)
            .map_err(|e| IngestError::Io(format!("read {}: {e}", file.display())))?;
        let rel = file
            .strip_prefix(field_src_dir)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        violations.extend(lint_rust_source_read_only(&rel, &src));
    }

    let passed = violations.is_empty();
    let digest_input = serde_json::json!({
        "files_scanned": files.len() as u32,
        "passed": passed,
        "violations": violations,
    });
    let digest_bytes = to_canonical_bytes(&digest_input)
        .map_err(|e| IngestError::Io(format!("canonical lint report: {e}")))?;

    Ok(ReadOnlyLintReport {
        root_dir: field_src_dir.to_string_lossy().to_string(),
        files_scanned: files.len() as u32,
        passed,
        violations,
        report_digest: sha256_prefixed(&digest_bytes),
    })
}

/// Run [`lint_field_read_only`] and return `Err(FWASTE-REF-303)` (exit 7) if any write handle is
/// detected (`GATE-FIELD-01`, `INV-FIELD-1`).
pub fn enforce_field_read_only_lint(field_src_dir: &Path) -> IngestResult<ReadOnlyLintReport> {
    let report = lint_field_read_only(field_src_dir)?;
    if !report.passed {
        let mut refusal = IngestRefusal::new(
            codes::REF_CONNECTOR_WRITE_CAP,
            format!(
                "static read-only lint failed on {} with {} write-handle violation(s) (INV-FIELD-1)",
                report.root_dir,
                report.violations.len()
            ),
        );
        for v in &report.violations {
            refusal = refusal.with_evidence(format!(
                "{}:{}: {} ({})",
                v.file, v.line, v.symbol, v.reason
            ));
        }
        return Err(refusal.into());
    }
    Ok(report)
}

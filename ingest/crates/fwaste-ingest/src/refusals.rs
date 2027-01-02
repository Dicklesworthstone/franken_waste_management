//! Registry-backed typed refusals for the ingest closure (plan §12, §36.5, §48.3).
//!
//! Every refusal code in Appendix I is already compiled into `fwaste_core::registry::REFUSALS` with its exit code and
//! typed next action. Building refusals directly from that static registry keeps exit codes and next actions in
//! lockstep with the plan without duplicating the catalog.

use fwaste_core::refusal::{RetryClass, registered_next};
use fwaste_core::registry;
use fwaste_wire::canonical::diagnostic_text;
use fwaste_wire::envelope::{
    Determinism, Envelope, ExitCode, FmtEnv1, NextAction, WireRefusal, World,
};
use fwaste_wire::noclaim::NoClaimFlags;
use std::fmt;

/// A typed refusal raised by the ingest/mirror layer, backed by `fwaste_core::registry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngestRefusal {
    pub code: u16,
    pub cause: String,
    pub evidence: Vec<String>,
    pub args: Vec<(String, String)>,
}

impl IngestRefusal {
    /// Construct a refusal for a code registered in Appendix I (`fwaste_core::registry`).
    pub fn new(code: u16, cause: impl Into<String>) -> Self {
        debug_assert!(
            registry::lookup(code).is_some(),
            "FWASTE-REF-{code:03} must be in fwaste_core::registry"
        );
        Self {
            code,
            cause: cause.into(),
            evidence: Vec::new(),
            args: Vec::new(),
        }
    }

    /// Bind `<placeholder>` in the registered next action's argv.
    pub fn with_arg(mut self, placeholder: &str, value: impl Into<String>) -> Self {
        self.args.push((placeholder.to_string(), value.into()));
        self
    }

    /// Attach one line of diagnostic evidence.
    pub fn with_evidence(mut self, line: impl Into<String>) -> Self {
        self.evidence.push(line.into());
        self
    }

    /// The canonical refusal string (`FWASTE-REF-nnn`).
    pub fn code_str(&self) -> String {
        format!("FWASTE-REF-{:03}", self.code)
    }

    /// Exit code from the authoritative Appendix I registry.
    pub fn exit(&self) -> ExitCode {
        let def = registry::lookup(self.code).expect("refusal code must be in registry");
        ExitCode::from_code(def.exit).expect("registry exit must be 2..=9")
    }

    /// Registered next action with placeholders substituted from `args`.
    pub fn next(&self) -> NextAction {
        let def = registry::lookup(self.code).expect("refusal code must be in registry");
        let mut action = registered_next(def);
        for arg in &mut action.argv {
            if let Some((_, val)) = self.args.iter().find(|(p, _)| p == arg) {
                *arg = val.clone();
            }
        }
        if action.check().is_err() {
            return NextAction::human(&format!(
                "Resolve the missing or invalid input before running {}",
                action.why
            ));
        }
        action
    }

    /// Retry classification per ADR-CORE-08.
    pub fn retry(&self) -> RetryClass {
        match self.code {
            533 => RetryClass::Idempotent,
            509 | 530 | 531 | 604 => RetryClass::Never,
            _ => RetryClass::AfterInputChange,
        }
    }

    /// Convert to a checked `WireRefusal`.
    pub fn to_wire(&self) -> WireRefusal {
        WireRefusal {
            code: self.code_str(),
            exit: self.exit(),
            cause: diagnostic_text(&self.cause),
            evidence: self.evidence.iter().map(diagnostic_text).collect(),
            next: self.next(),
            retry: self.retry().as_str().to_string(),
        }
    }

    /// Wrap this refusal in an `FMT-ENV-1` envelope with `no_claim` all `false`.
    pub fn envelope(&self, verb: &str, as_of: &str) -> Envelope {
        Envelope {
            fmt: FmtEnv1,
            ok: false,
            exit: self.exit(),
            verb: verb.to_string(),
            world: World::Sim,
            mandate: None,
            principal: None,
            plan_digest: None,
            as_of: as_of.to_string(),
            determinism: Determinism::Bitwise,
            result: None,
            refusals: vec![self.to_wire()],
            next_actions: vec![self.next()],
            receipts: Vec::new(),
            no_claim: NoClaimFlags::NONE,
        }
    }
}

impl fmt::Display for IngestRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code_str(), self.cause)
    }
}

/// Unified error type for `fwaste-ingest` and `fwaste-mirror`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngestError {
    /// A typed rule/domain/verification refusal (exits 3–9).
    Refused(IngestRefusal),
    /// Invalid CLI or API arguments (exit 2).
    Usage(String),
    /// Missing local file or uninitialized store (exit 5).
    Missing(String),
    /// Filesystem or database I/O failure (exit 8).
    Io(String),
}

impl IngestError {
    pub fn refusal(&self) -> Option<&IngestRefusal> {
        match self {
            IngestError::Refused(r) => Some(r),
            _ => None,
        }
    }

    pub fn exit(&self) -> ExitCode {
        match self {
            IngestError::Refused(r) => r.exit(),
            IngestError::Usage(_) => ExitCode::Usage,
            IngestError::Missing(_) => ExitCode::MissingInput,
            IngestError::Io(_) => ExitCode::VerificationFailure,
        }
    }

    pub fn from_ledger(e: fwaste_ledger::LedgerError) -> Self {
        match e {
            fwaste_ledger::LedgerError::Refused(r) => {
                let mut ir = IngestRefusal::new(r.code.number(), r.cause);
                ir.evidence = r.evidence;
                ir.args = r.args;
                IngestError::Refused(ir)
            }
            fwaste_ledger::LedgerError::Usage(m) => IngestError::Usage(m),
            other => IngestError::Io(other.to_string()),
        }
    }
}

impl From<fwaste_core::CoreError> for IngestError {
    fn from(error: fwaste_core::CoreError) -> Self {
        use fwaste_core::CoreError;
        match error {
            CoreError::Refused(r) => IngestRefusal {
                code: r.code.number(),
                cause: r.cause,
                evidence: r.evidence,
                args: r.args,
            }
            .into(),
            CoreError::Invalid(message) => Self::Usage(message),
            CoreError::Arith(e) => Self::Usage(e.to_string()),
        }
    }
}

impl From<IngestRefusal> for IngestError {
    fn from(r: IngestRefusal) -> Self {
        IngestError::Refused(r)
    }
}

impl fmt::Display for IngestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IngestError::Refused(r) => write!(f, "refused: {r}"),
            IngestError::Usage(m) => write!(f, "usage: {m}"),
            IngestError::Missing(m) => write!(f, "missing: {m}"),
            IngestError::Io(m) => write!(f, "i/o: {m}"),
        }
    }
}

impl std::error::Error for IngestError {}

pub type IngestResult<T> = Result<T, IngestError>;

/// Well-known Appendix I codes used in WP-04 and WP-05.
pub mod codes {
    /// Fixed-density conversion presented as a site fact (`C019`, `ADJ-20`; exit 3).
    pub const REF_FIXED_DENSITY: u16 = 110;
    /// Forecast registered after resolution data existed (`INV-P4`, `GATE-TWIN-03`; exit 3).
    pub const REF_PROSPECTIVE_TOO_LATE: u16 = 206;
    /// Backdated knowledge path (`INV-P13`, `BD-002`; exit 3).
    pub const REF_BACKDATED_KNOWLEDGE: u16 = 208;
    /// Statistical or structural members intersected without a jointly valid basis (review A04; exit 3).
    pub const REF_INVALID_INTERSECTION_SEMANTICS: u16 = 213;
    /// Point value asked of a set-only twin quantity (`INV-TWIN-1`; exit 3).
    pub const REF_POINT_OF_SET: u16 = 230;
    /// Source past its staleness clock (`ADR-TWIN-12`; exit 4).
    pub const REF_STALE_SOURCE: u16 = 231;
    /// Back-cast history (`METHOD=OTHER`) cited as measured (exit 4).
    pub const REF_BACKCAST_AS_MEASURED: u16 = 232;
    /// Use not permitted by DatasetRights or derived output drops obligations (exit 7).
    pub const REF_RIGHTS_DENIED: u16 = 250;
    /// Circular validation: same reporter and submission (`INV-TWIN-3`; exit 3).
    pub const REF_CIRCULAR_VALIDATION: u16 = 251;
    /// T3 isolated copy requested in a T1 lane (exit 7).
    pub const REF_T3_ISOLATED: u16 = 252;
    /// Registered source lacks a CAS mirror snapshot (exit 5).
    pub const REF_NO_SNAPSHOT: u16 = 253;
    /// Export or snapshot quarantined (schema drift or unmapped) (exit 4).
    pub const REF_QUARANTINED: u16 = 254;
    /// Candidate/parcel geometry certifying a join, or site crosswalk used for unit pooling (review A16; exit 3).
    pub const REF_BAD_GEOM_OR_UNIT_POOL: u16 = 255;
    /// Fetch status FetchFailed, IncompleteExport or ParserIncompatible read as absence (exit 5).
    pub const REF_FETCH_NOT_ABSENCE: u16 = 256;
    /// Semantic sentinel failure: unit/basis/key/control/monotonicity/reconciliation drift (exit 4).
    pub const REF_SEMANTIC_DRIFT: u16 = 257;
    /// Hist-only cumulative disposal (`ADJ-20`, `GATE-TWIN-07`; exit 3).
    pub const REF_HIST_ONLY_CUMULATIVE: u16 = 260;
    /// Connector write capability requested (`ADR-FIELD-01`, `GATE-FIELD-01`; exit 7).
    pub const REF_CONNECTOR_WRITE_CAP: u16 = 303;
    /// Catchment HHI stated as a legal market (`BD-047`; exit 3).
    pub const REF_CATCHMENT_AS_LEGAL_MARKET: u16 = 402;
    /// `ProcurementPriority` heuristic serialized as dollar VOI, or EVSIs of shared latent added (review R07; exit 3).
    pub const REF_PROCUREMENT_HEURISTIC_VOI: u16 = 408;
    /// Catchment or regional life requested as a point (`BD-047`; exit 3).
    pub const REF_REGIONAL_LIFE_POINT: u16 = 440;
    /// Shadow effect claimed without an evaluation design (`ADR-FIELD-03`; exit 3).
    pub const REF_SHADOW_NO_DESIGN: u16 = 444;
    /// Causal lift claimed from an unrandomized Shadow study (`ADR-FIELD-03`; exit 3).
    pub const REF_SHADOW_UNRANDOMIZED_CAUSAL: u16 = 445;
    /// Point capacity disclosure tone ("remaining capacity is …"; §37.7; exit 3).
    pub const REF_CAPACITY_DISCLOSURE_TONE: u16 = 492;
    /// Payload expired or retention lease expired (exit 5).
    pub const REF_EXPIRED: u16 = 511;
    /// CAS digest mismatch (exit 8).
    pub const REF_CAS_MISMATCH: u16 = 530;
    /// Two implementations did not complete the same deterministic replay (exit 8).
    pub const REF_REPLAY_MISMATCH: u16 = 531;
    /// Shadow data routed to public twin or another tenant (`ADR-FIELD-04`, `INV-FIELD-2`; exit 7).
    pub const REF_SHADOW_TO_TWIN_OR_TENANT: u16 = 705;
    /// Identity merge below grade B (`INV-TWIN-4`, `BD-040`; exit 3).
    pub const REF_MERGE_BELOW_B: u16 = 900;
    /// Site claim from a state, company or national fit (exit 3).
    pub const REF_AGGREGATE_FIT_CLAIM: u16 = 901;
    /// Rescinded or withheld vintage (HH RY2024+; exit 4).
    pub const REF_RESCINDED_VINTAGE: u16 = 902;
    /// Coordinate defect (placeholder, wrong sign, > 10 km apart) (exit 4).
    pub const REF_COORD_DEFECT: u16 = 903;
    /// Empty intersection of sources (both sets shown) (`INV-TWIN-1`; exit 4).
    pub const REF_EMPTY_INTERSECTION: u16 = 904;
    /// Closure-year outlier > 2200 (exit 4).
    pub const REF_CLOSURE_YEAR_OUTLIER: u16 = 905;
    /// t vs st vs cy conversion without a declared AUF set (`INV-TWIN-2`; exit 3).
    pub const REF_NO_AUF_CONVERSION: u16 = 906;
    /// Joined-site error scale applied to an unjoined or sub-threshold site as observed (`INV-TWIN-7`, `C021`; exit 3).
    pub const REF_JOINED_ERROR_TO_UNJOINED: u16 = 907;
    /// Regional capacity summed as independent across correlated expansions (`KA-WST-87`, `BD-047`; exit 3).
    pub const REF_CORRELATED_REGIONAL_SUM: u16 = 910;
}

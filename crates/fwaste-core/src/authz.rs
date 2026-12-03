//! Authorization, action classes, worlds, mandates, separation of duties and quarantine
//! (`BD-033`, `GATE-AUTH-01`; plan §43, ADR-AUTH-01..06; future home `fwaste-authz` at M2).
//!
//! Enforces:
//! - Every verb in `registries/verbs.toml` is classified into an explicit [`ActionClass`].
//! - Four worlds (`Sim`, `Replay`, `Shadow`, `Reality`): only `Sim` admits `SimCommit`; `Reality` admits
//!   `Read`, `EvidenceRequest`, `Prepare` and `ForecastRegister` only (ZERO modelled effects / actuators in
//!   `Shadow` or `Reality`: `INV-P3`, `FWASTE-REF-300`).
//! - A `Sim`, `Replay` or `Shadow` receipt NEVER satisfies a `Reality` guard (`FWASTE-REF-300`).
//! - Mandates bind `(desk, world, principal, allowed_verbs, exposure_limits, expires_at_secs)` (`FWASTE-REF-301`).
//! - Separation of duties (`ADR-AUTH-03`):
//!   - A score or receipt is NEVER authority (`FWASTE-REF-304`).
//!   - The principal who prepares NEVER approves (`FWASTE-REF-305`).
//! - Quarantine (`ADR-AUTH-04`): an action on a quarantined policy is refused until independent rerun
//!   (`FWASTE-REF-306`).

use crate::refusal::{RetryClass, registered_next};
use crate::registry;
use fwaste_wire::envelope::{
    Determinism, Envelope, ExitCode, FmtEnv1, NextAction, WireRefusal, World,
};
use fwaste_wire::noclaim::NoClaimFlags;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Appendix I authorization refusal codes (all exit 7 = NotAuthorized).
pub mod codes {
    /// World disallows the effect (Shadow/Reality actuation, or Sim/Replay/Shadow receipt used as Reality guard).
    pub const REF_WORLD_DISALLOWS: u16 = 300;
    /// Mandate scope, world, verb, expiry or exposure limit exceeded.
    pub const REF_MANDATE_EXCEEDED: u16 = 301;
    /// Score or receipt cited as authority (ADR-AUTH-03).
    pub const REF_SCORE_AS_AUTHORITY: u16 = 304;
    /// Same principal prepares and approves (ADR-AUTH-03).
    pub const REF_SELF_APPROVAL: u16 = 305;
    /// Action on a quarantined policy (ADR-AUTH-04).
    pub const REF_QUARANTINED_POLICY: u16 = 306;
}

/// Registry-backed authorization refusal (exit 7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthzRefusal {
    pub code: u16,
    pub cause: String,
    pub evidence: Vec<String>,
}

impl AuthzRefusal {
    pub fn new(code: u16, cause: impl Into<String>) -> Self {
        debug_assert!(
            registry::lookup(code).is_some(),
            "FWASTE-REF-{code:03} must be in fwaste_core::registry"
        );
        Self {
            code,
            cause: cause.into(),
            evidence: Vec::new(),
        }
    }

    pub fn with_evidence(mut self, line: impl Into<String>) -> Self {
        self.evidence.push(line.into());
        self
    }

    pub fn code_str(&self) -> String {
        format!("FWASTE-REF-{:03}", self.code)
    }

    pub fn exit(&self) -> ExitCode {
        let def = registry::lookup(self.code).expect("code in registry");
        ExitCode::from_code(def.exit).expect("valid exit code")
    }

    pub fn next(&self) -> NextAction {
        let def = registry::lookup(self.code).expect("code in registry");
        registered_next(def)
    }

    pub fn to_wire(&self) -> WireRefusal {
        WireRefusal {
            code: self.code_str(),
            exit: self.exit(),
            cause: self.cause.clone(),
            evidence: self.evidence.clone(),
            next: self.next(),
            retry: RetryClass::AfterInputChange.as_str().to_string(),
        }
    }

    pub fn envelope(&self, verb: &str, world: World, as_of: &str) -> Envelope {
        Envelope {
            fmt: FmtEnv1,
            ok: false,
            exit: self.exit(),
            verb: verb.to_string(),
            world,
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

impl fmt::Display for AuthzRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code_str(), self.cause)
    }
}

impl std::error::Error for AuthzRefusal {}

pub type AuthzResult<T> = Result<T, AuthzRefusal>;

/// The six ADR-AUTH-01 action classes (plan §43.2–43.3).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActionClass {
    /// Pure read / inspection / calculation / explanation with zero state writes.
    Read,
    /// Request to a human or the operator mirror; never a purchase or actuation.
    EvidenceRequest,
    /// Prepare a decision card, plan, or dry-run candidate without committing an effect.
    Prepare,
    /// Modelled business effect executed ONLY in `World::Sim` (never `Replay`, `Shadow` or `Reality`).
    SimCommit,
    /// Append-only prospective forecast registration (permitted in `Sim` and `Reality`, never `Replay` or `Shadow`).
    ForecastRegister,
    /// Digest-bound administrative / governance / quarantine action.
    Admin { digest: String },
}

impl ActionClass {
    /// True if this action class mutates modelled business state (`SimCommit`).
    pub fn is_sim_effect(&self) -> bool {
        matches!(self, ActionClass::SimCommit)
    }

    /// Check whether `world` admits this action class (`ADR-AUTH-02`, `INV-P3`, `GATE-AUTH-01`).
    pub fn permitted_in_world(&self, world: World) -> bool {
        match self {
            ActionClass::Read | ActionClass::EvidenceRequest | ActionClass::Prepare => true,
            ActionClass::SimCommit => world == World::Sim,
            ActionClass::ForecastRegister => matches!(world, World::Sim | World::Reality),
            ActionClass::Admin { .. } => world == World::Sim,
        }
    }
}

/// Desk identifier under a Charter (`ADR-AUTH-01`, §35).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeskKind {
    Collection,
    Disposal,
    Mrf,
    SpecialWaste,
    Mna,
    Treasury,
    Governance,
}

/// Exposure limit carried on a [`Mandate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExposureLimit {
    pub metric: String,
    /// Maximum allowed exposure in exact integer micro-USD (or scaled units).
    pub max_value: i128,
}

/// Mandate granted by a Charter to a desk/principal in one specific world (plan §43.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mandate {
    pub id: String,
    pub desk: DeskKind,
    pub world: World,
    pub principal: String,
    pub allowed_verbs: Vec<String>,
    pub exposure_limits: Vec<ExposureLimit>,
    /// Unix epoch seconds after which this mandate is expired.
    pub expires_at_secs: i64,
    pub granted_by: String,
    pub policy_id: String,
    pub policy_quarantined: bool,
}

/// Basis offered as authority for an action (`ADR-AUTH-03`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthorityBasis {
    CharterMandate,
    /// Offering a score or receipt as authority is always refused (`FWASTE-REF-304`).
    ScoreOrReceipt,
}

/// Full authorization request checked before every effect (`ADR-AUTH-01..04`).
#[derive(Debug, Clone)]
pub struct AuthzRequest<'a> {
    pub verb: &'a str,
    pub world: World,
    pub action_class: ActionClass,
    pub principal: &'a str,
    pub mandate: Option<&'a Mandate>,
    pub authority_basis: AuthorityBasis,
    /// Principal who prepared the proposal, when this step is an approval/commit (`ADR-AUTH-03`: must differ).
    pub prepared_by: Option<&'a str>,
    /// Optional exposure check `(metric, requested_value)` against the mandate's `exposure_limits`.
    pub requested_exposure: Option<(&'a str, i128)>,
    /// Current transaction time in Unix seconds.
    pub now_secs: i64,
    /// Optional receipt world offered to satisfy a `Reality` guard (non-Reality receipt refused with `FWASTE-REF-300`).
    pub receipt_world_for_reality_guard: Option<World>,
}

/// Proof of authorization returned when [`authorize`] admits the action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthzDecision {
    pub verb: String,
    pub world: World,
    pub action_class: ActionClass,
    pub principal: String,
    pub mandate_id: Option<String>,
}

/// Authorize one verb invocation under `ADR-AUTH-01..04` (`GATE-AUTH-01`).
///
/// Check order:
/// 1. Score or receipt cited as authority -> `FWASTE-REF-304` (exit 7).
/// 2. Sim/Replay/Shadow receipt offered to satisfy a Reality guard -> `FWASTE-REF-300` (exit 7).
/// 3. World disallows the action class (e.g. `SimCommit` or `Admin` in `Shadow`/`Reality`/`Replay`, or
///    `ForecastRegister` in `Replay`/`Shadow`) -> `FWASTE-REF-300` (exit 7).
/// 4. Quarantined policy -> `FWASTE-REF-306` (exit 7).
/// 5. Separation of duties: same principal prepares and approves -> `FWASTE-REF-305` (exit 7).
/// 6. Mandate scope, world, verb, expiry, digest-bound Admin check, and exposure limits -> `FWASTE-REF-301` (exit 7).
pub fn authorize(req: &AuthzRequest<'_>) -> AuthzResult<AuthzDecision> {
    // 1. A score or receipt is NEVER authority (ADR-AUTH-03 -> FWASTE-REF-304).
    if req.authority_basis == AuthorityBasis::ScoreOrReceipt {
        return Err(AuthzRefusal::new(
            codes::REF_SCORE_AS_AUTHORITY,
            format!(
                "verb {:?} offered a score or receipt as authority; a score or receipt is never authority (ADR-AUTH-03)",
                req.verb
            ),
        ));
    }

    // 2. A Sim, Replay or Shadow receipt NEVER satisfies a Reality guard (ADR-AUTH-02 -> FWASTE-REF-300).
    if req.world == World::Reality
        && let Some(rw) = req.receipt_world_for_reality_guard
        && rw != World::Reality
    {
        return Err(AuthzRefusal::new(
            codes::REF_WORLD_DISALLOWS,
            format!(
                "a {rw:?} receipt cannot satisfy a Reality guard for verb {:?} (ADR-AUTH-02)",
                req.verb
            ),
        ));
    }

    // 3. World capability boundary (INV-P3, GATE-AUTH-01 -> FWASTE-REF-300).
    if !req.action_class.permitted_in_world(req.world) {
        return Err(AuthzRefusal::new(
            codes::REF_WORLD_DISALLOWS,
            format!(
                "world {:?} disallows action class {:?} for verb {:?} (INV-P3 / ADR-AUTH-02)",
                req.world, req.action_class, req.verb
            ),
        ));
    }

    // Read-only actions without a mandate are permitted unless a quarantined mandate is attached.
    if matches!(req.action_class, ActionClass::Read) && req.mandate.is_none() {
        return Ok(AuthzDecision {
            verb: req.verb.to_string(),
            world: req.world,
            action_class: req.action_class.clone(),
            principal: req.principal.to_string(),
            mandate_id: None,
        });
    }

    // 4. Mandate presence for effectful / governed classes.
    let mandate = req.mandate.ok_or_else(|| {
        AuthzRefusal::new(
            codes::REF_MANDATE_EXCEEDED,
            format!(
                "verb {:?} ({:?}) requires an active Charter mandate",
                req.verb, req.action_class
            ),
        )
    })?;

    // 5. Quarantined policy blocks every governed action until independent rerun (ADR-AUTH-04 -> FWASTE-REF-306).
    if mandate.policy_quarantined {
        return Err(AuthzRefusal::new(
            codes::REF_QUARANTINED_POLICY,
            format!(
                "policy {:?} on mandate {:?} is quarantined; release requires an independent rerun (ADR-AUTH-04)",
                mandate.policy_id, mandate.id
            ),
        ));
    }

    // 6. Separation of duties: the principal who prepares NEVER approves (ADR-AUTH-03 -> FWASTE-REF-305).
    if let Some(preparer) = req.prepared_by
        && preparer.trim() == req.principal.trim()
    {
        return Err(AuthzRefusal::new(
            codes::REF_SELF_APPROVAL,
            format!(
                "principal {:?} prepared and attempted to approve verb {:?}; separation of duties forbids self-approval (ADR-AUTH-03)",
                req.principal, req.verb
            ),
        ));
    }

    // 7. Mandate principal, world, verb, expiry, Admin digest, and exposure limits (FWASTE-REF-301).
    if mandate.principal != req.principal {
        return Err(AuthzRefusal::new(
            codes::REF_MANDATE_EXCEEDED,
            format!(
                "mandate {:?} is granted to {:?}, not {:?}",
                mandate.id, mandate.principal, req.principal
            ),
        ));
    }
    if mandate.world != req.world {
        return Err(AuthzRefusal::new(
            codes::REF_MANDATE_EXCEEDED,
            format!(
                "mandate {:?} is scoped to world {:?}, not {:?}",
                mandate.id, mandate.world, req.world
            ),
        ));
    }
    if req.now_secs >= mandate.expires_at_secs {
        return Err(AuthzRefusal::new(
            codes::REF_MANDATE_EXCEEDED,
            format!(
                "mandate {:?} expired at {} (now={})",
                mandate.id, mandate.expires_at_secs, req.now_secs
            ),
        ));
    }
    if !mandate.allowed_verbs.iter().any(|v| v == req.verb) {
        return Err(AuthzRefusal::new(
            codes::REF_MANDATE_EXCEEDED,
            format!(
                "verb {:?} is outside mandate {:?} allowed verbs",
                req.verb, mandate.id
            ),
        ));
    }
    if let ActionClass::Admin { digest } = &req.action_class
        && (!digest.starts_with("sha256:") || digest.len() != 71)
    {
        return Err(AuthzRefusal::new(
            codes::REF_MANDATE_EXCEEDED,
            format!(
                "Admin verb {:?} requires a valid sha256:<64hex> bound digest (ADR-AUTH-01)",
                req.verb
            ),
        ));
    }
    if let Some((metric, amount)) = req.requested_exposure {
        let limit = mandate
            .exposure_limits
            .iter()
            .find(|l| l.metric == metric)
            .ok_or_else(|| {
                AuthzRefusal::new(
                    codes::REF_MANDATE_EXCEEDED,
                    format!(
                        "mandate {:?} grants no exposure limit for metric {metric:?}",
                        mandate.id
                    ),
                )
            })?;
        if amount > limit.max_value {
            return Err(AuthzRefusal::new(
                codes::REF_MANDATE_EXCEEDED,
                format!(
                    "requested exposure {amount} for {metric:?} exceeds mandate {:?} limit {}",
                    mandate.id, limit.max_value
                ),
            ));
        }
    }

    Ok(AuthzDecision {
        verb: req.verb.to_string(),
        world: req.world,
        action_class: req.action_class.clone(),
        principal: req.principal.to_string(),
        mandate_id: Some(mandate.id.clone()),
    })
}

/// Classify a verb id from `registries/verbs.toml` into its authoritative [`ActionClass`] (`GATE-AUTH-01`).
///
/// `commit` is `true` when the caller passes `--commit` on a two-phase prepare/commit verb (`quote.special`,
/// `route.rebalance`, `plan.propose`, etc.). Every verb in `registries/verbs.toml` MUST resolve to `Some(...)`.
pub fn classify_verb(verb_id: &str, commit: bool) -> Option<ActionClass> {
    // 1. Forecast registration (append-only Reality/Sim write; ADR-AUTH-02).
    if matches!(
        verb_id,
        "forecast.register"
            | "twin.forecast.register"
            | "field.study.register"
            | "shadow.study.register"
    ) {
        return Some(ActionClass::ForecastRegister);
    }

    // 2. Governance / Admin digest-bound mutations (Sim-only; never Reality/Shadow).
    if matches!(
        verb_id,
        "mandate.grant"
            | "mandate.revoke"
            | "quarantine.release"
            | "field.connector.grant"
            | "field.connector.revoke"
            | "policy.freeze"
            | "physics.promote"
            | "gym.release"
            | "robot-docs.gym.seal"
    ) {
        return Some(ActionClass::Admin {
            digest: String::new(),
        });
    }

    // 3. Evidence requests (human or operator mirror requests; never a purchase or actuation).
    if matches!(
        verb_id,
        "airspace.survey-ingest"
            | "gym.request"
            | "field.quarantine.map"
            | "twin.link.review"
            | "measure.plan"
    ) {
        return Some(ActionClass::EvidenceRequest);
    }

    // 4. Two-phase Prepare -> SimCommit modelled business decision verbs (ADR-AUTH-01/02).
    if matches!(
        verb_id,
        "quote.special"
            | "route.rebalance"
            | "route.remove"
            | "route.quote-stop"
            | "plan.propose"
            | "plan.reverse"
            | "decide.card"
            | "cell.build-plan"
            | "closure.plan"
            | "cover.plan"
            | "face.plan"
            | "fleet.pm-plan"
            | "fleet.replace"
            | "landfill.equipment.replace"
            | "leachate.haul-plan"
            | "mrf.contract"
            | "price.plan"
            | "service.redesign"
            | "incidents.recover"
            | "disposal.internalize"
            | "scrap.settle"
            | "world.open"
    ) {
        return Some(if commit {
            ActionClass::SimCommit
        } else {
            ActionClass::Prepare
        });
    }

    // 5. All remaining registered read/query/inspect/simulate/check verbs across every namespace in `registries/verbs.toml`.
    let prefix = verb_id.split('.').next()?;
    match prefix {
        "accept" | "acct" | "admit" | "airspace" | "ask" | "assure" | "capital" | "cell"
        | "charter" | "claim" | "close" | "closure" | "cnd" | "company" | "container"
        | "contract" | "covenant" | "cover" | "cust" | "decide" | "desk" | "disposal"
        | "doctor" | "effect" | "evidence" | "face" | "field" | "fleet" | "forecast" | "gate"
        | "geo" | "gym" | "hca" | "impact" | "incidents" | "job" | "labor" | "landfill"
        | "leachate" | "lfg" | "lift" | "mandate" | "market" | "measure" | "mrf" | "muni"
        | "obligations" | "org" | "owner" | "parcel" | "physics" | "plan" | "policy" | "price"
        | "quarantine" | "quote" | "receipt" | "recover" | "remote" | "replay" | "robot-docs"
        | "route" | "school" | "scope" | "scrap" | "service" | "set" | "shadow" | "site"
        | "source" | "stream" | "tax" | "ticket" | "triage" | "twin" | "units" | "wall"
        | "wastedb" | "world" | "xfer" => Some(ActionClass::Read),
        _ => None,
    }
}

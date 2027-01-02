//! Check the first admission from canonical payload bytes. The journal
//! observation precedes every retry, so a retry cannot supply a missing row.
use super::{Checked, INDEX, OCC, SITE, bytes, grant, hash, require};
use crate::digest;
use fwaste_core::time::TxTime;
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};

fn record() -> Value {
    json!({
        "estimand":"annual_disposal_t","subject":SITE,"horizon_start":"2099-01-01",
        "horizon_end":"2100-01-01","cut":INDEX,"dist":{"kind":"quantiles","points":[
            {"level":"0.1","value":"90"},{"level":"0.5","value":"120"},{"level":"0.9","value":"150"}]},
        "rule":{"kind":"crps"},"resolution_source":"ca.swis","publication_by":"2100-07-01",
        "target_vintage":{"kind":"first_release"},"model":"twin.intake.v1","baseline":"last_year",
        "purpose":"prospective"
    })
}

pub(super) fn pins() -> Checked<(String, String)> {
    let proposal = hash(
        &json!({"verb":"twin.forecast.register","run":"ledger","world":"sim",
        "occurrence":OCC,"record":record()}),
    )?;
    let plan = hash(&json!({"proposal":proposal,"principal":"reviewer","mandate":grant()}))?;
    let key = format!("{OCC}:{}", digest("effect-payload", &bytes(&record())?));
    Ok((plan, key))
}

#[derive(Default)]
pub(super) struct Admission {
    offered: Option<String>,
    committed: Option<(String, String)>,
}

impl Admission {
    pub(super) fn disconnect(&mut self, v: &Value) -> Checked<()> {
        let tx = v["journal"]["body"]["tx_time"]
            .as_i64()
            .ok_or("no registration clock")?;
        let stamp = TxTime::from_unix_seconds(tx)
            .to_rfc3339()
            .ok_or("invalid registration time")?;
        require(
            self.committed.is_none()
                && self.offered.as_ref().is_some_and(|t| t <= &stamp)
                && stamp.as_str() < "2099-01-01T00:00:00Z",
            "duplicate, early or late admission",
        )?;
        let payload = bytes(&record())?;
        let body = json!({"cell":"forecast-registry","fence":1,"kind":"forecast_registration","occurrence":OCC,
            "parents":[],"payload":{"digest":digest("effect-payload",&payload),"kind":"effect-payload","len":payload.len()},
            "prior":digest("state-root",b"genesis"),"seq":0,"tx_time":tx,
            "valid_start":"2099-01-01","valid_end":"2100-01-01","world":"sim"});
        let root = digest("state-root", &bytes(&body)?);
        require(
            *v == json!({"lost_exit":1,"journal":{"body":body,"root":root}}),
            "lost reply changed the first journal entry",
        )?;
        self.committed = Some((stamp, root));
        Ok(())
    }

    pub(super) fn response(&mut self, name: &str, env: &Envelope, r: &Value) -> Checked<()> {
        let (plan, key) = pins()?;
        let site = json!({"covers":"one_site","id":SITE,"scope":"synthetic","place":{"name":"Example 2000004",
            "state":"CA","county":"Test","location":{"lat_e6":42000000,"lon_e6":-74000000}}});
        let expected = matches!(name, "offer" | "retry").then_some(plan.as_str());
        require(
            env.plan_digest.as_deref() == expected,
            "wrong forecast plan",
        )?;
        if name == "offer" {
            require(
                self.offered.is_none()
                    && env.receipts.is_empty()
                    && *r
                        == json!({
                "kind":"report","phase":"plan","occurrence":OCC,"plan_digest":plan,"record":record(),
                "run":"ledger","world":"sim","site":site,"plan":{"admissions":[{"cell":"forecast-registry",
                "occurrence":OCC}],"effects":["forecast_registration"],"verbs":["twin.forecast.register"]}}),
                "mismatched registration preview",
            )?;
            self.offered = Some(env.as_of.clone());
            return Ok(());
        }
        let (stamp, root) = self
            .committed
            .as_ref()
            .ok_or("missing original journal observation")?;
        require(stamp <= &env.as_of, "response predates registration")?;
        let witness =
            json!({"seq":0,"root":root,"strength":{"kind":"local_sequence"},"tx_time":stamp});
        let rights = json!({"internal":{"allowed":true},"public":{"allowed":false,"refusal":"FWASTE-REF-216",
            "cause":format!("forecast {key} is witnessed only by LocalSequence; a public prospective claim needs an external anchor before 2099-01-01T00:00:00Z")}});
        if matches!(name, "witness" | "ledger") {
            return require(
                env.receipts.is_empty()
                    && *r
                        == json!({
                "kind":"report","count":1,"as_known_at":"head","forecasts":[{"forecast":key,"world":"sim",
                "record":record(),"may_back":rights,"resolutions":[],"witness":witness,
                "target":{"vintage":{"kind":"first_release"},"resolution_seqs":[],"state":"no_resolution",
                "unresolved_reason":null,"published_after_deadline":null,"retrieved_after_deadline":null,
                "deadline_passed":null,"admitted_after_deadline":null}}]}),
                "the single local forecast, its witness or prospective standing changed",
            );
        }
        require(
            env.receipts == [format!("cas:{key}")],
            "receipt does not identify the reviewed payload",
        )?;
        if name == "status" {
            return require(
                *r == json!({"kind":"report","run":"ledger","key":key,"status":"committed",
                "committed":true,"seq":0,"root":root,"record":{"seq":0,"occurrence":OCC,
                "cell":"forecast-registry","kind":"forecast_registration","world":"sim",
                "payload_digest":digest("effect-payload",&bytes(&record())?),
                "valid_start":"2099-01-01","valid_end":"2100-01-01","tx_time":stamp}}),
                "effect status is not the initial registration",
            );
        }
        require(
            name == "retry"
                && *r
                    == json!({"kind":"report","phase":"committed","plan_digest":plan,
            "run":"ledger","forecast":key,"occurrence":OCC,"seq":0,"root":root,"site":site,
            "witness":witness,"may_back":rights}),
            "retry changed the forecast, receipt or witness",
        )
    }
}

//! Rebuild the paired experiments from the six explicit orders. In a
//! one-point forecast CRPS is the absolute error. A second candidate
//! excludes the comparison before either observation can break the tie.
use super::{CUT, Checked, READS, bytes, data, digest, hash, require};
use serde_json::{Value, json};

const FIRST: i64 = 1_803_859_200; // 2027-03-01 UTC
const DAY: i64 = 86400;

struct Chain {
    root: String,
    keys: Vec<(u8, String)>,
    occurrences: std::collections::BTreeSet<u8>,
}

impl Chain {
    fn new() -> Self {
        Self {
            root: digest("state-root", b"genesis"),
            keys: Vec::new(),
            occurrences: std::collections::BTreeSet::new(),
        }
    }

    fn append(
        &mut self,
        id: u8,
        payload: &Value,
        parent: Option<&str>,
        tx: i64,
    ) -> Checked<String> {
        let seq = self.occurrences.len();
        require(
            self.occurrences.insert(id),
            "repeated occurrence in comparison history",
        )?;
        let occurrence = format!("{id:02x}").repeat(16);
        let content = bytes(payload)?;
        let d = digest("effect-payload", &content);
        let row = json!({"cell":"forecast-registry","fence":1,
            "kind":if parent.is_some() {"resolution"} else {"forecast_registration"},
            "occurrence":occurrence,"parents":parent.into_iter().collect::<Vec<_>>(),
            "payload":{"digest":d,"kind":"effect-payload","len":content.len()},
            "prior":self.root,"seq":seq,"tx_time":tx,"valid_start":"2027-02-01",
            "valid_end":"2027-03-01","world":"sim"});
        self.root = digest("state-root", &bytes(&row)?);
        Ok(format!("{occurrence}:{d}"))
    }

    fn register(&mut self, n: u8, tx: i64) -> Checked<()> {
        let mut v = data()?["record"].clone();
        v["purpose"] = json!("backtest");
        v["horizon_start"] = json!("2027-02-01");
        v["horizon_end"] = json!("2027-03-01");
        v["publication_by"] = json!("2027-03-15");
        v["dist"]["points"][0]["value"] = json!(n.to_string());
        if n != 110 {
            v["model"] = json!("ref");
            v["baseline"] = json!("naive");
        }
        let key = self.append(n, &v, None, tx)?;
        self.keys.push((n, key));
        Ok(())
    }
}

pub(super) fn check(name: &str, report: &Value) -> Checked<()> {
    let (tag, reader) = name.rsplit_once('-').ok_or("missing comparison reader")?;
    let (_, run, cut) = READS
        .iter()
        .copied()
        .find(|(label, _, _)| *label == tag)
        .ok_or("unexpected comparison run")?;
    let order: &[u8] = match run {
        "same" | "different" => &[110, 100],
        "same-rev" | "different-rev" => &[100, 110],
        "both" => &[110, 100, 130],
        "both-rev" => &[130, 100, 110],
        _ => return Err("unexpected registration order"),
    };
    let mut chain = Chain::new();
    for &n in order {
        chain.register(n, FIRST)?;
    }
    let different = run.starts_with("different");
    for (n, key) in chain.keys.clone() {
        let value = if n == 100 && different { "101" } else { "100" };
        let payload = json!({"forecast":key,"outcome":{"kind":"value","value":value},
            "vintage":{"kind":"first_release"},"published":FIRST+DAY,"retrieved":FIRST+2*DAY});
        chain.append(n + 64, &payload, Some(&key), FIRST + 3 * DAY)?;
    }
    if tag == "same-added" {
        chain.register(130, FIRST + 4 * DAY)?;
    }
    // Each resolution was committed in registration order. Sorting
    // candidate keys must retain the corresponding resolution identities.
    let mut claims: Vec<_> = chain
        .keys
        .iter()
        .enumerate()
        .map(|(i, (n, key))| {
            (
                *n,
                key.as_str(),
                (i < order.len()).then_some(order.len() + i),
            )
        })
        .collect();
    claims.sort_unstable();
    let model = claims[1];
    let candidates: Vec<_> = claims.iter().filter(|(n, _, _)| *n != 110).collect();
    let reason = if candidates.len() != 1 {
        Some("duplicate_baseline")
    } else if different {
        Some("different_observation")
    } else {
        None
    };
    let valid = reason.is_none();
    let pairs = usize::from(valid);
    let model_loss = 110_i32.abs_diff(100);
    let baseline_loss = 100_i32.abs_diff(100);
    let ratio = |n: u32| json!({"num":n.to_string(),"den":"1"});
    let exact = valid.then(|| ratio(model_loss - baseline_loss));
    let display = format!("{model_loss}.000000000000000000");
    let paired = valid.then(|| {
        json!({"published":FIRST+DAY,"outcome":{"kind":"value","value":"100"},
        "model":ratio(model_loss),"baseline":ratio(baseline_loss)})
    });
    let rec = &data()?["record"];
    let observation = json!({"forecast":model.1,"subject":rec["subject"],
        "horizon_start":"2027-02-01","horizon_end":"2027-03-01","cut":rec["cut"],
        "publication_by":"2027-03-15","resolutions":[model.2],
        "baselines":candidates.iter().map(|c|c.1).collect::<Vec<_>>(),
        "baseline_resolutions":candidates.iter().filter_map(|c|c.2).collect::<Vec<_>>(),
        "excluded":reason,"paired_loss":paired,"excess":exact});
    let comparison = json!({"model":"model","baseline":"ref","vintage":{"kind":"first_release"},
        "basis":{"world":"sim","purpose":"backtest","estimand":rec["estimand"],
            "resolution_source":rec["resolution_source"],"target_vintage":rec["target_vintage"],
            "rule":rec["rule"],"support":{"kind":"quantiles","levels":["0.5"]}},
        "observations":[observation],"scored":1,"unresolved":0,"ambiguous_resolutions":0,
        "infinite":0,"not_computable":0,"pairs":pairs,"mean_score":ratio(model_loss),"mean_excess":exact});
    if reader == "table" {
        let row = json!({"model":"model","baseline":"ref","rule":"crps","vintage":"first_release",
            "orientation":"lower_is_better","scored":1,"infinite":0,"unresolved":0,"not_computable":0,
            "prospective":0,"backtest":1,"mean_score":display,"paired_with_baseline":pairs,
            "mean_excess_over_baseline":valid.then_some(&display),"comparison":comparison});
        return require(
            *report
                == json!({"kind":"report","scope":"per_model_single_ledger","as_known_at":cut,
            "run":run,"model_filter":"model","vintage_filter":"first_release","count":1,"rows":[row]}),
            "wrong comparison, losses or leaderboard membership",
        );
    }
    let breach = json!({"state":"breached","pairs":1,"mean_excess":display});
    let restricted = run.starts_with("same");
    let status = if valid {
        breach.clone()
    } else {
        json!({"state":"insufficient","pairs":0})
    };
    let prior = restricted.then(|| json!({"as_known_at":CUT,"status":breach}));
    let monitor = &data()?["monitor"];
    let message = if valid {
        "Known claims from this model must be demoted to estimated with wider intervals until recalibration and registration. This read changes no claims."
    } else if restricted {
        "The earlier breach still applies to this model. Read its claims with the same monitor and justified wider bounds until recalibration and a new registration."
    } else {
        "Too few scored pairs to test the threshold. This read changes no claims."
    };
    require(
        reader == "monitor"
            && *report
                == json!({
                    "kind":"report","monitor":monitor,"monitor_pin":hash(monitor)?,
                    "as_known_at":cut,"ledger_root":chain.root,"status":status,
                    "comparisons":[comparison],"first_breach":prior,"recalibration_required":restricted,
                    "consequence":message,"claim_policy":{"read_only":true,
                        "demote_known_at_this_cut":restricted,"widen_intervals_at_this_cut":restricted}
                }),
        "wrong monitor pairing, evidence prefix or historical restriction",
    )
}

#[test]
fn a_resolution_cannot_also_identify_the_later_rival() {
    let mut history = Chain::new();
    history.register(100, FIRST).unwrap();
    let key = history.keys[0].1.clone();
    history
        .append(130, &json!({"forecast": key}), Some(&key), FIRST + 3 * DAY)
        .unwrap();
    let prior = history.root.clone();
    assert_eq!(
        history.register(130, FIRST + 4 * DAY),
        Err("repeated occurrence in comparison history")
    );
    assert_eq!(history.root, prior);
    assert_eq!(history.keys.len(), 1);
}

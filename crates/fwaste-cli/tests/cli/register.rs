//! `fwaste twin forecast register`: a forecast about one landfill of the synthetic federal index, registered in a real
//! ledger once, however often it is sent.
use super::site::flags;
use super::{Scratch, argv_of, cmd_argvs, fresh, fwaste, why};
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};

struct Desk {
    dir: Scratch,
    mandate: String,
    ledger: String,
}

impl Desk {
    fn open(name: &str) -> Desk {
        let dir = fresh(name);
        let mandate = dir.0.join("mandate.json");
        let given = json!({"id":"mandate.twin","desk":"disposal","world":"sim","principal":"agent-twin",
            "allowed_verbs":["forecast.register","twin.forecast.register"],"exposure_limits":[],
            "expires_at_secs":4_102_444_800i64,"granted_by":"charter.lead","policy_id":"policy.v1",
            "policy_quarantined":false});
        std::fs::write(&mandate, given.to_string()).unwrap();
        Desk {
            mandate: mandate.to_str().unwrap().into(),
            ledger: dir.0.join("ledger").to_str().unwrap().into(),
            dir,
        }
    }

    /// Writes a forecast of next year's intake at one site, with `change` laid over it.
    fn record(&self, name: &str, change: Value) -> String {
        let mut rec = json!({"estimand":"annual_disposal_t","subject":"hh:1000002","horizon_start":"2099-01-01",
            "horizon_end":"2100-01-01","cut":flags()[3],"dist":{"kind":"quantiles","points":[
                {"level":"0.10","value":"410000"},{"level":"0.50","value":"455000"},
                {"level":"0.90","value":"498000"}]},
            "rule":{"kind":"crps"},"resolution_source":"ca.swis","publication_by":"2100-07-01",
            "target_vintage":{"kind":"first_release"},"model":"twin.intake.v1","baseline":"last_year",
            "purpose":"prospective"});
        for (k, v) in change.as_object().unwrap() {
            rec[k] = v.clone();
        }
        let file = self.dir.0.join(format!("{name}.json"));
        std::fs::write(&file, rec.to_string()).unwrap();
        file.to_str().unwrap().into()
    }

    fn send(&self, step: &str, args: &[&str], expected: i32) -> Envelope {
        let mut argv = vec!["--principal", "agent-twin", "--mandate", &self.mandate];
        argv.extend_from_slice(args);
        let (exit, env) = fwaste(step, &argv);
        assert_eq!(exit, expected, "{step}: {}", why(&env));
        env
    }

    /// A printed action must run verbatim in a fresh process with no hidden prefix.
    fn follow(&self, step: &str, args: &[&str]) -> Envelope {
        assert!(args.windows(2).any(|a| a == ["--principal", "agent-twin"]));
        assert!(
            args.windows(2)
                .any(|a| a == ["--mandate", self.mandate.as_str()])
        );
        let (exit, env) = fwaste(step, args);
        assert_eq!(exit, 0, "{step}: {}", why(&env));
        env
    }

    fn plan(&self, step: &str, record: &str, expected: i32) -> Envelope {
        let index = flags();
        let mut argv = vec!["--plan", "twin", "forecast", "register"];
        argv.extend(index[..4].iter().map(String::as_str));
        argv.extend(["--run", &self.ledger, "--record", record]);
        self.send(step, &argv, expected)
    }

    fn held(&self) -> Vec<Value> {
        let (exit, env) = fwaste("held", &["forecast", "show", &self.ledger]);
        assert_eq!(exit, 0, "{}", why(&env));
        let report = env.result.unwrap();
        report["forecasts"].as_array().unwrap().clone()
    }
}

#[test]
fn a_landfill_forecast_is_registered_once_across_a_lost_reply() {
    let desk = Desk::open("twin-register");
    let record = desk.record("intake", json!({}));
    let planned = desk.plan("plan", &record, 0);
    assert!(!desk.dir.0.join("ledger").exists(), "a plan writes nothing");
    let report = planned.result.as_ref().unwrap();
    assert_eq!(report["site"]["id"], "hh:1000002");
    assert_eq!(report["site"]["scope"], "synthetic");
    assert_eq!(report["site"]["covers"], "one_site");
    assert_eq!(report["plan"]["verbs"], json!(["twin.forecast.register"]));

    // The command it offers next is the commit, and it runs as given.
    let next = cmd_argvs(&planned);
    let commit = argv_of(&next[0]);
    let first = desk.follow("commit", &commit).result.unwrap();
    assert_eq!(first["phase"], "committed");
    assert_eq!(first["site"], report["site"]);
    // The reply is lost, and the command is sent again.
    let second = desk.follow("commit-again", &commit).result.unwrap();
    for field in ["forecast", "occurrence", "seq", "root"] {
        assert_eq!(first[field], second[field], "{field}");
    }
    // Sent through the general command, it is still the same forecast.
    let general = ["forecast", "register", "--run", &desk.ledger, "--record"];
    let argv = [&["--plan"], &general[..], &[&record]].concat();
    let next = cmd_argvs(&desk.send("general-plan", &argv, 0));
    let third = desk.follow("general-commit", &argv_of(&next[0]));
    assert_eq!(third.result.unwrap()["forecast"], first["forecast"]);

    let held = desk.held();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0]["forecast"], first["forecast"]);
    assert_eq!(held[0]["record"]["subject"], "hh:1000002");
    // Nobody outside has witnessed when it was made, so it cannot be claimed in public as a forecast.
    assert_eq!(first["may_back"]["internal"]["allowed"], true);
    assert_eq!(first["may_back"]["public"]["allowed"], false);
    assert_eq!(first["may_back"]["public"]["refusal"], "FWASTE-REF-216");
}

#[test]
fn a_twin_forecast_names_one_site_keeps_its_range_and_can_be_scored() {
    let desk = Desk::open("twin-register-refused");
    let one = json!([{"level":"0.50","value":"455000"}]);
    let same = json!([{"level":"0.10","value":"455000"},{"level":"0.90","value":"455000.0"}]);
    let refused = [
        (
            "one-number",
            json!({"dist":{"kind":"quantiles","points":one}}),
            3,
            "FWASTE-REF-230",
        ),
        (
            "no-width",
            json!({"dist":{"kind":"quantiles","points":same}}),
            3,
            "FWASTE-REF-230",
        ),
        (
            "certain",
            json!({"dist":{"kind":"categorical","probabilities":[{"category":"open","p":"1"},{"category":"shut","p":"0"}]},
                "rule":{"kind":"brier"}}),
            3,
            "FWASTE-REF-230",
        ),
        (
            "withheld-release",
            json!({"resolution_source":"epa.ghgrp_hh_tt"}),
            4,
            "FWASTE-REF-902",
        ),
    ];
    for (name, change, exit, code) in refused {
        let env = desk.plan(name, &desk.record(name, change), exit);
        assert_eq!(env.refusals[0].code, code, "{name}");
    }
    // A pilot index is not the country, and no fit to a state or a company is a site.
    for subject in ["national", "state:TX", "hh:9999999", "lmop:1000002"] {
        let env = desk.plan(
            subject,
            &desk.record("subject", json!({"subject": subject})),
            2,
        );
        assert!(why(&env).contains("one landfill"), "{}", why(&env));
    }
    let other = json!({"cut": format!("sha256:{}", "0".repeat(64))});
    let env = desk.plan("other-index", &desk.record("other", other), 2);
    assert!(why(&env).contains("forecast again"), "{}", why(&env));

    // A year EPA did publish can still be tested after the fact.
    let past = json!({"purpose":"backtest","resolution_source":"epa.ghgrp_hh_tt","horizon_start":"2023-01-01",
        "horizon_end":"2024-01-01","publication_by":"2024-12-31"});
    desk.plan("backtest", &desk.record("past", past), 0);
    assert!(!desk.dir.0.join("ledger").exists(), "no plan writes");
}

#[test]
fn only_a_mandate_registers_a_twin_forecast() {
    let desk = Desk::open("twin-register-authz");
    let record = desk.record("intake", json!({}));
    let index = flags();
    let mut argv = vec!["--plan", "twin", "forecast", "register"];
    argv.extend(index[..4].iter().map(String::as_str));
    argv.extend(["--run", &desk.ledger, "--record", &record]);
    let (exit, env) = fwaste("no-mandate", &argv);
    assert_eq!(exit, 7, "{}", why(&env));
    let shadow = [&["--world", "shadow"], &argv[..]].concat();
    let env = desk.send("shadow", &shadow, 7);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-300");
    assert!(!desk.dir.0.join("ledger").exists());
}

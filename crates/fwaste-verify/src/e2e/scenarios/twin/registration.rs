//! Ordered command and action contract. There are no shell metacharacters
//! in these particular operands, so argv and a space-delimited command agree.
use super::{
    CASES, Checked, EARLY, INDEX, LATE, OCC, SET, SITE, STATE, card_pin, descriptor, forecast,
};
use serde_json::{Value, json};

const WHO: &str = "fwaste --principal reviewer --mandate grant.json";
const OBSERVE: &str = "cargo test -j 1 --locked -p fwaste-cli --test installed_twin -- --exact investigate_and_reopen --nocapture --test-threads 1";

fn step(name: &str, verb: &str, command: &str) -> Value {
    json!({"bead":"BD-038","step":name,"verb":(!verb.is_empty()).then_some(verb),
        "command":command,"exit_code":0,"refusal_codes":[],"next_actions":[]})
}

fn next(mut row: Value, command: &str, why: &str) -> Value {
    let args: Vec<_> = command.split_ascii_whitespace().collect();
    row["next_actions"] = json!([{"kind":"cmd","argv":args,"why":why}]);
    row
}

fn deny(name: &str, verb: &str, command: &str) -> Value {
    let mut row = next(
        step(name, verb, command),
        "fwaste mandate show",
        "`fwaste mandate show`",
    );
    row["exit_code"] = json!(7);
    row["refusal_codes"] = json!(["FWASTE-REF-301"]);
    row
}

fn read(name: &str, verb: &str, cut: &str) -> Value {
    let words = verb.replace('.', " ");
    let id = if verb == "twin.conflict.show" {
        format!(" {SET}")
    } else {
        String::new()
    };
    step(
        name,
        verb,
        &format!(
            "fwaste {words}{id} --index index.json --pin {INDEX} --cards cards.json --cards-pin {STATE} --as-of {cut}"
        ),
    )
}

fn publish(rows: &mut Vec<Value>, name: &str, cut: &str, replay: &str) {
    let old = if cut == EARLY {
        "absent"
    } else {
        card_pin(EARLY)
    };
    let base = format!(
        "fwaste twin card export {SITE} --cards cards.json --cards-pin {STATE} --index index.json --out card.json"
    );
    let write = format!("{base} --out-pin {old} --pin {INDEX} --as-of {cut}");
    let verb = "twin.card.export";
    rows.push(next(step(&format!("{name}-plan"),verb,&format!("{base} --pin {INDEX} --as-of {cut} --plan")),
        &write, "Write this redacted card if the inputs and destination still match the preview. Compare the digest before sharing."));
    if cut == LATE {
        rows.extend([
            step("interrupt", "", OBSERVE),
            read("after-queue", "twin.tasks", LATE),
            read("after-contradictions", "twin.contradictions", LATE),
            step(
                "reopen",
                "twin.link.stats",
                &format!("{replay} --as-of {LATE}"),
            ),
        ]);
    }
    let show = format!(
        "fwaste twin conflict show {SET} --index index.json --pin {INDEX} --cards cards.json --cards-pin {STATE} --as-of {cut}"
    );
    rows.push(next(
        step(name, verb, &write),
        &show,
        "read the state evidence that the file leaves out",
    ));
}

pub(in crate::e2e::scenarios) fn steps() -> Checked<Vec<Value>> {
    let base = format!("--index index.json --pin {INDEX}");
    let stats = format!("twin link stats {base}");
    let review = "twin.link.review";
    let links = "twin.link.stats";
    let mut rows = vec![
        read("cohort", "twin.bench.plan", EARLY),
        read("observed", "twin.bench", EARLY),
        read("contradictions", "twin.contradictions", EARLY),
        read("queue", "twin.tasks", EARLY),
        read("inspect", "twin.conflict.show", EARLY),
        step("links", links, &format!("fwaste {stats} --as-of {EARLY}")),
        step(
            "empty",
            links,
            &format!("fwaste {stats} --state TX --as-of {EARLY}"),
        ),
        step(
            "tie",
            review,
            &format!(
                "fwaste twin link review {} --relation {base} --as-of {EARLY}",
                CASES[0].1
            ),
        ),
    ];
    let mut replay = String::new();
    for (name, edge, disposition) in CASES {
        let choice = descriptor(name)?;
        let pin = choice["digest"]
            .as_str()
            .ok_or("missing Sim choice digest")?;
        let request = format!(
            "twin link review {edge} --disposition {disposition} --index index.json --out {name}.json --pin {INDEX} --relation"
        );
        let save = format!("{request} --review-pin {pin} --as-of {EARLY}");
        let apply = format!("{WHO} {save}");
        let view = format!("{stats} --review {name}.json --review-pin {pin}");
        let show = format!("{WHO} {view} --as-of {EARLY}");
        rows.push(next(step(&format!("{name}-plan"),review,&format!("{WHO} {request} --as-of {EARLY} --plan")),
            &apply,"Save this local Sim choice at a new path or reopen its exact copy. No source records change."));
        let write = |label| {
            next(
                step(label, review, &apply),
                &show,
                "Compare the submitted Sim choice with the original review queue and reported mass.",
            )
        };
        if name == "assign" {
            rows.push(deny("unapproved", review, &format!("fwaste {save}")));
            rows.push(write(name));
            rows.push(write("repeat"));
        } else {
            rows.push(write(name));
        }
        rows.push(step(&format!("{name}-stats"), links, &show));
        if name == "assign" {
            replay = format!("fwaste --world replay {view}");
            rows.push(step(
                "other-reader",
                links,
                &format!("{replay} --as-of {EARLY}"),
            ));
        }
    }
    publish(&mut rows, "initial", EARLY, &replay);
    rows.extend([
        read("initial-read", "twin.conflict.show", EARLY),
        read("revised", "twin.bench", LATE),
        read("new-queue", "twin.tasks", LATE),
        read("new-contradictions", "twin.contradictions", LATE),
    ]);
    publish(&mut rows, "replace", LATE, &replay);
    let (plan, key) = forecast::pins()?;
    let register = "twin.forecast.register";
    let args = format!(
        "twin forecast register {base} --run ledger --record forecast.json --occurrence {OCC}"
    );
    let commit = format!("{WHO} --commit {plan} {args}");
    let show = format!("{WHO} forecast show ledger --forecast {key}");
    rows.extend([
        read("settled", "twin.conflict.show", LATE),
        read("historical", "twin.tasks", EARLY),
        step(
            "original-links",
            links,
            &format!("fwaste {stats} --as-of {EARLY}"),
        ),
        step("files", "", OBSERVE),
        deny("no-authority", register, &format!("fwaste --plan {args}")),
        next(
            step("offer", register, &format!("{WHO} --plan {args}")),
            &commit,
            "Commit the reviewed forecast plan after checking the authority and inputs.",
        ),
        step("disconnect", "", OBSERVE),
        next(
            step("retry", register, &commit),
            &show,
            "Inspect the committed forecast registration and its witness.",
        ),
        step("witness", "forecast.show", &show),
        step(
            "ledger",
            "forecast.show",
            &format!("{WHO} forecast show ledger"),
        ),
        step(
            "status",
            "effect.status",
            &format!("{WHO} effect status {key} --run ledger"),
        ),
    ]);
    Ok(rows)
}

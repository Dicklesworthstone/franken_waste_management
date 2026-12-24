//! The two consumers must run the same 37 offers in order. The Python proposal
//! computes these boundaries with fractions, including half-hundredth root comparisons.
//! The offline reader checks the reviewed inventory without executing the proposal.

use fwaste_wire::envelope::{Determinism, Envelope, World};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
enum Advice {
    Accept,
    Counter,
    Tie,
    Endpoint,
    Density,
    Joint,
    Life(&'static str),
    Invalid,
    Unapproved,
}

use Advice::{Accept, Counter, Density, Endpoint, Invalid, Joint, Life, Tie, Unapproved};

// (case, first profitable price if a counter is due, supported next action).
// The price in a case name is the *offered* price in whole cents.
const CASES: [(&str, &str, Advice); 37] = [
    ("e124", "61.78", Life("13.18")),
    ("flat-8499", "85.01", Counter),
    ("flat-8500", "85.01", Tie),
    ("flat-8501", "", Accept),
    ("density-4499", "85.01", Counter),
    ("density-4500", "85.01", Endpoint),
    ("density-7000", "85.01", Density),
    ("density-8499", "85.01", Density),
    ("density-8500", "85.01", Endpoint),
    ("density-8501", "", Accept),
    ("normal-3021", "61.78", Counter),
    ("normal-3022", "61.78", Life("19.99")),
    ("normal-6177", "61.78", Life("8.00")),
    ("normal-6178", "", Accept),
    ("common-8499", "85.01", Counter),
    ("common-8500", "85.01", Tie),
    ("common-8501", "", Accept),
    ("today-4851", "90.61", Counter),
    ("today-4852", "90.61", Life("10.00")),
    ("today-9059", "90.61", Life("0.00")),
    ("today-9060", "90.61", Endpoint),
    ("today-9061", "", Accept),
    ("term-8499", "85.01", Counter),
    ("term-8500", "85.01", Tie),
    ("term-8501", "", Accept),
    ("tail-500", "4005.01", Counter),
    ("tail-501", "4005.01", Life("57.81")),
    ("tail-400500", "4005.01", Life("0.00")),
    ("tail-400501", "", Accept),
    ("tiny-1", "", Accept),
    ("wide-2456", "51.72", Counter),
    ("wide-2457", "51.72", Joint),
    ("wide-5171", "51.72", Joint),
    ("wide-5172", "", Accept),
    ("zero-value", "", Invalid),
    ("unapproved", "", Unapproved),
    ("restored", "61.78", Life("13.18")),
];

fn actions(advice: Advice, price: &str) -> Vec<Value> {
    let mut next = Vec::new();
    let mut human = |why: &str| next.push(json!({"kind":"human","argv":[],"why":why}));
    match advice {
        Accept | Counter => {}
        Tie => human(
            "The offer breaks even throughout the stated ranges. Review the price before deciding.",
        ),
        Endpoint => human(
            "An endpoint breaks even. The stated range does not contain both a strict gain and a strict loss.",
        ),
        Density => human(
            "The sign depends on placed density. Verify the tons per cubic yard and quote again.",
        ),
        Joint => human(
            "Check placed density and remaining life together. Quote again with the supported bounds.",
        ),
        Life(t) => human(&format!(
            "Check remaining life against T* = {t} yr. The displayed threshold is rounded. Requote with the supported bounds."
        )),
        Invalid => human("\"displaced_contribution_per_cy\" is positive"),
        Unapproved => human(
            "Ask the authorized waste acceptance reviewer for a determination on this profile. Only if approved, enter the approval reference in determination and request a new quote. A quote cannot approve waste.",
        ),
    }
    if !price.is_empty() {
        human(&format!(
            "Counter at ${price}/st or more for positive net value across every stated life and density."
        ));
    }
    next
}

/// Every approved run has the full reviewed order. A native-only diagnostic can
/// populate this table but cannot satisfy the runner's 74-step selection.
#[derive(Default)]
pub(in crate::e2e) struct QuotePairs(BTreeMap<String, [u8; 32]>);

impl QuotePairs {
    pub(in crate::e2e) fn check(
        &mut self,
        step: &str,
        mut env: Envelope,
    ) -> Result<(), &'static str> {
        const CUT: &str = "2026-12-19T00:00:00Z";
        let (consumer, name) = step.split_once('-').ok_or("missing quote consumer")?;
        let &(_, price, advice) = CASES
            .iter()
            .find(|row| row.0 == name)
            .ok_or("unknown offer")?;
        if env.world != World::Sim
            || env.determinism != Determinism::Bitwise
            || env.principal.is_some()
            || env.mandate.is_some()
            || env.plan_digest.is_some()
            || !env.receipts.is_empty()
            || env.ok != env.result.is_some()
        {
            return Err("expected a read-only Sim quote or an error without a card");
        }
        if let Some(card) = &env.result {
            let cents = match name {
                "e124" | "restored" => 4500,
                _ => name
                    .split_once('-')
                    .and_then(|(_, n)| n.parse::<u32>().ok())
                    .ok_or("invalid offer price")?,
            };
            let offer = format!("{}.{:02}", cents / 100, cents % 100);
            let (verdict, action) = match advice {
                Accept => ("robust_accept", Some("accept")),
                Counter => ("robust_reject", Some("reject")),
                _ => ("indeterminate", None),
            };
            if card["card"] != "special_waste_acceptance"
                || card["profile"] != "prof-0091"
                || card["inputs"]["price_per_st"]
                    != offer.trim_end_matches('0').trim_end_matches('.')
                || card["verdict"] != verdict
                || card.get("action") != Some(&json!(action))
                || (!price.is_empty() && card["first_profitable_price_per_st"] != price)
            {
                return Err("quote card, verdict, action or profitable counter differs");
            }
        }
        // WASI reads its wall clock. Replace just that validated field for
        // comparison. Each original byte digest was already checked separately.
        match consumer {
            "cli" if env.as_of == CUT => {}
            "wasm" => env.as_of = CUT.to_owned(),
            _ => return Err("wrong quote consumer or native cut"),
        }
        let normalized = env.to_canonical_bytes().map_err(|_| "invalid quote")?;
        let hash: [u8; 32] = Sha256::digest(normalized).into();
        if consumer == "cli" {
            self.0.insert(name.to_owned(), hash);
        } else if self.0.remove(name) != Some(hash) {
            return Err("the browser quote differs from the original native response");
        }
        Ok(())
    }
}

pub(super) fn steps() -> Vec<Value> {
    let mut rows = Vec::with_capacity(2 * CASES.len());
    for (kind, command) in [
        (
            "cli",
            "fwaste quote special --profile /dev/stdin --as-of 2026-12-19T00:00:00Z --json",
        ),
        ("wasm", "bun tests/e2e/bd-238/wasm.ts"),
    ] {
        for (name, price, advice) in CASES {
            let mut row = json!({
                "bead": "BD-238", "step": format!("{kind}-{name}"), "verb": "quote.special",
                "command": format!("python3 -I -B tests/e2e/bd-238/replay.py --input {name} | {command}"),
                "exit_code": 0, "refusal_codes": [], "next_actions": actions(advice, price),
            });
            match advice {
                Invalid => {
                    row["exit_code"] = json!(2);
                    row["usage_error"] = json!(true);
                }
                Unapproved => {
                    row["exit_code"] = json!(3);
                    row["refusal_codes"] = json!(["FWASTE-REF-808"]);
                }
                _ => {}
            }
            rows.push(row);
        }
    }
    rows
}

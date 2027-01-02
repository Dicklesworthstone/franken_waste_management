//! A caller can save one conditional site assignment for investigation.
//! A pin identifies the exact file. It is not a witness or an identity approval.
use super::Link;
use crate::grammar::Call;
use crate::local_file::{LARGEST, destination, digest, put, standing};
use crate::run::{ReadContext, context_action, envelope, is_sha256_digest, repeat_action, usage};
use fwaste_core::{RefCode, Refusal};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction, check_as_of};
use fwaste_wire::site::Index;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

const FORMAT: &str = "fwaste-link-review-v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Disposition {
    Assign,
    Withhold,
}

/// The release pin binds every coordinate and filing. Include both sides of
/// the choice so a reader can see all alternatives without trusting a label.
#[derive(PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Review {
    format: String,
    world: String,
    scope: String,
    index_digest: String,
    source_cut: String,
    mandate_digest: String,
    edge: String,
    alternatives: Vec<String>,
    pub(super) reporter: String,
    disposition: Disposition,
}

impl Review {
    fn for_link(
        link: &Link<'_>,
        index: &Index,
        pin: &str,
        cut: &str,
        mandate_digest: String,
        disposition: Disposition,
    ) -> Option<Self> {
        // A tie alone is eligible. No choice can clear a distance defect,
        // a missing location or disagreement about the state of this edge.
        if link.rivals.is_empty()
            || link.defect()
            || link.meters.is_none()
            || link.from.place.state != link.to.place.state
            || !is_sha256_digest(&mandate_digest)
            || check_as_of(cut).is_err()
            || cut < index.hh_at.as_str()
            || cut < index.lmop_at.as_str()
        {
            return None;
        }
        Some(Self {
            format: FORMAT.into(),
            world: "sim".into(),
            scope: index.scope.clone(),
            index_digest: pin.into(),
            source_cut: cut.into(),
            mandate_digest,
            edge: link.id(),
            alternatives: link.rivals.clone(),
            reporter: link.reporter.to_owned(),
            disposition,
        })
    }

    pub(super) fn assigns(&self) -> bool {
        self.disposition == Disposition::Assign
    }

    fn descriptor(&self, path: &str, pin: &str) -> Value {
        json!({"file":path,"digest":pin,"scenario":self,"certified":false,"source_records_changed":false})
    }
}

pub(crate) fn saving(call: &Call) -> bool {
    call.verb.id == "twin.link.review"
        && ["--disposition", "--out", "--review-pin"]
            .iter()
            .any(|f| call.has(f))
}

fn mismatch(verb: &str, cut: &str, why: &str) -> Box<Envelope> {
    let mut env = Refusal::new(RefCode::Ref530, why).envelope(verb, cut);
    env.next_actions.push(NextAction::human(why));
    Box::new(env)
}

pub(super) fn save(
    call: &Call,
    context: ReadContext<'_>,
    link: &Link<'_>,
    index: &Index,
    report: &mut Value,
) -> Result<(), Box<Envelope>> {
    let verb = call.verb.id;
    let cut = context.as_of;
    let bad = |why: &str| Box::new(usage(verb, cut, why.into(), Vec::new()));
    let choice = match call.flag("--disposition") {
        Some("assign") => Disposition::Assign,
        Some("withhold") => Disposition::Withhold,
        _ => {
            return Err(bad(
                "Use --disposition assign or withhold with --out FILE and --plan.",
            ));
        }
    };
    let out = call
        .flag("--out")
        .ok_or_else(|| bad("Choose a new local --out FILE and run --plan."))?;
    let mandate = context
        .mandate
        .ok_or_else(|| bad("Pass the authorized Sim review mandate."))?;
    let grant = to_canonical_bytes(mandate).map_err(|_| bad("Use a canonical Sim mandate."))?;
    let review = Review::for_link(
        link, index, call.flag("--pin").expect("required index pin"), cut, digest(&grant), choice,
    ).ok_or_else(|| bad("Select a tied edge with both points in the same state and at most 10 km apart. Use twin link stats to inspect the queue."))?;
    let bytes = to_canonical_bytes(&review).map_err(|_| bad("Use a canonical review request."))?;
    if bytes.len() as u64 > LARGEST {
        return Err(bad(
            "The review exceeds 1 MiB. Check the number of listings for this reporter.",
        ));
    }
    let pin = digest(&bytes);
    match call.flag("--review-pin") {
        Some(value) if value != pin => {
            return Err(mismatch(
                verb,
                cut,
                "The assignment, cut, inputs or mandate changed. Recheck --plan without the old --review-pin.",
            ));
        }
        None if !context.globals.plan => {
            return Err(bad(
                "Run --plan and use its --review-pin to save this exact choice.",
            ));
        }
        _ => {}
    }
    let path = Path::new(out);
    let conflict = || {
        mismatch(
            verb,
            cut,
            "Another file occupies --out. Keep it intact and choose a new name for this review.",
        )
    };
    let create_in = match standing(path).map_err(|_| conflict())? {
        Some(old) if old == bytes => None,
        Some(_) => return Err(conflict()),
        None => Some(
            destination(path)
                .map_err(|_| bad("Choose an existing, writable directory for --out."))?,
        ),
    };
    let detail = review.descriptor(out, &pin);
    if context.globals.plan {
        report["plan"] = json!({"verbs":[verb],"effects":[],"admissions":[],
            "commit_supported":false,"written":false,"review":detail});
    } else {
        // An exact retry is a read. A simultaneous first writer can win
        // only with the same bytes. Never replace an existing review.
        if let Some(parent) = create_in {
            let created = put(parent, path, None, &bytes).map_err(|_| {
                let mut env = envelope(verb, cut, ExitCode::MissingInput, None);
                env.next_actions.push(NextAction::human(
                    "Check the review digest before retrying. Use a writable directory that supports hard links.",
                ));
                Box::new(env)
            })?;
            if !created && standing(path).map_err(|_| conflict())?.as_ref() != Some(&bytes) {
                return Err(conflict());
            }
        }
        report["review"] = detail;
    }
    Ok(())
}

/// Return executable actions only after the ordinary preview or storage
/// checks. Reopening uses the original caller and requires its own permission.
pub(crate) fn follow(call: &Call, context: ReadContext<'_>, mut env: Envelope) -> Envelope {
    let result = env.result.as_ref().expect("a reviewed choice");
    let preview = context.globals.plan;
    let details = if preview {
        &result["plan"]["review"]
    } else {
        &result["review"]
    };
    let pin = details["digest"]
        .as_str()
        .expect("a reviewed choice carries its pin");
    let next = if preview {
        let mut write = call.clone();
        write.flags.insert("--review-pin", Some(pin.into()));
        repeat_action(
            &write,
            context.globals,
            Some(context.as_of),
            false,
            "Save this local Sim choice at a new path or reopen its exact copy. No source records change.",
        )
    } else if let Some(denied) = context.denied("twin.link.stats") {
        denied
    } else {
        context_action(
            context.globals,
            &["twin", "link", "stats"],
            &[
                ("--index", call.flag("--index").expect("required index")),
                ("--pin", call.flag("--pin").expect("required pin")),
                ("--review", call.flag("--out").expect("saved path")),
                ("--review-pin", pin),
                ("--as-of", context.as_of),
            ],
            "Compare the submitted Sim choice with the original review queue and reported mass.",
        )
    };
    env.next_actions.push(next);
    env
}

/// Rebuild the proposal from its pinned index. This checks the local scenario
/// and its eligibility. It never authenticates the supplied mandate digest.
pub(super) fn open(
    call: &Call,
    cut: &str,
    index: &Index,
    links: &[Link<'_>],
    state: Option<&str>,
    report: &mut Value,
) -> Result<Option<Review>, Box<Envelope>> {
    let verb = call.verb.id;
    let bad = |why: &str| Box::new(usage(verb, cut, why.into(), Vec::new()));
    let (path, pin) = match (call.flag("--review"), call.flag("--review-pin")) {
        (None, None) => return Ok(None),
        (Some(path), Some(pin)) => (path, pin),
        _ => {
            return Err(bad(
                "Provide --review FILE and --review-pin DIGEST together.",
            ));
        }
    };
    let wrong = || {
        mismatch(
            verb,
            cut,
            "The file, digest or choice does not match the pinned index. Reopen the original review with its index and both pins.",
        )
    };
    let bytes = standing(Path::new(path))
        .map_err(|_| wrong())?
        .ok_or_else(wrong)?;
    if digest(&bytes) != pin {
        return Err(wrong());
    }
    let parsed: Review = from_canonical_json(&bytes).map_err(|_| wrong())?;
    let link = links
        .iter()
        .find(|l| l.id() == parsed.edge)
        .ok_or_else(wrong)?;
    let expected = Review::for_link(
        link,
        index,
        call.flag("--pin").expect("required pin"),
        &parsed.source_cut,
        parsed.mandate_digest.clone(),
        parsed.disposition,
    )
    .ok_or_else(wrong)?;
    if parsed != expected || to_canonical_bytes(&expected).map_err(|_| wrong())? != bytes {
        return Err(wrong());
    }
    if parsed.source_cut.as_str() > cut {
        let why = "Use an --as-of at or after the saved scenario's source cut, or omit both review flags.";
        let mut env = Refusal::new(RefCode::Ref253, why)
            .with_arg("<src>", "epa.ghgrp_hh_tt")
            .envelope(verb, cut);
        env.next_actions.push(NextAction::human(why));
        return Err(Box::new(env));
    }
    if state.is_some_and(|s| s != link.to.place.state) {
        return Err(bad(
            "Select the reporter's state or omit --state when applying this review.",
        ));
    }
    report["review"] = parsed.descriptor(path, pin);
    Ok(Some(parsed))
}

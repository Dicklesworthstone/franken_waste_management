//! Offline source inspection (BD-037). A trusted operator pin covers the exact bytes of
//! the catalog and its separate rights file. Neither the mirror DB nor the network is opened.
use crate::grammar::Call;
use crate::run::{envelope, usage};
use fwaste_core::rights::builtin_m0;
use fwaste_core::time::{Date, TxTime};
use fwaste_core::{RefCode, Refusal};
use fwaste_wire::canonical::from_canonical_json;
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction};
use fwaste_wire::source::{
    Catalog, FORMAT, MAX_FILE_BYTES, Release, Rights, Snapshot, Status, USES, is_source_id,
    rights_source,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub(crate) fn pinned(path: &Path, pin: &str) -> Option<Vec<u8>> {
    read_pinned(path, pin).ok()
}

/// Distinguish a publication that has not arrived from a file that failed
/// verification. Only a genuine initial absence with a well-formed pin is
/// missing. A dangling link or a file that vanishes mid-read is not.
pub(crate) fn read_pinned(path: &Path, pin: &str) -> Result<Vec<u8>, RefCode> {
    let bad = RefCode::Ref530;
    if !pin.strip_prefix("sha256:").is_some_and(|s| hex(s, 64)) || path.as_os_str().is_empty() {
        return Err(bad);
    }
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(RefCode::Ref253),
        Ok(m) if m.is_file() => {}
        _ => return Err(bad),
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|_| bad)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| bad)?;
    (bytes.len() as u64 <= MAX_FILE_BYTES && format!("sha256:{:x}", Sha256::digest(&bytes)) == pin)
        .then_some(bytes)
        .ok_or(bad)
}

pub(crate) fn hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// An operator pin establishes byte identity. Known sources also have
/// immutable release terms. Check them once per grant, including entries
/// attached to quarantined pages and ones outside the requested time cut.
fn valid_grants(rights: &Rights) -> bool {
    let registry: Vec<_> = builtin_m0().collect();
    rights.iter().all(|(reference, policy)| {
        let Some(source) = rights_source(reference) else {
            return false;
        };
        if policy.source != source {
            return false;
        }
        if let Some(record) = registry.iter().find(|r| r.rights_ref == *reference) {
            return record.catalog_release(source).as_ref() == Ok(policy);
        }
        // A new key cannot move a registered source into another lane.
        // Independently pinned feeds outside this registry still have to
        // meet the wire contract. Never infer an export right from a tier.
        !registry
            .iter()
            .any(|r| rights_source(&r.rights_ref) == Some(source))
            && valid_external(policy)
    })
}

fn valid_external(policy: &Release) -> bool {
    use fwaste_core::rights::LicenceId::*;
    let public = [
        PublicDomainUsFederal,
        OpenGovernment,
        CcBy,
        Cc0,
        Apache2,
        CdlaPermissive2,
        Odbl,
        FactsOnlyState,
        FoiaCopy,
    ];
    let odbl = policy.licence == Odbl.as_str();
    let isolated = policy.t3_isolated_lane;
    let mut uses = BTreeSet::new();
    public
        .iter()
        .any(|licence| policy.licence == licence.as_str())
        && matches!(policy.tier.as_str(), "T1" | "T2" | "T3")
        && !policy.release.trim().is_empty()
        && policy.theme.as_ref().is_none_or(|s| !s.trim().is_empty())
        && policy.attributions.iter().all(|s| !s.trim().is_empty())
        && policy
            .permitted_uses
            .iter()
            .all(|u| USES.contains(&u.as_str()) && uses.insert(u))
        && allows(policy, local_use(policy))
        && (!isolated || (policy.tier == "T3" && !allows(policy, "internal_t1_lane")))
        && policy.share_alike_odbl == odbl
        && policy.open_geo_1_review_required == odbl
        && policy.route
            == if odbl {
                "isolated_open_road_odbl"
            } else if isolated {
                "isolated_t3_lane"
            } else {
                "standard_permissive"
            }
}

fn load(dir: &Path, pin: &str) -> Result<(Catalog, Rights), RefCode> {
    let corrupt = RefCode::Ref530;
    let denied = RefCode::Ref250;
    let bytes = pinned(&dir.join("catalog.json"), pin).ok_or(corrupt)?;
    let catalog: Catalog = from_canonical_json(&bytes).map_err(|_| corrupt)?;
    if catalog.format != FORMAT || TxTime::parse(&catalog.as_known_at).is_err() {
        return Err(corrupt);
    }
    let bytes = pinned(&dir.join("rights.json"), &catalog.rights_digest).ok_or(denied)?;
    let rights: Rights = from_canonical_json(&bytes).map_err(|_| denied)?;
    if !valid_grants(&rights) {
        return Err(denied);
    }
    let mut ids = BTreeSet::new();
    for row in &catalog.snapshots {
        let policy = rights.get(&row.rights_ref).ok_or(denied)?;
        if row.source != policy.source {
            return Err(denied);
        }
        if !row.id.strip_prefix("snap:").is_some_and(|v| hex(v, 24))
            || !ids.insert(&row.id)
            || row.parser_version.trim().is_empty()
            || Date::parse(&row.valid_from).is_err()
            || TxTime::parse(&row.known_from).is_err()
            || TxTime::parse(&row.retrieval_time).is_err()
            || row.known_from > catalog.as_known_at
            || row.retrieval_time > catalog.as_known_at
            || row.payload_sha256.is_some() != (row.status.readable() && !row.expired)
            || row.payload_sha256.as_deref().is_some_and(|v| !hex(v, 64))
        {
            return Err(corrupt);
        }
    }
    Ok((catalog, rights))
}

fn local_use(policy: &Release) -> &'static str {
    if policy.t3_isolated_lane {
        "internal_t3_isolated_lane"
    } else {
        "internal_t1_lane"
    }
}

fn allows(policy: &Release, intended: &str) -> bool {
    policy.permitted_uses.iter().any(|u| u == intended)
}

// A source publication can span many pages. Compare the ordered columns, including
// multiplicity, so an unchanged final page never masks a change on an earlier one.
fn changed_fields(previous: &[&Snapshot], latest: &[&Snapshot]) -> Vec<&'static str> {
    let mut changes = Vec::new();
    macro_rules! compare {
        ($field:ident) => {
            if previous
                .iter()
                .map(|row| &row.$field)
                .ne(latest.iter().map(|row| &row.$field))
            {
                changes.push(stringify!($field));
            }
        };
    }
    compare!(valid_from);
    compare!(rights_ref);
    compare!(parser_version);
    compare!(status);
    compare!(expired);
    compare!(payload_sha256);
    changes
}

struct Query<'a> {
    call: &'a Call,
    as_of: &'a str,
    valid_at: Date,
    max_age: Option<u32>,
}

impl Query<'_> {
    fn refuse(&self, code: RefCode, source: &str, reason: &str) -> Envelope {
        let mut env = Refusal::new(code, reason)
            .with_arg("<src>", source)
            .with_arg("<u>", self.call.flag("--use").unwrap_or("internal_t1_lane"))
            .envelope(self.call.verb.id, self.as_of);
        // A live publisher may recover but an immutable pinned cut cannot.
        // Repeating that read or silently relaxing a time limit is no remedy.
        let next = NextAction::human(reason);
        env.refusals[0].next = next.clone();
        env.next_actions = vec![next];
        env
    }

    fn denied_use(&self, code: RefCode, row: &Snapshot) -> Envelope {
        // Only an explicit use can fail while a local inspection still works.
        // A stale or unavailable batch must be repaired first.
        if let Some((_, reason)) = self.failure(row) {
            return self.refuse(code, &row.source, reason);
        }
        let mut env = self.refuse(
            code,
            &row.source,
            "Use source rights without --use to see the permitted local route.",
        );
        let mut next = NextAction::cmd(
            &["fwaste", "source", "rights", &row.source],
            "Inspect the permitted local use and its obligations. The requested use remains denied.",
        );
        for flag in ["--catalog", "--pin", "--valid-at", "--max-age-days"] {
            if let Some(value) = self.call.flag(flag) {
                if value.contains(['<', '>']) {
                    return env;
                }
                next.argv.extend([flag.to_owned(), value.to_owned()]);
            }
        }
        env.refusals[0].next = next.clone();
        env.next_actions.insert(0, next);
        env
    }

    fn failure(&self, row: &Snapshot) -> Option<(RefCode, &'static str)> {
        match row.status {
            Status::FetchFailed | Status::IncompleteExport => Some((
                RefCode::Ref256,
                "Retry the fetch and publish a complete response. Do not infer absence.",
            )),
            Status::ParserIncompatible => Some((
                RefCode::Ref254,
                "Inspect the quarantined schema and revalidate the parser.",
            )),
            Status::SemanticChange => Some((
                RefCode::Ref257,
                "Review semantic drift and rerun the sentinel.",
            )),
            _ if row.expired => Some((
                RefCode::Ref511,
                "Obtain a retained release from the operator.",
            )),
            _ if self.max_age.is_some_and(|days| {
                self.valid_at.days_since_epoch()
                    - Date::parse(&row.valid_from)
                        .expect("validated date")
                        .days_since_epoch()
                    > i64::from(days)
            }) =>
            {
                Some((
                    RefCode::Ref231,
                    "Request a more recent release within the freshness limit.",
                ))
            }
            _ => None,
        }
    }

    fn report(&self, catalog: &Catalog, rights: &Rights) -> Envelope {
        let requested = self.call.args.first();
        let mut groups: BTreeMap<&str, Vec<&Snapshot>> = BTreeMap::new();
        let valid = self.valid_at.to_string();
        for row in &catalog.snapshots {
            // Both publication and retrieval must already be known. Business validity
            // is an independent cut; neither coordinate can compensate for the other.
            if requested.is_none_or(|name| name == &row.source)
                && row.valid_from <= valid
                && row.known_from.as_str() <= self.as_of
                && row.retrieval_time.as_str() <= self.as_of
            {
                groups.entry(&row.source).or_default().push(row);
            }
        }
        if groups.is_empty() {
            return self.refuse(
                RefCode::Ref253,
                requested.map_or("all", String::as_str),
                "No snapshot at both cuts. Check the source and obtain a dated mirror catalog.",
            );
        }

        let mut result = json!({
            "kind":"report", "catalog_digest":self.call.flag("--pin"), "rights_digest":catalog.rights_digest,
            "valid_at":valid, "as_known_at":self.as_of.min(&catalog.as_known_at),
            "catalog_as_known_at":catalog.as_known_at
        });
        let mut reports = Vec::new();
        let mut refusal = None;
        for (source, mut rows) in groups {
            rows.sort_by_key(|r| &r.known_from);
            // A WARC can contain several pages published simultaneously. A later
            // good page cannot conceal a failed one in the same batch.
            let mut batches = rows.chunk_by(|a, b| a.known_from == b.known_from).rev();
            let latest = batches.next().expect("nonempty source group");
            let current = latest
                .iter()
                .copied()
                .find(|r| self.failure(r).is_some())
                .unwrap_or(latest[latest.len() - 1]);
            let policy = &rights[&current.rights_ref];
            let last_success = rows
                .chunk_by(|a, b| a.known_from == b.known_from)
                .rev()
                .find(|batch| batch.iter().all(|r| r.status.readable() && !r.expired))
                .map(|batch| batch[0].known_from.as_str());
            let mut report = json!({
                "source":source, "latest":current, "last_successful_known_from":last_success,
                "release":policy.release, "tier":policy.tier, "local_use":local_use(policy),
                "route":policy.route
            });
            if let Some((code, cause)) = self.failure(current) {
                refusal.get_or_insert_with(|| self.refuse(code, source, cause));
                report["refusal"] = json!(code.code());
            }
            match self.call.verb.id {
                "source.rights" => {
                    let intended = self.call.flag("--use").unwrap_or_else(|| local_use(policy));
                    if latest
                        .iter()
                        .any(|row| row.rights_ref != current.rights_ref)
                    {
                        return self.refuse(
                            RefCode::Ref250,
                            source,
                            "Resolve conflicting release rights at the same publication cut.",
                        );
                    }
                    if !allows(policy, intended) {
                        let code = if policy.t3_isolated_lane && intended == "internal_t1_lane" {
                            RefCode::Ref252
                        } else {
                            RefCode::Ref250
                        };
                        return self.denied_use(code, current);
                    }
                    report["use"] = json!(intended);
                    report["rights"] = json!(policy);
                }
                "source.snapshots" => report["snapshots"] = json!(rows),
                "source.drift" => {
                    if let Some(previous) = batches.next() {
                        report["previous"] = json!(previous);
                        report["current"] = json!(latest);
                        report["changed"] = json!(changed_fields(previous, latest));
                    } else {
                        report["comparison"] = json!("baseline_only");
                    }
                }
                _ => {}
            }
            reports.push(report);
        }
        if requested.is_some() {
            result["source"] = reports.pop().expect("one requested source");
        } else {
            result["sources"] = json!(reports);
        }
        let mut env =
            refusal.unwrap_or_else(|| envelope(self.call.verb.id, self.as_of, ExitCode::Ok, None));
        env.result = Some(result);
        env
    }
}

pub(crate) fn read(call: &Call, as_of: &str) -> Envelope {
    let bad = |reason: &str| usage(call.verb.id, as_of, reason.to_owned(), Vec::new());
    let (Some(dir), Some(pin)) = (call.flag("--catalog"), call.flag("--pin")) else {
        return bad("Supply --catalog DIR and --pin sha256:… from fwaste-mirror export-catalog.");
    };
    if call.args.first().is_some_and(|s| !is_source_id(s)) {
        return bad("Supply a registered source identifier.");
    }
    if call.flag("--use").is_some_and(|u| !USES.contains(&u)) {
        return bad(&format!("--use takes one of {}", USES.join(", ")));
    }
    let Ok(valid_at) = Date::parse(call.flag("--valid-at").unwrap_or(&as_of[..10])) else {
        return bad("--valid-at requires a business date in YYYY-MM-DD.");
    };
    let Ok(max_age) = call
        .flag("--max-age-days")
        .map(str::parse::<u32>)
        .transpose()
    else {
        return bad("--max-age-days requires an unsigned day count.");
    };
    let query = Query {
        call,
        as_of,
        valid_at,
        max_age,
    };
    match load(Path::new(dir), pin) {
        Ok((catalog, rights)) => query.report(&catalog, &rights),
        Err(code) => query.refuse(
            code,
            call.args.first().map_or("all", String::as_str),
            "Re-export the catalog and rights together and verify the operator pin.",
        ),
    }
}

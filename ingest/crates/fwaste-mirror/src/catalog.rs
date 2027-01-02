//! Build an offline, release-bound source catalog without linking ingest into the agent.
use super::{Flags, err_envelope, ok_envelope};
use fwaste_ingest::licence::{IntendedUse, RightsRegistry, ServiceRoute, evaluate_use};
use fwaste_ingest::mirror::{DB_FILE, MirrorStore};
use fwaste_ingest::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_ingest::sources::{FetchStatus, KnownAtCut, LicenceTier, SourceSnapshot};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction};
use fwaste_wire::source::{
    Catalog, FORMAT, MAX_FILE_BYTES, Release, Rights, Snapshot, Status, USES, rights_source,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::Path;

fn release(registry: &RightsRegistry, snap: &SourceSnapshot) -> IngestResult<Release> {
    let denied = || {
        IngestRefusal::new(
            codes::REF_RIGHTS_DENIED,
            "catalog requires matching registered release, source, tier and permitted local use",
        )
        .with_arg("<src>", &snap.source)
        .with_arg("<u>", "internal_t1_lane")
        .with_evidence(format!("source={}", snap.source))
    };
    let record = registry.get(&snap.rights_ref).ok_or_else(denied)?;
    if rights_source(&snap.rights_ref) != Some(snap.source.as_str())
        || record.tier_summary != snap.tier
        || record.tenant_confidential
        || snap.tier == LicenceTier::T4
    {
        return Err(denied().into());
    }
    let local = if record.t3_isolated_lane {
        IntendedUse::InternalT3IsolatedLane
    } else {
        IntendedUse::InternalT1Lane
    };
    let obligations = evaluate_use(record, &snap.source, local)?;
    let mut permitted_uses = Vec::new();
    for name in USES {
        let usage = IntendedUse::parse(name)?;
        match evaluate_use(record, &snap.source, usage) {
            Ok(_) => permitted_uses.push(name.to_owned()),
            Err(IngestError::Refused(r))
                if matches!(r.code, codes::REF_RIGHTS_DENIED | codes::REF_T3_ISOLATED) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(Release {
        source: snap.source.clone(),
        release: record.release.clone(),
        theme: record.theme.clone(),
        licence: record.licence.as_str().to_owned(),
        tier: snap.tier.as_str().to_owned(),
        permitted_uses,
        route: match obligations.route {
            ServiceRoute::StandardPermissive => "standard_permissive",
            ServiceRoute::IsolatedT3Lane => "isolated_t3_lane",
            ServiceRoute::IsolatedOpenRoadOdbl => "isolated_open_road_odbl",
        }
        .to_owned(),
        attributions: obligations.attributions.into_iter().collect(),
        share_alike_odbl: obligations.share_alike_odbl,
        open_geo_1_review_required: obligations.open_geo_1_review_required,
        t3_isolated_lane: obligations.t3_isolated_lane,
    })
}

fn write_new(path: &Path, bytes: &[u8]) -> IngestResult<()> {
    let mut options = fs::File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|e| IngestError::Io(e.to_string()))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|e| IngestError::Io(e.to_string()))
}

pub(super) fn dispatch(args: &[String]) -> (ExitCode, Envelope) {
    let verb = "mirror.export-catalog";
    let mut as_of = super::instant(super::DEFAULT_AS_OF);
    let result =
        Flags::parse(args, &["store", "source", "as-known-at", "out"], &[]).and_then(|f| {
            let cut = KnownAtCut::parse(f.req("as-known-at")?)?;
            as_of = cut.to_rfc3339();
            export(&f, cut)
        });
    match result {
        Ok(result) => ok_envelope(verb, &as_of, result),
        Err(error) => {
            let (code, mut env) = err_envelope(verb, &as_of, error);
            if env.result.is_some() {
                env.next_actions = vec![NextAction::human(
                    "Check the mirror, UTC cut, source and new output directory with fwaste-mirror help.",
                )];
            }
            (code, env)
        }
    }
}

fn export(f: &Flags, cut: KnownAtCut) -> IngestResult<Value> {
    let root = Path::new(f.req("store")?);
    let dest = Path::new(f.req("out")?);
    if !root.join(DB_FILE).is_file() {
        return Err(IngestError::Missing(
            "open an existing mirror with --store".into(),
        ));
    }
    let store = MirrorStore::open(root)?;
    let registry = RightsRegistry::builtin_m0();
    let mut rights = Rights::new();
    let mut snapshots = Vec::new();
    let records = match f.opt("source") {
        Some(source) => store.snapshots_at(source, cut)?,
        None => store.all_snapshots_at(cut)?,
    };
    let as_known_at = cut.to_rfc3339();
    for snap in records {
        snap.validate()?;
        if snap.retrieval_time > as_known_at {
            continue;
        }
        // Validate every binding even when another row used the same reference.
        rights.insert(snap.rights_ref.clone(), release(&registry, &snap)?);
        let expired = store.expiry_for(&snap.cas_digest)?.is_some();
        let effective = snap.effective_status();
        let payload_sha256 = if effective.is_readable() && !expired {
            store.read_payload(&snap)?;
            Some(snap.payload_sha256)
        } else {
            None
        };
        let status = match effective {
            FetchStatus::Admitted => Status::Admitted,
            FetchStatus::ValidButContradictory => Status::ValidButContradictory,
            FetchStatus::FetchFailed => Status::FetchFailed,
            FetchStatus::IncompleteExport => Status::IncompleteExport,
            FetchStatus::ParserIncompatible => Status::ParserIncompatible,
            FetchStatus::SemanticChange => Status::SemanticChange,
        };
        snapshots.push(Snapshot {
            id: snap.id,
            source: snap.source,
            rights_ref: snap.rights_ref,
            parser_version: snap.parser_version,
            valid_from: snap.valid_from,
            known_from: snap.known_from,
            retrieval_time: snap.retrieval_time,
            status,
            expired,
            payload_sha256,
        });
    }
    let rights_bytes = to_canonical_bytes(&rights).map_err(|e| IngestError::Io(e.to_string()))?;
    let catalog = Catalog {
        format: FORMAT.into(),
        as_known_at: as_known_at.clone(),
        rights_digest: format!("sha256:{:x}", Sha256::digest(&rights_bytes)),
        snapshots,
    };
    let bytes = to_canonical_bytes(&catalog).map_err(|e| IngestError::Io(e.to_string()))?;
    if bytes.len().max(rights_bytes.len()) as u64 > MAX_FILE_BYTES {
        return Err(IngestError::Usage(
            "catalog too large, narrow --source or --as-known-at".into(),
        ));
    }
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(dest)
        .map_err(|e| IngestError::Usage(format!("choose a new --out directory: {e}")))?;
    write_new(&dest.join("rights.json"), &rights_bytes)?;
    write_new(&dest.join("catalog.json"), &bytes)?;
    Ok(json!({
        "kind": "report", "format": FORMAT, "as_known_at": as_known_at,
        "catalog_digest": format!("sha256:{:x}", Sha256::digest(&bytes)),
        "rights_digest": catalog.rights_digest,
    }))
}

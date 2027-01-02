//! Deterministic world opening from a drawn seed block (BD-020; ADR-GYM-04, GATE-SEAL-01).
//!
//! Opening a world seals its initial [`TruthParcel`]s under an already drawn [`SeedBlock`], optionally binds the
//! block's sealed terminal mark commitment, projects initial agent-side observations through [`crate::observe`], and
//! emits a public receipt bundle (`world_opening.json` + `MANIFEST.sha256`) outside the sealed store.
//!
//! Sealed truth, private opening metadata and seed bytes never leave the store. Replaying a world re-derives the
//! block seed from `sealer.key`, checks the sealed truth digest and `INV-STREAM-2`, re-runs every observation
//! operator from scratch, and refuses any divergence with `FWASTE-REF-605` (exit 8).

use crate::SealerError;
use crate::observe::{ObservationPlan, ObservedParcel, observe_parcels};
use crate::seeds::{SeedBlock, check_family, check_request};
use crate::store::{MARKS, SealedStore, WORLDS, check_world, io_err, private, sha256};
use crate::truth::TruthParcel;
use fwaste_core::{RefCode, Refusal};
use fwaste_wire::canonical::{from_canonical_json, from_strict_json, to_canonical_bytes};
use fwaste_wire::noclaim::NoClaimFlags;
use serde::{Deserialize, Serialize};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const WORLD_SPEC_FORMAT: &str = "fwaste.world_open.v1";
pub const WORLD_RECEIPT_FORMAT: &str = "fwaste.world_opening_receipt.v1";
pub const WORLD_RECEIPT_FILE: &str = "world_opening.json";
const MANIFEST: &str = "MANIFEST.sha256";

fn invalid(reason: &str) -> SealerError {
    SealerError::Usage(format!("world opening: {reason}"))
}

fn mismatch(bundle: &str) -> SealerError {
    SealerError::Refused(
        Refusal::new(
            RefCode::Ref605,
            "The sealed world opening could not be verified against this receipt. Check the public bundle and replay from the original store.",
        )
        .with_arg("<path>", bundle),
    )
}

/// Private evaluator input describing a world to open under a drawn seed block (mode 0600).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldOpenSpec {
    pub format: String,
    pub world: String,
    pub block: SeedBlock,
    pub episode: u64,
    pub t_open: i64,
    #[serde(with = "i128_str")]
    pub truth_quantum_ug: i128,
    pub parcels: Vec<TruthParcel>,
    pub observation_plan: ObservationPlan,
    /// Optional digest of the block's sealed terminal mark file (`marks/<block>.json`).
    #[serde(default)]
    pub marks_table_digest: Option<String>,
}

impl WorldOpenSpec {
    fn check(&mut self) -> Result<(), SealerError> {
        if self.format != WORLD_SPEC_FORMAT {
            return Err(invalid(&format!("expected format {WORLD_SPEC_FORMAT}")));
        }
        check_world(&self.world)?;
        check_family(&self.block.family).map_err(|_| invalid("invalid block family"))?;
        check_request(&self.block.request).map_err(|_| invalid("invalid block request"))?;
        check_request(&self.block.commitment).map_err(|_| invalid("invalid block commitment"))?;
        if self.truth_quantum_ug <= 0 {
            return Err(invalid("truth_quantum_ug must be strictly positive"));
        }
        if self.parcels.is_empty() {
            return Err(invalid(
                "a world opening requires at least one truth parcel",
            ));
        }
        for p in &self.parcels {
            p.check()?;
        }
        self.parcels.sort_by(|a, b| a.id.cmp(&b.id));
        if self.parcels.windows(2).any(|w| w[0].id == w[1].id) {
            return Err(invalid("duplicate parcel id in world opening"));
        }
        self.observation_plan.check()?;
        if let Some(d) = &self.marks_table_digest {
            check_request(d).map_err(|_| invalid("invalid marks_table_digest"))?;
        }
        Ok(())
    }
}

/// Private persisted world record inside `store/worlds/<world>.json` (mode 0600).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SealedWorld {
    salt: String,
    world: String,
    block: SeedBlock,
    episode: u64,
    t_open: i64,
    #[serde(with = "i128_str")]
    truth_quantum_ug: i128,
    truth_digest: String,
    marks_table_digest: Option<String>,
    observation_plan: ObservationPlan,
}

/// Public receipt emitted outside the sealed store (`world_opening.json`).
/// Holds only commitments and agent-side observations, never sealed truth or seed bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldOpening {
    pub format: String,
    pub world: String,
    pub block: SeedBlock,
    pub episode: u64,
    pub t_open: i64,
    pub truth_digest: String,
    pub marks_table_digest: Option<String>,
    pub opening_digest: String,
    pub observations: Vec<ObservedParcel>,
    pub no_claim: NoClaimFlags,
}

/// External pin returned when opening or replaying a world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldPin {
    pub world: String,
    pub block: String,
    pub truth_digest: String,
    pub receipt_digest: String,
}

fn read_file(path: &Path, sealed: bool) -> Result<Vec<u8>, SealerError> {
    let md = fs::symlink_metadata(path).map_err(|e| io_err(path, "inspect", e))?;
    if !md.is_file() || md.nlink() != 1 {
        return Err(invalid("use a regular file without links"));
    }
    if sealed {
        private(path, &md)?;
    }
    let mut f = File::open(path).map_err(|e| io_err(path, "open", e))?;
    let opened = f.metadata().map_err(|e| io_err(path, "inspect", e))?;
    if (opened.dev(), opened.ino(), opened.nlink()) != (md.dev(), md.ino(), 1) {
        return Err(invalid("file changed while opening"));
    }
    if sealed {
        private(path, &opened)?;
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)
        .map_err(|e| io_err(path, "read", e))?;
    Ok(bytes)
}

fn new_file(path: &Path, bytes: &[u8]) -> Result<(), SealerError> {
    let mut f = OpenOptions::new()
        .write(true)
        .mode(0o600)
        .create_new(true)
        .open(path)
        .map_err(|e| io_err(path, "create", e))?;
    f.write_all(bytes)
        .and_then(|()| f.sync_all())
        .map_err(|e| io_err(path, "write", e))
}

fn sync(dir: &Path) -> Result<(), SealerError> {
    File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|e| io_err(dir, "sync", e))
}

fn manifest(bytes: &[u8]) -> String {
    format!(
        "{}  {WORLD_RECEIPT_FILE}\n",
        &sha256(bytes)["sha256:".len()..]
    )
}

fn inspect_bundle(dir: &Path, pin: &str) -> Result<WorldOpening, SealerError> {
    let md = fs::symlink_metadata(dir).map_err(|e| io_err(dir, "inspect", e))?;
    if !md.is_dir()
        || fs::read_dir(dir)
            .map_err(|e| io_err(dir, "read", e))?
            .count()
            != 2
    {
        return Err(invalid("expected a world receipt and its manifest"));
    }
    let bytes = read_file(&dir.join(WORLD_RECEIPT_FILE), false)?;
    if sha256(&bytes) != pin
        || read_file(&dir.join(MANIFEST), false)? != manifest(&bytes).as_bytes()
    {
        return Err(invalid("check the world receipt pin and manifest"));
    }
    let receipt: WorldOpening =
        from_canonical_json(&bytes).map_err(|_| invalid("invalid world opening receipt"))?;
    if receipt.format != WORLD_RECEIPT_FORMAT {
        return Err(invalid("unsupported world opening receipt format"));
    }
    check_world(&receipt.world)?;
    check_family(&receipt.block.family)?;
    check_request(&receipt.truth_digest)?;
    check_request(&receipt.opening_digest)?;
    if let Some(m) = &receipt.marks_table_digest {
        check_request(m)?;
    }
    Ok(receipt)
}

impl SealedStore {
    fn worlds_dir(&self, create: bool) -> Result<PathBuf, SealerError> {
        let dir = self.dir().join(WORLDS);
        if create {
            match DirBuilder::new().mode(0o700).create(&dir) {
                Ok(()) => sync(self.dir())?,
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(io_err(&dir, "create", e)),
            }
        }
        let md = fs::symlink_metadata(&dir).map_err(|e| io_err(&dir, "inspect", e))?;
        if !md.is_dir() {
            return Err(invalid("use a private worlds directory without links"));
        }
        private(&dir, &md)?;
        Ok(dir)
    }

    fn verify_marks_binding(
        &self,
        block: &SeedBlock,
        marks_table_digest: Option<&str>,
    ) -> Result<(), SealerError> {
        let Some(want) = marks_table_digest else {
            return Ok(());
        };
        let marks_path = self.dir().join(MARKS).join(format!("{}.json", block.id()));
        let bytes = read_file(&marks_path, true)
            .map_err(|_| invalid("referenced terminal marks table is missing or unreadable"))?;
        if sha256(&bytes) != want {
            return Err(invalid(
                "marks_table_digest does not match this block's sealed terminal marks",
            ));
        }
        Ok(())
    }

    /// Open a world deterministically from a private spec file (`fwaste.world_open.v1`, mode 0600), sealing its
    /// truth parcels inside the store and emitting a public receipt bundle (`world_opening.json` + `MANIFEST.sha256`)
    /// outside the store.
    ///
    /// Retrying an identical opening returns the same [`WorldPin`]. Attempting to reopen an existing world with
    /// different truth, block, or observation plan is refused with [`SealerError::Conflict`].
    pub fn open_world(&self, input: &Path, out: &Path) -> Result<WorldPin, SealerError> {
        let mut spec: WorldOpenSpec = from_strict_json(&read_file(input, true)?)
            .map_err(|e| invalid(&format!("invalid {WORLD_SPEC_FORMAT} input: {e}")))?;
        spec.check()?;
        let seed = self.replay(&spec.block).map_err(|e| match e {
            SealerError::Usage(_) => invalid("use a block receipt drawn by this store"),
            other => other,
        })?;
        self.verify_marks_binding(&spec.block, spec.marks_table_digest.as_deref())?;

        let out = std::path::absolute(out).map_err(|e| io_err(out, "resolve", e))?;
        let parent = out
            .parent()
            .ok_or_else(|| invalid("choose a public bundle path"))?;
        let outside = parent
            .canonicalize()
            .map_err(|e| io_err(parent, "resolve", e))?;
        let store = self
            .dir()
            .canonicalize()
            .map_err(|e| io_err(self.dir(), "resolve", e))?;
        if outside.starts_with(&store) {
            return Err(invalid("keep the receipt bundle outside the private store"));
        }

        // Compute deterministic truth digest and observations before acquiring store mutation.
        let truth_bytes = to_canonical_bytes(&spec.parcels)
            .map_err(|_| invalid("cannot encode truth parcels"))?;
        let truth_digest = sha256(&truth_bytes);
        let observations = observe_parcels(
            &seed,
            &spec.world,
            spec.t_open,
            spec.episode,
            spec.truth_quantum_ug,
            &spec.parcels,
            &spec.observation_plan,
        )?;
        let sealed = SealedWorld {
            salt: seed.world_salt(),
            world: spec.world.clone(),
            block: spec.block.clone(),
            episode: spec.episode,
            t_open: spec.t_open,
            truth_quantum_ug: spec.truth_quantum_ug,
            truth_digest: truth_digest.clone(),
            marks_table_digest: spec.marks_table_digest.clone(),
            observation_plan: spec.observation_plan.clone(),
        };
        let sealed_bytes =
            to_canonical_bytes(&sealed).map_err(|_| invalid("cannot encode sealed world"))?;
        let opening_digest = sha256(&sealed_bytes);
        let receipt = WorldOpening {
            format: WORLD_RECEIPT_FORMAT.into(),
            world: spec.world.clone(),
            block: spec.block.clone(),
            episode: spec.episode,
            t_open: spec.t_open,
            truth_digest: truth_digest.clone(),
            marks_table_digest: spec.marks_table_digest.clone(),
            opening_digest: opening_digest.clone(),
            observations,
            no_claim: NoClaimFlags::NONE,
        };
        let doc =
            to_canonical_bytes(&receipt).map_err(|_| invalid("cannot encode world receipt"))?;
        let pin = WorldPin {
            world: spec.world.clone(),
            block: spec.block.id(),
            truth_digest: truth_digest.clone(),
            receipt_digest: sha256(&doc),
        };

        let (_lock, _) = self.log()?;
        let exists = out.try_exists().map_err(|e| io_err(&out, "inspect", e))?;
        if exists {
            inspect_bundle(&out, &pin.receipt_digest)
                .map_err(|_| invalid("choose a new output directory"))?;
        }
        let dir = self.worlds_dir(true)?;
        let path = dir.join(format!("{}.json", spec.world));
        match fs::symlink_metadata(&path) {
            Ok(_) => {
                if sha256(&read_file(&path, true)?) != opening_digest {
                    return Err(SealerError::Conflict(format!(
                        "world {} is already opened with a different truth, block or plan",
                        spec.world
                    )));
                }
                // Verify sealed truth file still matches committed digest.
                self.truth(&spec.world, &truth_digest)?;
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                // `put_truth` replaces a world's truth. Truth sealed earlier under this name may already be committed
                // to somewhere, so keep it unless it is this opening's own, left by a run that stopped here.
                match self.truth(&spec.world, &truth_digest) {
                    Ok(_) => {}
                    Err(SealerError::Missing(_)) => {
                        self.put_truth(&spec.world, &spec.parcels)?;
                    }
                    Err(SealerError::Corrupt(_)) => {
                        return Err(SealerError::Conflict(format!(
                            "world {} already has other sealed truth; choose a new world id",
                            spec.world
                        )));
                    }
                    Err(e) => return Err(e),
                }
                let n = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos();
                let temp = dir.join(format!(".{}-{n}.tmp", std::process::id()));
                new_file(&temp, &sealed_bytes)?;
                fs::rename(&temp, &path).map_err(|e| io_err(&path, "publish", e))?;
                sync(&dir)?;
            }
            Err(e) => return Err(io_err(&path, "inspect", e)),
        }
        if !exists {
            DirBuilder::new()
                .mode(0o700)
                .create(&out)
                .map_err(|e| io_err(&out, "create", e))?;
            new_file(&out.join(WORLD_RECEIPT_FILE), &doc)?;
            new_file(&out.join(MANIFEST), manifest(&doc).as_bytes())?;
            sync(&out)?;
            sync(parent)?;
        }
        Ok(pin)
    }

    /// Positive replay of a sealed world opening: verifies the external pin, public manifest, block seed,
    /// sealed truth (`INV-STREAM-2`), optional mark binding, and re-executes every observation operator bit for bit.
    /// Any mismatch returns `FWASTE-REF-605` (exit 8).
    pub fn replay_world(
        &self,
        bundle: &Path,
        expected: &str,
    ) -> Result<(WorldPin, WorldOpening), SealerError> {
        let path = std::path::absolute(bundle).map_err(|e| io_err(bundle, "resolve", e))?;
        let name = path
            .to_str()
            .filter(|s| !s.chars().any(char::is_control))
            .ok_or_else(|| invalid("choose a UTF-8 receipt path without control characters"))?;
        check_request(expected).map_err(|_| invalid("supply the original receipt_digest"))?;
        let verify = || {
            let receipt = inspect_bundle(&path, expected)?;
            let seed = self.replay(&receipt.block)?;
            let sealed_path = self
                .worlds_dir(false)?
                .join(format!("{}.json", receipt.world));
            let sealed_bytes = read_file(&sealed_path, true)?;
            if sha256(&sealed_bytes) != receipt.opening_digest {
                return Err(mismatch(name));
            }
            let mut sealed: SealedWorld =
                from_canonical_json(&sealed_bytes).map_err(|_| mismatch(name))?;
            if sealed.world != receipt.world
                || sealed.block != receipt.block
                || sealed.episode != receipt.episode
                || sealed.t_open != receipt.t_open
                || sealed.truth_digest != receipt.truth_digest
                || sealed.marks_table_digest != receipt.marks_table_digest
            {
                return Err(mismatch(name));
            }
            sealed.salt = seed.world_salt();
            let derived = to_canonical_bytes(&sealed).map_err(|_| mismatch(name))?;
            if sha256(&derived) != receipt.opening_digest {
                return Err(mismatch(name));
            }
            self.verify_marks_binding(&receipt.block, receipt.marks_table_digest.as_deref())?;
            let parcels = self.truth(&receipt.world, &receipt.truth_digest)?;
            let replayed_obs = observe_parcels(
                &seed,
                &receipt.world,
                receipt.t_open,
                receipt.episode,
                sealed.truth_quantum_ug,
                &parcels,
                &sealed.observation_plan,
            )?;
            if replayed_obs != receipt.observations {
                return Err(mismatch(name));
            }
            Ok((
                WorldPin {
                    world: receipt.world.clone(),
                    block: receipt.block.id(),
                    truth_digest: receipt.truth_digest.clone(),
                    receipt_digest: expected.to_owned(),
                },
                receipt,
            ))
        };
        verify().map_err(|e| match e {
            SealerError::Refused(r) if r.code == RefCode::Ref604 => SealerError::Refused(r),
            _ => mismatch(name),
        })
    }
}

mod i128_str {
    use fwaste_wire::exact::Decimal;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(v: &i128, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<i128, D::Error> {
        let raw = String::deserialize(d)?;
        let dec = Decimal::parse(&raw).map_err(|e| D::Error::custom(format!("{raw:?}: {e:?}")))?;
        if dec.scale() != 0 {
            return Err(D::Error::custom(format!(
                "{raw:?} must be an integer decimal string"
            )));
        }
        Ok(dec.mantissa())
    }
}

//! BD-050. Produce the files that an external matdb-pack can actually read.
//! The command neither runs FrankenSim nor authorizes an upstream submission.

use super::{ReadContext, bind_recovery, check_destination, packaged, write_file};
use crate::grammar::Call;
use crate::run::wastedb_result;
use crate::wastedb_cmd::load_twice;
use fwaste_core::wastedb::{PackClaim, WasteMaterialBundle, WastedbRefusal, WastedbResult, codes};
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes, to_canonical_value};
use fwaste_wire::envelope::{Envelope, NextAction};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Read};
use std::path::Path;

mod source;

const EXTENSION: &str = "wastedb-ext.json";
const MANIFEST: &str = "manifest.tsv";
const PROPERTIES: &str = "properties.tsv";

fn digest(data: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(data))
}

fn invalid(cause: impl Into<String>) -> WastedbRefusal {
    WastedbRefusal::new(codes::REF_PARITY_OR_JSON_MANIFEST, cause)
}

struct Export {
    materials: BTreeMap<String, source::Pair>,
    extension: Vec<u8>,
    report: Value,
}

// The compiler requires an explicit permission line. A local installation
// cannot grant that permission by putting an EPA name on different data.
// Check the entire row AND its attachments, including free-text notes.
fn eligible<'a>(
    active: &'a WasteMaterialBundle,
    reviewed: &WasteMaterialBundle,
) -> (
    BTreeMap<&'a str, &'a PackClaim>,
    BTreeMap<&'a str, &'static str>,
) {
    let mut selected = BTreeMap::new();
    let mut held = BTreeMap::new();
    for (id, claim) in &active.claims {
        let id = id.as_str();
        let reason = if reviewed.claims.get(id) != Some(claim)
            || !active
                .sidecar
                .entries
                .iter()
                .filter(|e| e.claim_id == id)
                .eq(reviewed.sidecar.entries.iter().filter(|e| e.claim_id == id))
        {
            "outside_packaged_reference"
        } else if claim.licence_tier != "T-OPEN" {
            "specification"
        } else if matches!(
            claim.source_ref.as_str(),
            "EPA-FF-2018-Table1"
                | "EPA-V2W-2016"
                | "EPA-WARM-v16"
                | "EPA-WARM-v16-Other"
                | "EPA-WARM-v16-LFG"
                | "EPA-WARM-v16-LFG-Other"
        ) || (claim.property == "market_index_link"
            && claim.source_ref.starts_with("BLS-PPI-"))
        {
            selected.insert(id, claim);
            continue;
        } else {
            // R1 §4.4 lists IPCC under T-FACTS even though the local tables
            // say T-OPEN. The mixed NIST/CRC attribution also needs review.
            "source_review"
        };
        held.insert(id, reason);
    }
    // A partial composition would change the mixture. Never publish the
    // remaining fractions alone or renormalize them around an omitted row.
    for group in &reviewed.sidecar.closure_groups {
        if !active.sidecar.closure_groups.contains(group)
            || group
                .member_claim_ids
                .iter()
                .any(|id| !selected.contains_key(id.as_str()))
        {
            for id in &group.member_claim_ids {
                if let Some((key, _)) = selected.remove_entry(id.as_str()) {
                    held.insert(key, "incomplete_composition");
                }
            }
        }
    }
    (selected, held)
}

impl Export {
    fn build() -> WastedbResult<Self> {
        let active = load_twice()?;
        let reviewed = packaged()?;
        let (selected, held) = eligible(&active, &reviewed);
        let mut groups: BTreeMap<&str, Vec<&PackClaim>> = BTreeMap::new();
        let mut claims = BTreeMap::new();
        let mut links = BTreeMap::new();
        for &claim in selected.values() {
            if claim.property == "market_index_link" {
                // Zeroes in the W0 numeric columns are markers. There is no
                // scalar, price or observed index value to give the compiler.
                let entry = active
                    .sidecar
                    .entries
                    .iter()
                    .find(|e| e.claim_id == claim.claim_id && e.kind == "market_index_link")
                    .ok_or_else(|| invalid("missing bound market link"))?;
                links.insert(
                    &claim.claim_digest,
                    json!({
                        "claim_id": claim.claim_id, "material_id": claim.material_id,
                        "source_ref": claim.source_ref, "link": entry.payload,
                    }),
                );
                continue;
            }
            groups.entry(&claim.material_id).or_default().push(claim);
            let fields: Vec<_> = active
                .sidecar
                .entries
                .iter()
                .filter(|e| e.claim_id == claim.claim_id)
                .collect();
            claims.insert(
                &claim.claim_digest,
                json!({"claim": claim, "entries": fields}),
            );
        }
        if groups.is_empty() {
            return Err(invalid(
                "no reviewed physical W0 rows for a matdb source. Compare the packaged reference",
            ));
        }
        let closures: Vec<_> = reviewed
            .sidecar
            .closure_groups
            .iter()
            .filter(|g| {
                g.member_claim_ids
                    .iter()
                    .all(|id| selected.contains_key(id.as_str()))
            })
            .collect();
        let mut materials = BTreeMap::new();
        let mut files = BTreeMap::new();
        for (material, rows) in groups {
            let pair = source::render(material, &rows, &active.bundle_digest)?;
            files.insert(
                material,
                json!({
                    "manifest_digest": digest(pair.manifest.as_bytes()),
                    "properties_digest": digest(pair.properties.as_bytes()),
                    "claim_ids": rows.iter().map(|row| &row.claim_id).collect::<Vec<_>>(),
                }),
            );
            materials.insert(material.to_owned(), pair);
        }
        // One canonical companion binds the exact decimals, source literals,
        // composition and opaque links to the bytes of every compiler input.
        let extension = to_canonical_bytes(&json!({
            "format": "fwaste-matdb-source-v1",
            "schema_version": active.schema_version, "evaluator_version": active.evaluator_version,
            "bundle_digest": active.bundle_digest, "pack_root_digest": active.pack_root_digest,
            "sidecar_root_digest": active.sidecar_root_digest,
            "materials": files, "claims": claims, "market_links": links, "closure_groups": closures,
        }))
        .map_err(|e| invalid(format!("cannot encode W0 source companion: {e}")))?;
        let report = json!({
            "kind": "report", "scope": "local_matdb_sources", "upstream_compared": false,
            "bundle_digest": active.bundle_digest, "extension_digest": digest(&extension),
            "materials": files, "numeric_claims": claims.len(), "market_links": links.len(),
            "total_claims": active.total_claims, "withheld": held,
            "evidence_ceiling": "Estimated",
        });
        Ok(Self {
            materials,
            extension,
            report,
        })
    }

    fn write_new(&self, root: &Path) -> io::Result<()> {
        fs::create_dir(root)?;
        for (material, pair) in &self.materials {
            let dir = root.join(material);
            fs::create_dir(&dir)?;
            write_file(&dir.join(PROPERTIES), pair.properties.as_bytes())?;
            write_file(&dir.join(MANIFEST), pair.manifest.as_bytes())?;
        }
        write_file(&root.join(EXTENSION), &self.extension)
    }

    // Derive names and expected bytes from the active bundle. Do not take
    // paths or checksums from a companion supplied by the caller.
    fn verify(&self, root: &Path) -> io::Result<()> {
        check_directory(
            root,
            self.materials.keys().map(String::as_str).chain([EXTENSION]),
        )?;
        check_file(&root.join(EXTENSION), &self.extension)?;
        for (material, pair) in &self.materials {
            let dir = root.join(material);
            check_directory(&dir, [MANIFEST, PROPERTIES])?;
            check_file(&dir.join(MANIFEST), pair.manifest.as_bytes())?;
            check_file(&dir.join(PROPERTIES), pair.properties.as_bytes())?;
        }
        Ok(())
    }

    // matdb-pack can return its exact inputs separately from the binary.
    // A match here identifies the input bytes only. The caller can produce
    // the same JSON without a compiler, so this must never attest execution.
    fn compare_inputs(&self, root: &Path) -> io::Result<()> {
        let names: Vec<_> = self.materials.keys().map(|m| format!("{m}.json")).collect();
        check_directory(root, names.iter().map(String::as_str))?;
        for (material, pair) in &self.materials {
            let path = root.join(format!("{material}.json"));
            // The packet contains two strings, even if every byte is
            // escaped as a JSON unicode escape. Bound actual reads too.
            let limit = 6 * (pair.manifest.len() + pair.properties.len()) + 1024;
            let bytes = read_regular(&path, limit)?;
            let packet: Value = from_strict_json(&bytes).map_err(|_| {
                io::Error::other(format!("invalid source-inputs JSON for {material}"))
            })?;
            let expected = json!({
                "format": "frankensim-material-source-inputs-v1",
                "manifest": pair.manifest,
                "sources": [{"path": PROPERTIES, "text": pair.properties}],
            });
            if packet != expected {
                return Err(io::Error::other(format!(
                    "source inputs differ for {material}"
                )));
            }
        }
        Ok(())
    }
}

fn check_directory<'a>(dir: &Path, expected: impl IntoIterator<Item = &'a str>) -> io::Result<()> {
    let mut pending: BTreeSet<_> = expected.into_iter().collect();
    if !dir.symlink_metadata()?.is_dir() {
        return Err(io::Error::other("expected a regular directory"));
    }
    for entry in fs::read_dir(dir)? {
        if !entry?
            .file_name()
            .to_str()
            .is_some_and(|s| pending.remove(s))
        {
            return Err(io::Error::other("unexpected entry in matdb sources"));
        }
    }
    if let Some(name) = pending.first() {
        return Err(io::Error::other(format!("missing source entry {name}")));
    }
    Ok(())
}

fn read_regular(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() > limit as u64 {
        return Err(io::Error::other(format!(
            "expected a bounded regular file at {}",
            path.display()
        )));
    }
    let mut data = Vec::new();
    fs::File::open(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut data)?;
    if data.len() > limit {
        return Err(io::Error::other("matdb file exceeds the input limit"));
    }
    Ok(data)
}

fn check_file(path: &Path, expected: &[u8]) -> io::Result<()> {
    if read_regular(path, expected.len())? != expected {
        return Err(io::Error::other(format!(
            "{} differs from the selected W0 bundle",
            path.display()
        )));
    }
    Ok(())
}

fn export(mut output: Export, dir: &str, plan: bool) -> WastedbResult<Value> {
    check_destination(dir, "write W0 matdb sources")?;
    output.report["written_root"] = Value::Null;
    if plan {
        output.report["plan"] = json!({"verbs": ["wastedb.pack"], "effects": [],
            "admissions": [], "source_output": dir, "commit_supported": false});
    } else {
        let root = Path::new(dir);
        output.write_new(root).and_then(|()| output.verify(root)).map_err(|e| {
            invalid(format!("cannot write and verify {dir:?}: {e}. Leave any partial output untouched and use a new directory"))
        })?;
        output.report["written_root"] = json!(dir);
    }
    Ok(output.report)
}

fn compare(mut output: Export, dir: &str, inputs: Option<&str>) -> WastedbResult<Value> {
    let checked_root = to_canonical_value(dir).map_err(|_| {
        invalid("The report cannot represent the --against path. Supply the export under a path in Unicode NFC.")
    })?;
    output.verify(Path::new(dir)).map_err(|e| {
        invalid(format!("cannot verify matdb sources at {dir:?}: {e}. Compare the selected bundle and export to a new directory"))
    })?;
    output.report["checked_root"] = checked_root;
    if let Some(input_dir) = inputs {
        output.compare_inputs(Path::new(input_dir)).map_err(|e| {
            // Successful comparisons report only the packet count. A file
            // error may include the original path as well as the input flag.
            if to_canonical_value(input_dir).is_err() {
                return invalid("Cannot match --source-inputs. Supply all packets from the same export under a path in Unicode NFC.");
            }
            invalid(format!("cannot match source inputs at {input_dir:?}: {e}. Supply the complete set from the same W0 export"))
        })?;
        output.report["matched_source_inputs"] = json!(output.materials.len());
        output.report["compiler_execution_verified"] = json!(false);
    }
    output.report["clean"] = json!(true);
    Ok(output.report)
}

enum Operation<'a> {
    Write(&'a str),
    Compare(&'a str, Option<&'a str>),
}

/// Keep the active material selection intact when only the destination or
/// returned files need attention. A failed release check still needs the
/// reference read, even when the destination also exists.
pub(in crate::run) fn run(call: &Call, context: ReadContext<'_>) -> Option<Envelope> {
    let (verb, at) = (call.verb.id, context.as_of);
    let op = match verb {
        "wastedb.pack" => Operation::Write(call.flag("--out")?),
        "wastedb.upstream-diff" => {
            Operation::Compare(call.flag("--against")?, call.flag("--source-inputs"))
        }
        _ => return None,
    };
    let output = match Export::build() {
        Ok(output) => output,
        Err(e) => {
            let mut out = e.envelope(verb, at);
            bind_recovery(&mut out, context, false);
            return Some(out);
        }
    };
    let result = match op {
        Operation::Write(dir) => export(output, dir, context.globals.plan),
        Operation::Compare(dir, inputs) => compare(output, dir, inputs),
    };
    let mut out = wastedb_result(verb, at, result);
    if let [refusal] = out.refusals.as_mut_slice() {
        let next = match op {
            Operation::Write(_) => NextAction::human(
                "Keep the existing files. Choose a new --out path in Unicode NFC under a writable parent and retry with --plan.",
            ),
            Operation::Compare(_, _) => context.action(
                &["fwaste", "wastedb", "bundle", "check"],
                "Check the active bundle digest against the export. Supply the complete --against directory and any --source-inputs packets from that same export.",
            ),
        };
        refusal.next = next.clone();
        out.next_actions = vec![next];
    }
    Some(out)
}

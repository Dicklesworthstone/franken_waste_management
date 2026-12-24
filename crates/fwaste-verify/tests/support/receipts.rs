//! Export real journal records and the receipts handed to the original caller.
//! Reading receipts back from the copy would hide a wrong acknowledgement.
use fwaste_ledger::journal::{self, Receipt};
use fwaste_wire::canonical::to_canonical_bytes;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::path::Path;

/// Export the ledger as `fwaste-verify` reads it: the journal backup, the receipts and a SHA-256 manifest.
pub(super) fn export(ledger: &Path, bundle: &Path, receipts: &[Receipt]) {
    journal::backup(ledger, bundle).unwrap();
    let mut lines = Vec::new();
    for r in receipts {
        lines.extend(
            to_canonical_bytes(
                &json!({"key": r.key.to_string(), "root": r.root.0.to_string(), "seq": r.seq}),
            )
            .expect("receipt encodes canonically"),
        );
        lines.push(b'\n');
    }
    std::fs::write(bundle.join(fwaste_verify::RECEIPTS), lines).unwrap();
    let mut files = Vec::new();
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                out.push(
                    p.strip_prefix(root)
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .replace('\\', "/"),
                );
            }
        }
    }
    walk(bundle, bundle, &mut files);
    files.sort();
    let mut m = String::new();
    for f in files
        .iter()
        .filter(|f| f.as_str() != fwaste_verify::MANIFEST)
    {
        m.push_str(&format!(
            "{:x}  {f}\n",
            Sha256::digest(std::fs::read(bundle.join(f)).unwrap())
        ));
    }
    std::fs::write(bundle.join(fwaste_verify::MANIFEST), m).unwrap();
}

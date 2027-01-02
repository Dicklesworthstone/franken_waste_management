//! Reference recovery and local material exports. Operational reads always
//! use the selected root. The packaged release also identifies reviewed rows.

use super::{ReadContext, context_action};
use crate::wastedb_cmd::{binding_report, check_integrity, check_pins};
use fwaste_core::wastedb::{
    WasteMaterialBundle, WastedbRefusal, codes, compile_bundle_twice, compile_packaged_twice,
};
use fwaste_wire::canonical::to_canonical_value;
use fwaste_wire::envelope::{Envelope, NextAction};
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

pub(super) mod lookup;
pub(super) mod matdb;

pub(super) fn check_pin(pin: Option<&str>) -> Result<(), &'static str> {
    if pin.is_some_and(|p| !super::is_sha256_digest(p)) {
        return Err(
            "--pin requires the W0 bundle digest, sha256: followed by 64 lowercase hex digits.",
        );
    }
    Ok(())
}

/// Load the selected installation once. A digest carried by a follow-up
/// action is an additional constraint on the bytes used for the answer.
pub(super) fn load_for_read(
    id: &str,
    context: ReadContext<'_>,
    pin: Option<&str>,
) -> Result<WasteMaterialBundle, Box<Envelope>> {
    let at = context.as_of;
    let bundle = match crate::wastedb_cmd::load_bundle() {
        Ok(bundle) => bundle,
        Err(e) => {
            let mut out = e.envelope(id, at);
            bind_recovery(&mut out, context, false);
            return Err(Box::new(out));
        }
    };
    // An argv pin is additional to both operator pins checked by load_bundle.
    if let Some(pin) = pin
        && let Err(e) = bundle.verify_binding(pin, &bundle.sidecar_root_digest)
    {
        let mut out = e.envelope(id, at);
        let next = NextAction::human(
            "Restore the reviewed W0 bundle and sidecar matching --pin. Check the installation pins with the release owner before retrying.",
        );
        out.refusals[0].next = next.clone();
        out.next_actions = vec![next];
        return Err(Box::new(out));
    }
    Ok(bundle)
}

macro_rules! pack {
    ($name:literal) => {
        (
            $name,
            include_str!(concat!("../../../../wastedb/packs/waste-v1/", $name)),
        )
    };
}

const PACKS: &[(&str, &str)] = &[
    pack!("bulk_density_by_state.tsv"),
    pack!("ferrous_grades.tsv"),
    pack!("market_index_links.tsv"),
    pack!("msw_composition_2018.tsv"),
    pack!("paper_occ_grades.tsv"),
];
const SIDECAR: &[u8] = include_bytes!("../../../../wastedb/sidecar/wastedb-ext.json");

fn check_destination(dir: &str, purpose: &str) -> Result<(), WastedbRefusal> {
    // Both the preview and the receipt must name the exact output. Normalizing
    // a path could select a different directory. Check it before any write.
    if to_canonical_value(dir).is_err() {
        return Err(WastedbRefusal::new(
            codes::REF_BUNDLE_MISMATCH,
            "The report cannot represent the --out path. Choose a new directory with a path in Unicode NFC.",
        ));
    }
    let path = Path::new(dir);
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let absent =
        matches!(path.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound);
    if !absent
        || path.file_name().is_none()
        || !parent
            .metadata()
            .is_ok_and(|m| m.is_dir() && !m.permissions().readonly())
    {
        return Err(WastedbRefusal::new(
            codes::REF_BUNDLE_MISMATCH,
            format!(
                "cannot {purpose} to {dir:?}. Choose a new directory under an existing writable parent"
            ),
        ));
    }
    Ok(())
}

/// Never open an existing destination for writing, even if its files appear to be identical.
fn write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn write_new(root: &Path) -> std::io::Result<()> {
    fs::create_dir(root)?;
    fs::create_dir(root.join("packs"))?;
    fs::create_dir(root.join("packs/waste-v1"))?;
    fs::create_dir(root.join("sidecar"))?;
    for &(name, text) in PACKS {
        write_file(&root.join("packs/waste-v1").join(name), text.as_bytes())?;
    }
    write_file(&root.join("sidecar/wastedb-ext.json"), SIDECAR)
}

fn packaged() -> Result<WasteMaterialBundle, WastedbRefusal> {
    let bundle = compile_packaged_twice(PACKS, SIDECAR)?;
    check_integrity(&bundle)?;
    Ok(bundle)
}

pub(super) fn reference(out: Option<&str>, plan: bool) -> Result<Value, WastedbRefusal> {
    let bundle = packaged()?;
    let pins = check_pins(&bundle);
    let mut report = binding_report(&bundle);
    report["source"] = json!("packaged_w0_reference");
    report["active_root_checked"] = json!(false);
    report["matches_configured_pins"] = json!(pins.is_ok());
    report["root_variable"] = json!("FWASTE_WASTEDB_ROOT");
    report["pack_directory"] = json!("packs/waste-v1");
    report["sidecar_file"] = json!("sidecar/wastedb-ext.json");
    report["written_root"] = Value::Null;
    report["recovery"] = if pins.is_ok() {
        json!(
            "Set FWASTE_WASTEDB_ROOT to the directory containing packs and sidecar. To extract this release, repeat this reference check with --out and a new directory. Check the selected root before retrying."
        )
    } else {
        json!(
            "This release differs from the configured pins. Obtain the matching packs and sidecar from the release owner. Keep the original pins."
        )
    };
    if let Some(dir) = out {
        pins?;
        check_destination(dir, "extract the reference")?;
        let path = Path::new(dir);
        if !plan {
            write_new(path).map_err(|e| WastedbRefusal::new(
                codes::REF_BUNDLE_MISMATCH,
                format!("cannot extract the reference to {dir:?}: {e}. Use a new directory and do not use a partial copy"),
            ))?;
            let copied = compile_bundle_twice(
                &path.join("packs/waste-v1"),
                &path.join("sidecar/wastedb-ext.json"),
            )?;
            copied.verify_binding(&bundle.bundle_digest, &bundle.sidecar_root_digest)?;
            check_integrity(&copied)?;
            report["written_root"] = json!(dir);
        }
    }
    if plan {
        report["plan"] = json!({"verbs":["wastedb.bundle.check"],"effects":[],"admissions":[],
            "reference_output":out,"commit_supported":false});
    }
    Ok(report)
}

pub(super) const REFERENCE: &[&str] = &["wastedb", "bundle", "check", "--reference"];

pub(crate) fn action(context: ReadContext<'_>) -> NextAction {
    if let Some(denied) = context.denied("wastedb.bundle.check") {
        return denied;
    }
    let mut argv = vec!["--as-of", context.as_of];
    argv.extend_from_slice(REFERENCE);
    context_action(
        context.globals,
        &argv,
        &[],
        "Verify the packaged W0 reference and compare the configured pins. Set FWASTE_WASTEDB_ROOT to the verified directory containing packs and sidecar before retrying.",
    )
}

/// Keep the refusal's own action and the top-level recovery list in agreement. In particular,
/// doctor must not send the caller back to a check of the same missing files.
pub(super) fn bind_recovery(
    env: &mut Envelope,
    context: ReadContext<'_>,
    checking_reference: bool,
) {
    for refusal in &mut env.refusals {
        let material_input = (env.verb.starts_with("wastedb.") || env.verb == "units.convert")
            && matches!(
                refusal.code.as_str(),
                "FWASTE-REF-100"
                    | "FWASTE-REF-103"
                    | "FWASTE-REF-200"
                    | "FWASTE-REF-201"
                    | "FWASTE-REF-202"
                    | "FWASTE-REF-203"
                    | "FWASTE-REF-204"
                    | "FWASTE-REF-212"
            );
        if !material_input
            && !matches!(
                refusal.code.as_str(),
                "FWASTE-REF-105" | "FWASTE-REF-205" | "FWASTE-REF-513"
            )
        {
            continue;
        }
        let mut next = if checking_reference {
            NextAction::human(
                "Check the configured pins with the release owner. For a matching release, choose a new --out path in Unicode NFC and retry with --plan.",
            )
        } else {
            action(context)
        };
        if refusal.code == "FWASTE-REF-203" && !next.argv.is_empty() {
            next.why = "Compare the W0 reference. Keep prices out of the pack and identify the publisher, index series and unit basis with a market link.".into();
        } else if refusal.code == "FWASTE-REF-212" && !next.argv.is_empty() {
            next.why = "Compare the W0 reference. Choose a bulk density matching the material and its loose, cart, compacted_in_truck or baled state. Solid crystal density cannot supply it.".into();
        } else if material_input && !next.argv.is_empty() {
            next.why = "Compare the packaged W0 release with the active inputs. Check the named claim's basis, units, conditions and uncertainty before using it for the physical calculation.".into();
        }
        for candidate in &mut env.next_actions {
            if candidate == &refusal.next {
                *candidate = next.clone();
            }
        }
        refusal.next = next;
    }
}

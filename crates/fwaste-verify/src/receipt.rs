//! A recipient can know which self-consistent bundle was reviewed without
//! learning the sender's paths. The expected pin must arrive independently.
use super::{Report, VERB, VerifyError, base_envelope, envelope_with, is_digest, verify_contents};
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction, NextActionKind};
use serde_json::json;
use std::path::{Path, PathBuf};

const FORMAT: &str = "Give --receipt-pin the sender's sha256: digest of MANIFEST.sha256 with 64 lowercase hex digits.";

fn valid(pin: &str) -> Result<(), VerifyError> {
    if is_digest(pin) {
        Ok(())
    } else {
        Err(VerifyError::Usage(FORMAT.into()))
    }
}

/// Check an exact receipt transfer. A general bundle may hold a subset of
/// the receipts or include unreviewed files. A receipt export must cover
/// every committed row and leave no unlisted files.
pub fn verify_receipt_bundle(bundle: &Path, pin: &str) -> Result<Report, VerifyError> {
    valid(pin)?;
    if receipt_leaf(bundle).is_ok_and(|m| !m.is_dir()) {
        return Err(VerifyError::Refused(super::refusal(
            fwaste_core::RefCode::Ref530,
            "The selected receipt root must be a directory without a symbolic link.".into(),
            vec![bundle.display().to_string()],
        )));
    }
    verify_contents(bundle, Some(pin), |_, _| {})
}

/// The bundle walk rejects links below the root. Inspect its last component
/// too, including when the caller supplied a trailing separator or '/.'.
fn receipt_leaf(bundle: &Path) -> std::io::Result<std::fs::Metadata> {
    bundle.components().collect::<PathBuf>().symlink_metadata()
}

fn retry(args: &[String], why: &str) -> NextAction {
    let mut argv = vec!["fwaste-verify".to_string(), "bundle".to_string()];
    argv.extend_from_slice(args);
    let action = NextAction {
        kind: NextActionKind::Cmd,
        argv,
        why: why.to_string(),
    };
    if action.check().is_ok() {
        action
    } else {
        NextAction::human(why)
    }
}

pub(super) fn check_transfer(
    path: &str,
    pin: &str,
    as_of: &str,
    args: &[String],
) -> (Envelope, i32) {
    if let Err(error) = valid(pin) {
        return envelope_with(VERB, Err(&error), as_of);
    }
    let dir = Path::new(path);
    // A recipient can try the printed check before import. A nonempty
    // directory missing its manifest is damaged and must fail verification.
    let absent = match receipt_leaf(dir) {
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        Ok(m) => {
            m.is_dir()
                && dir
                    .read_dir()
                    .is_ok_and(|mut entries| entries.next().is_none())
        }
    };
    if absent {
        let mut env = base_envelope(VERB, as_of, ExitCode::MissingInput, None);
        env.next_actions.push(retry(
            args,
            "Import the reviewed receipt directory here and rerun with the original pin.",
        ));
        return (env, i32::from(ExitCode::MissingInput.code()));
    }
    let report = verify_receipt_bundle(dir, pin);
    let result = report.as_ref().map(|r| {
        let mut body = r.to_json();
        body["manifest_digest"] = json!(pin);
        body
    });
    let (mut env, exit) = envelope_with(VERB, result, as_of);
    if !env.refusals.is_empty() {
        let action = retry(
            args,
            "Keep this copy separate. Restore the reviewed receipt directory and recheck it against the original pin.",
        );
        for refusal in &mut env.refusals {
            refusal.next = action.clone();
        }
        env.next_actions = vec![action];
    }
    (env, exit)
}

//! Bounded local evidence files shared by the redacted card and the Sim link review.
//! A new name publishes only the complete file. Replacement requires a previously verified card.
use sha2::{Digest as _, Sha256};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::Path;

/// Never read an unbounded destination into memory.
pub(crate) const LARGEST: u64 = 1 << 20;

pub(crate) fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// Read a bounded regular file for validation and the last check before publication.
pub(crate) fn standing(out: &Path) -> Result<Option<Vec<u8>>, String> {
    let about = match fs::symlink_metadata(out) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("could not be looked at ({e})")),
        Ok(about) => about,
    };
    if !about.is_file() {
        return Err("is not a regular file".into());
    }
    if about.len() > LARGEST {
        return Err("is too large for a local card or review".into());
    }
    let mut bytes = Vec::new();
    File::open(out)
        .and_then(|f| f.take(LARGEST + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("could not be read ({e})"))?;
    if bytes.len() as u64 > LARGEST {
        return Err("grew beyond the limit for a local card or review".into());
    }
    Ok(Some(bytes))
}

/// Inspect only. A preview cannot reserve a name or guarantee a later write.
pub(crate) fn destination(out: &Path) -> io::Result<&Path> {
    if out.file_name().is_none() || out.as_os_str().as_encoded_bytes().ends_with(b"/") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "it names no file",
        ));
    }
    let dir = match out.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let meta = fs::metadata(dir)?;
    if !meta.is_dir() || meta.permissions().readonly() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unwritable parent",
        ));
    }
    Ok(dir)
}

/// Publish the completed file. Return false if another writer changed the destination.
pub(crate) fn put(dir: &Path, out: &Path, before: Option<&[u8]>, bytes: &[u8]) -> io::Result<bool> {
    let name = out.file_name().expect("destination checks the file name");
    let mut part = OsString::from(".");
    part.push(name);
    part.push(format!(".{}.part", std::process::id()));
    let part = dir.join(part);
    // Opened outside the cleanup below: a file already there is another run's.
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    // The part may survive an interruption. Restrict it before the first byte,
    // including when a replacement will inherit this inode's permissions.
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options.open(&part)?;
    let moved = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| {
            if before.is_none() {
                // A rename would overwrite a concurrent first writer even after an absence check.
                return match fs::hard_link(&part, out) {
                    Ok(()) => Ok(true),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
                    Err(e) => Err(e),
                };
            }
            if standing(out).map_err(io::Error::other)?.as_deref() != before {
                return Ok(false);
            }
            fs::rename(&part, out).map(|()| true)
        });
    // A link leaves a second name for the same file. A failed publication leaves only our part.
    if before.is_none() || !matches!(moved, Ok(true)) {
        fs::remove_file(&part)?;
    }
    let published = moved?;
    if published {
        File::open(dir)?.sync_all()?;
    }
    Ok(published)
}

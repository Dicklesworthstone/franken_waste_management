//! The denied-read witness (GATE-SEAL-01), run from the agent account against the sealer's store.
//!
//! It tries to list the store and to open the key, the draw log, the sealed truth and an item that cannot exist. The store is sealed
//! from this account only if the operating system denies every attempt, and denies them alike: an item that exists
//! and one that does not must be indistinguishable (the "equivalent traces" half of the gate). On a store of mode
//! 0700 owned by another account, every path inside it is refused before the name is looked up, which is what
//! makes the traces equal. The store itself must be visible to the account (a control): a store whose parent
//! hides it shows nothing about the store's own mode, and is not reported sealed.

use crate::store::{DRAWS, KEY, TRUTH};
use serde::Serialize;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// One attempted read and how the operating system answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Probe {
    pub item: String,
    /// `denied`, `read` (the attempt succeeded), `missing`, or another error kind.
    pub answer: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Witness {
    pub store: String,
    /// The control: this account can see that the store exists.
    pub reachable: bool,
    pub probes: Vec<Probe>,
    /// The store is reachable and every probe inside it was denied.
    pub sealed: bool,
}

fn answer(r: std::io::Result<()>) -> String {
    match r {
        Ok(()) => "read".into(),
        Err(e) if e.kind() == ErrorKind::PermissionDenied => "denied".into(),
        Err(e) if e.kind() == ErrorKind::NotFound => "missing".into(),
        Err(e) => format!("{:?}", e.kind()),
    }
}

/// Probe `store` from the calling account.
pub fn witness(store: &Path) -> Witness {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let absent = format!("absent-{}-{nonce}", std::process::id());
    let mut probes = vec![Probe {
        item: ".".into(),
        answer: answer(fs::read_dir(store).map(|_| ())),
    }];
    for item in [KEY, DRAWS, TRUTH, absent.as_str()] {
        probes.push(Probe {
            item: item.into(),
            answer: answer(File::open(store.join(item)).map(|_| ())),
        });
    }
    let reachable = fs::metadata(store).is_ok();
    Witness {
        store: store.display().to_string(),
        reachable,
        sealed: reachable && probes.iter().all(|p| p.answer == "denied"),
        probes,
    }
}

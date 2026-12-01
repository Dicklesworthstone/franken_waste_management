//! Domain-separated digests (ADR-LEDGER-07: hashes are separated by artifact kind and format version).
//!
//! The plan addresses the CAS by BLAKE3 (ADR-LEDGER-01), but the M0 dependency allowlist (`registries/scope.toml`)
//! admits only `sha2`, "for CAS addresses and manifests". Addresses are therefore SHA-256 until the plan and the
//! allowlist agree. Every digest is written `sha256:<hex>`, so a later algorithm is a new prefix, never a silent
//! change of meaning.

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use sha2::{Digest as _, Sha256};
use std::fmt;

/// A SHA-256 digest taken under a domain tag.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Digest([u8; 32]);

impl Digest {
    /// SHA-256 over `fwaste\0<kind>\0v<version>\0` followed by `bytes`. Two kinds, or two versions of one kind,
    /// never share a digest for the same bytes.
    pub fn of(kind: &str, version: u16, bytes: &[u8]) -> Digest {
        Digest::of_parts(kind, version, &[bytes])
    }

    /// As [`Digest::of`] over several parts, each prefixed by its length, so part boundaries are unambiguous.
    pub fn of_parts(kind: &str, version: u16, parts: &[&[u8]]) -> Digest {
        debug_assert!(!kind.contains('\0'), "a domain kind has no NUL");
        let mut h = Sha256::new();
        h.update(b"fwaste\0");
        h.update(kind.as_bytes());
        h.update(b"\0v");
        h.update(version.to_string().as_bytes());
        h.update(b"\0");
        if let [one] = parts {
            h.update(one);
        } else {
            for p in parts {
                h.update((p.len() as u64).to_be_bytes());
                h.update(p);
            }
        }
        Digest(h.finalize().into())
    }

    pub fn bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// The 64 lowercase hex digits.
    pub fn hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for b in self.0 {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }

    /// Parse `sha256:<64 lowercase hex digits>`.
    pub fn parse(s: &str) -> Result<Digest, String> {
        let hex = s
            .strip_prefix("sha256:")
            .ok_or_else(|| format!("{s:?} is not sha256:<hex>"))?;
        Ok(Digest(parse_hex(hex)?))
    }
}

pub(crate) fn parse_hex<const N: usize>(hex: &str) -> Result<[u8; N], String> {
    if hex.len() != 2 * N
        || !hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(format!("{hex:?} is not {} lowercase hex digits", 2 * N));
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "sha256:{}", self.hex())
    }
}

impl fmt::Debug for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl Serialize for Digest {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Digest {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Digest, D::Error> {
        Digest::parse(&String::deserialize(d)?).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domains_separate_and_the_text_form_round_trips() {
        let a = Digest::of("cas", 1, b"x");
        assert_ne!(a, Digest::of("cas", 2, b"x"), "format version separates");
        assert_ne!(a, Digest::of("journal", 1, b"x"), "kind separates");
        assert_ne!(
            Digest::of_parts("k", 1, &[b"ab", b"c"]),
            Digest::of_parts("k", 1, &[b"a", b"bc"]),
            "part boundaries count"
        );
        assert_eq!(Digest::parse(&a.to_string()), Ok(a));
        assert!(Digest::parse("sha256:ABCD").is_err());
        assert!(Digest::parse(&a.to_string().to_uppercase()).is_err());
        assert!(Digest::parse(&a.to_string().replace("sha256", "blake3")).is_err());
    }
}

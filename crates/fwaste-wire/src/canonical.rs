//! The canonical JSON encoding and the strict decoder (ADR-CORE-11; §9.3).
//!
//! Canonical form, the bytes every hash is taken over:
//! - compact JSON, object keys sorted by code point, no duplicate keys;
//! - strings in Unicode NFC;
//! - integers only, within ±(2^53 − 1) (RFC 8259 §6). Exact quantities travel as decimal strings
//!   ([`crate::exact`]). A value that would need a float, or an integer beyond the safe range, has no canonical form
//!   and is refused rather than rounded. That includes NaN and the infinities, which serde_json would otherwise write
//!   as `null`.
//!
//! [`from_strict_json`] decodes JSON text under the same rules: it rejects duplicate keys at any depth, any number
//! with a fraction or exponent (and `-0`), integers beyond the safe range and non-NFC strings, but it tolerates
//! whitespace and key order. [`from_canonical_json`] also requires the input to be byte-identical to its canonical
//! encoding, for artifacts whose bytes are hashed.

use crate::{WireError, WireErrorKind};
use serde::de::{self, DeserializeOwned, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{self, Serialize, Serializer};
use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};
use std::fmt;
use unicode_normalization::is_nfc;

/// The largest integer a JSON number carries exactly: 2^53 − 1.
pub const MAX_SAFE_INT: i64 = (1 << 53) - 1;

/// Encode `value` canonically.
pub fn to_canonical_bytes<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, WireError> {
    let v = to_canonical_value(value)?;
    serde_json::to_vec(&v).map_err(|e| WireError::new(WireErrorKind::Encode, e.to_string()))
}

/// `sha256:<hex>` over the canonical encoding of `value`.
pub fn canonical_digest<T: Serialize + ?Sized>(value: &T) -> Result<String, WireError> {
    Ok(format!(
        "sha256:{:x}",
        Sha256::digest(to_canonical_bytes(value)?)
    ))
}

/// Convert `value` to a JSON tree, refusing anything without a canonical form.
pub fn to_canonical_value<T: Serialize + ?Sized>(value: &T) -> Result<Value, WireError> {
    value.serialize(Canon)
}

/// Preserve the spelling of rejected input in a diagnostic, even when the
/// input itself has no canonical encoding. Never use this for command
/// arguments, identifiers, source records or other values a reader will use.
pub fn diagnostic_text(text: impl Into<String>) -> String {
    let text = text.into();
    if is_nfc(&text) {
        text
    } else {
        text.escape_default().to_string()
    }
}

/// Decode strict JSON text into `T` (see the module documentation).
pub fn from_strict_json<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, WireError> {
    let strict = parse_strict(bytes)?;
    serde_json::from_value(strict).map_err(|e| WireError::new(WireErrorKind::Decode, e.to_string()))
}

/// Decode JSON text that must already be in canonical form.
pub fn from_canonical_json<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, WireError> {
    let strict = parse_strict(bytes)?;
    let again = serde_json::to_vec(&strict)
        .map_err(|e| WireError::new(WireErrorKind::Encode, e.to_string()))?;
    if again != bytes {
        return Err(WireError::new(
            WireErrorKind::NotCanonical,
            "the input is valid but not canonical (compact, keys sorted, no trailing newline)",
        ));
    }
    serde_json::from_value(strict).map_err(|e| WireError::new(WireErrorKind::Decode, e.to_string()))
}

fn parse_strict(bytes: &[u8]) -> Result<Value, WireError> {
    serde_json::from_slice::<Strict>(bytes)
        .map(|s| s.0)
        .map_err(|e| WireError::new(WireErrorKind::Decode, e.to_string()))
}

fn nfc(s: &str) -> Result<(), String> {
    if is_nfc(s) {
        Ok(())
    } else {
        Err(format!("string {s:?} is not in Unicode NFC"))
    }
}

fn safe(n: i128) -> Result<Number, String> {
    if n.unsigned_abs() <= MAX_SAFE_INT as u128 {
        Ok(Number::from(n as i64))
    } else {
        Err(format!(
            "integer {n} is beyond ±(2^53 − 1); carry it as a decimal string (ADR-CORE-11)"
        ))
    }
}

// ---- strict decoding ----

struct Strict(Value);

impl<'de> de::Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Strict, D::Error> {
        d.deserialize_any(StrictVisitor).map(Strict)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("strict JSON (no floats, safe integers, NFC strings, unique keys)")
    }
    fn visit_bool<E: de::Error>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }
    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Value, E> {
        safe(i128::from(v)).map(Value::Number).map_err(E::custom)
    }
    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Value, E> {
        safe(i128::from(v)).map(Value::Number).map_err(E::custom)
    }
    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Value, E> {
        Err(E::custom(format!(
            "number {v} has a fraction, an exponent or a negative zero; exact values travel as decimal strings (ADR-CORE-11)"
        )))
    }
    fn visit_str<E: de::Error>(self, v: &str) -> Result<Value, E> {
        nfc(v).map_err(E::custom)?;
        Ok(Value::String(v.to_string()))
    }
    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut out = Vec::new();
        while let Some(Strict(v)) = seq.next_element()? {
            out.push(v);
        }
        Ok(Value::Array(out))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut out = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            nfc(&key).map_err(<A::Error as de::Error>::custom)?;
            let Strict(v) = map.next_value()?;
            if out.insert(key.clone(), v).is_some() {
                return Err(de::Error::custom(format!("duplicate key {key:?}")));
            }
        }
        Ok(Value::Object(out))
    }
}

// ---- canonical encoding ----

struct Canon;

fn enc(msg: impl Into<String>) -> WireError {
    WireError::new(WireErrorKind::Encode, msg)
}

fn tagged(variant: &str, v: Value) -> Value {
    let mut m = Map::new();
    m.insert(variant.to_string(), v);
    Value::Object(m)
}

impl Serializer for Canon {
    type Ok = Value;
    type Error = WireError;
    type SerializeSeq = SeqOut;
    type SerializeTuple = SeqOut;
    type SerializeTupleStruct = SeqOut;
    type SerializeTupleVariant = SeqOut;
    type SerializeMap = MapOut;
    type SerializeStruct = MapOut;
    type SerializeStructVariant = MapOut;

    fn serialize_bool(self, v: bool) -> Result<Value, WireError> {
        Ok(Value::Bool(v))
    }
    fn serialize_i8(self, v: i8) -> Result<Value, WireError> {
        self.serialize_i128(i128::from(v))
    }
    fn serialize_i16(self, v: i16) -> Result<Value, WireError> {
        self.serialize_i128(i128::from(v))
    }
    fn serialize_i32(self, v: i32) -> Result<Value, WireError> {
        self.serialize_i128(i128::from(v))
    }
    fn serialize_i64(self, v: i64) -> Result<Value, WireError> {
        self.serialize_i128(i128::from(v))
    }
    fn serialize_i128(self, v: i128) -> Result<Value, WireError> {
        safe(v).map(Value::Number).map_err(enc)
    }
    fn serialize_u8(self, v: u8) -> Result<Value, WireError> {
        self.serialize_i128(i128::from(v))
    }
    fn serialize_u16(self, v: u16) -> Result<Value, WireError> {
        self.serialize_i128(i128::from(v))
    }
    fn serialize_u32(self, v: u32) -> Result<Value, WireError> {
        self.serialize_i128(i128::from(v))
    }
    fn serialize_u64(self, v: u64) -> Result<Value, WireError> {
        self.serialize_i128(i128::from(v))
    }
    fn serialize_u128(self, v: u128) -> Result<Value, WireError> {
        i128::try_from(v)
            .map_err(|_| enc(format!("integer {v} is beyond ±(2^53 − 1)")))
            .and_then(|v| self.serialize_i128(v))
    }
    fn serialize_f32(self, v: f32) -> Result<Value, WireError> {
        self.serialize_f64(f64::from(v))
    }
    fn serialize_f64(self, v: f64) -> Result<Value, WireError> {
        Err(enc(format!(
            "float {v} has no canonical form; carry it as a decimal string (ADR-CORE-11)"
        )))
    }
    fn serialize_char(self, v: char) -> Result<Value, WireError> {
        self.serialize_str(v.encode_utf8(&mut [0; 4]))
    }
    fn serialize_str(self, v: &str) -> Result<Value, WireError> {
        nfc(v).map_err(enc)?;
        Ok(Value::String(v.to_string()))
    }
    fn serialize_bytes(self, _: &[u8]) -> Result<Value, WireError> {
        Err(enc(
            "raw bytes have no canonical JSON form; encode them (hex or base64) as a string",
        ))
    }
    fn serialize_none(self) -> Result<Value, WireError> {
        Ok(Value::Null)
    }
    fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Result<Value, WireError> {
        v.serialize(self)
    }
    fn serialize_unit(self) -> Result<Value, WireError> {
        Ok(Value::Null)
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<Value, WireError> {
        Ok(Value::Null)
    }
    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<Value, WireError> {
        self.serialize_str(variant)
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        v: &T,
    ) -> Result<Value, WireError> {
        v.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        v: &T,
    ) -> Result<Value, WireError> {
        nfc(variant).map_err(enc)?;
        Ok(tagged(variant, v.serialize(Canon)?))
    }
    fn serialize_seq(self, len: Option<usize>) -> Result<SeqOut, WireError> {
        Ok(SeqOut {
            items: Vec::with_capacity(len.unwrap_or(0)),
            variant: None,
        })
    }
    fn serialize_tuple(self, len: usize) -> Result<SeqOut, WireError> {
        self.serialize_seq(Some(len))
    }
    fn serialize_tuple_struct(self, _: &'static str, len: usize) -> Result<SeqOut, WireError> {
        self.serialize_seq(Some(len))
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<SeqOut, WireError> {
        Ok(SeqOut {
            items: Vec::with_capacity(len),
            variant: Some(variant),
        })
    }
    fn serialize_map(self, _: Option<usize>) -> Result<MapOut, WireError> {
        Ok(MapOut {
            map: Map::new(),
            key: None,
            variant: None,
        })
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<MapOut, WireError> {
        self.serialize_map(None)
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<MapOut, WireError> {
        Ok(MapOut {
            map: Map::new(),
            key: None,
            variant: Some(variant),
        })
    }
}

#[doc(hidden)]
pub struct SeqOut {
    items: Vec<Value>,
    variant: Option<&'static str>,
}

impl SeqOut {
    fn push<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), WireError> {
        self.items.push(v.serialize(Canon)?);
        Ok(())
    }
    fn finish(self) -> Value {
        let arr = Value::Array(self.items);
        match self.variant {
            Some(v) => tagged(v, arr),
            None => arr,
        }
    }
}

impl ser::SerializeSeq for SeqOut {
    type Ok = Value;
    type Error = WireError;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), WireError> {
        self.push(v)
    }
    fn end(self) -> Result<Value, WireError> {
        Ok(self.finish())
    }
}

impl ser::SerializeTuple for SeqOut {
    type Ok = Value;
    type Error = WireError;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), WireError> {
        self.push(v)
    }
    fn end(self) -> Result<Value, WireError> {
        Ok(self.finish())
    }
}

impl ser::SerializeTupleStruct for SeqOut {
    type Ok = Value;
    type Error = WireError;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), WireError> {
        self.push(v)
    }
    fn end(self) -> Result<Value, WireError> {
        Ok(self.finish())
    }
}

impl ser::SerializeTupleVariant for SeqOut {
    type Ok = Value;
    type Error = WireError;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), WireError> {
        self.push(v)
    }
    fn end(self) -> Result<Value, WireError> {
        Ok(self.finish())
    }
}

#[doc(hidden)]
pub struct MapOut {
    map: Map<String, Value>,
    key: Option<String>,
    variant: Option<&'static str>,
}

impl MapOut {
    fn insert(&mut self, key: String, v: Value) -> Result<(), WireError> {
        nfc(&key).map_err(enc)?;
        if self.map.contains_key(&key) {
            return Err(enc(format!("duplicate key {key:?}")));
        }
        self.map.insert(key, v);
        Ok(())
    }
    fn finish(self) -> Value {
        let obj = Value::Object(self.map);
        match self.variant {
            Some(v) => tagged(v, obj),
            None => obj,
        }
    }
}

impl ser::SerializeMap for MapOut {
    type Ok = Value;
    type Error = WireError;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), WireError> {
        match key.serialize(Canon)? {
            Value::String(s) => {
                self.key = Some(s);
                Ok(())
            }
            other => Err(enc(format!("map key {other} is not a string"))),
        }
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), WireError> {
        let key = self
            .key
            .take()
            .ok_or_else(|| enc("map value without a key"))?;
        let v = v.serialize(Canon)?;
        self.insert(key, v)
    }
    fn end(self) -> Result<Value, WireError> {
        Ok(self.finish())
    }
}

impl ser::SerializeStruct for MapOut {
    type Ok = Value;
    type Error = WireError;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        v: &T,
    ) -> Result<(), WireError> {
        let v = v.serialize(Canon)?;
        self.insert(key.to_string(), v)
    }
    fn end(self) -> Result<Value, WireError> {
        Ok(self.finish())
    }
}

impl ser::SerializeStructVariant for MapOut {
    type Ok = Value;
    type Error = WireError;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        v: &T,
    ) -> Result<(), WireError> {
        let v = v.serialize(Canon)?;
        self.insert(key.to_string(), v)
    }
    fn end(self) -> Result<Value, WireError> {
        Ok(self.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[derive(serde::Serialize)]
    struct Unsorted {
        zeta: u8,
        alpha: &'static str,
        mid: Vec<i64>,
    }

    #[test]
    fn keys_come_out_sorted_and_compact() {
        let b = to_canonical_bytes(&Unsorted {
            zeta: 1,
            alpha: "a",
            mid: vec![-3, 0],
        })
        .unwrap();
        assert_eq!(b, br#"{"alpha":"a","mid":[-3,0],"zeta":1}"#);
    }

    #[test]
    fn diagnostics_can_describe_noncanonical_text_without_changing_the_input() {
        let valid = "missing \"café\"";
        assert_eq!(diagnostic_text(valid), valid);
        for (bad, escaped) in [
            ("missing cafe\u{301}", r"missing cafe\u{301}"),
            ("missing \u{1100}\u{1161}", r"missing \u{1100}\u{1161}"),
        ] {
            let message = diagnostic_text(bad);
            assert_eq!(message, escaped);
            assert!(to_canonical_bytes(&message).is_ok());
            assert!(to_canonical_bytes(bad).is_err());
        }
    }

    #[test]
    fn floats_unsafe_integers_and_non_nfc_strings_have_no_canonical_form() {
        for f in [f64::NAN, f64::INFINITY, 1.5, 0.0] {
            assert_eq!(
                to_canonical_bytes(&f).unwrap_err().kind,
                WireErrorKind::Encode,
                "{f}"
            );
        }
        assert!(to_canonical_bytes(&MAX_SAFE_INT).is_ok());
        assert!(to_canonical_bytes(&(-MAX_SAFE_INT)).is_ok());
        assert!(to_canonical_bytes(&(MAX_SAFE_INT + 1)).is_err());
        assert!(to_canonical_bytes(&u64::MAX).is_err());
        assert!(
            to_canonical_bytes("A\u{30A}").is_err(),
            "A + combining ring is not NFC"
        );
        assert!(to_canonical_bytes("\u{C5}").is_ok());
        let mut m = BTreeMap::new();
        m.insert(1u8, "integer key");
        assert!(to_canonical_bytes(&m).is_err());
    }

    #[test]
    fn the_strict_decoder_refuses_what_has_no_canonical_form() {
        let bad: [&[u8]; 9] = [
            br#"{"a":1,"a":2}"#,
            br#"{"x":{"b":true,"b":false}}"#,
            br#"[{"k":0,"k":0}]"#,
            b"1.5",
            b"1e3",
            b"-0",
            b"9007199254740992",
            "\"A\u{30A}\"".as_bytes(),
            b"{\"a\":1} x",
        ];
        for b in bad {
            let e = from_strict_json::<Value>(b).unwrap_err();
            assert_eq!(
                e.kind,
                WireErrorKind::Decode,
                "{}",
                String::from_utf8_lossy(b)
            );
        }
        assert_eq!(
            from_strict_json::<Value>(b"-9007199254740991").unwrap(),
            Value::from(-MAX_SAFE_INT)
        );
    }

    #[test]
    fn canonical_input_must_be_byte_identical() {
        assert!(from_canonical_json::<Value>(br#"{"a":1,"b":[true,null]}"#).is_ok());
        for b in [
            &br#"{"b":1,"a":2}"#[..],
            br#"{"a": 1}"#,
            b"{\"a\":1}\n",
            br#""\u0041""#,
        ] {
            let e = from_canonical_json::<Value>(b).unwrap_err();
            assert_eq!(
                e.kind,
                WireErrorKind::NotCanonical,
                "{}",
                String::from_utf8_lossy(b)
            );
        }
    }
}

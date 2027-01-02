//! Offline demonstration of the normalized candidate contract, not a live VBPL adapter.
use crate::model::Candidate;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write};
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseError(pub &'static str);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Static error descriptions only. Never leak source payloads to logs.
        f.write_str(self.0)
    }
}
impl std::error::Error for ParseError {}

/// Reject duplicate object member names at every depth rather than accepting
/// serde_json Value's otherwise last-write-wins representation. serde_json's
/// default recursion limit remains enabled; input length is bounded below.
pub(crate) struct StrictValue(pub(crate) Value);
impl<'de> serde::Deserialize<'de> for StrictValue {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct StrictVisitor;
        impl<'de> serde::de::Visitor<'de> for StrictVisitor {
            type Value = StrictValue;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON with unique object member names")
            }
            fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<Self::Value, E> {
                Ok(StrictValue(Value::Bool(v)))
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Self::Value, E> {
                Ok(StrictValue(Value::from(v)))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
                Ok(StrictValue(Value::from(v)))
            }
            fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Self::Value, E> {
                serde_json::Number::from_f64(v)
                    .map(|n| StrictValue(Value::Number(n)))
                    .ok_or_else(|| E::custom("invalid JSON number"))
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(StrictValue(Value::String(v.to_owned())))
            }
            fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
                Ok(StrictValue(Value::String(v)))
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(StrictValue(Value::Null))
            }
            fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(StrictValue(Value::Null))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut a = Vec::new();
                while let Some(StrictValue(v)) = seq.next_element::<StrictValue>()? {
                    if a.len() >= 1024 {
                        return Err(serde::de::Error::custom("array too large"));
                    }
                    a.push(v);
                }
                Ok(StrictValue(Value::Array(a)))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut input: A,
            ) -> Result<Self::Value, A::Error> {
                let mut o = Map::new();
                while let Some(k) = input.next_key::<String>()? {
                    if o.contains_key(&k) {
                        return Err(serde::de::Error::custom("duplicate field"));
                    }
                    if o.len() >= 64 {
                        return Err(serde::de::Error::custom("object too large"));
                    }
                    let StrictValue(v) = input.next_value::<StrictValue>()?;
                    o.insert(k, v);
                }
                Ok(StrictValue(Value::Object(o)))
            }
        }
        deserializer.deserialize_any(StrictVisitor)
    }
}

const TOP: &[&str] = &[
    "canonical_url",
    "effective_on",
    "external_id",
    "issued_on",
    "issuer",
    "kind",
    "number_raw",
    "observed_at",
    "provisions",
    "schema_version",
    "source_id",
    "title",
];
const PROVISION: &[&str] = &[
    "label_raw",
    "parent_scope",
    "scope_id",
    "source_anchor",
    "text",
];

fn object<'a>(v: &'a Value, keys: &[&str]) -> Result<&'a Map<String, Value>, ParseError> {
    let obj = v.as_object().ok_or(ParseError("expected object"))?;
    if obj.len() != keys.len() || keys.iter().any(|k| !obj.contains_key(*k)) {
        return Err(ParseError("missing or unsupported field"));
    }
    Ok(obj)
}
fn string<'a>(o: &'a Map<String, Value>, key: &'static str) -> Result<&'a str, ParseError> {
    o.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or(ParseError(key))
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn decimal(b: &[u8]) -> Option<u32> {
    if b.is_empty() || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(b.iter().fold(0, |acc, &x| acc * 10 + u32::from(x - b'0')))
}
pub(crate) fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let (Some(y), Some(m), Some(d)) = (decimal(&b[..4]), decimal(&b[5..7]), decimal(&b[8..]))
    else {
        return false;
    };
    let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let last = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    y >= 1 && d >= 1 && d <= last
}
pub(crate) fn valid_observed_at(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 20 || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'Z' {
        return false;
    }
    s.get(..10).is_some_and(valid_date)
        && decimal(&b[11..13]).is_some_and(|h| h < 24)
        && decimal(&b[14..16]).is_some_and(|m| m < 60)
        && decimal(&b[17..19]).is_some_and(|ss| ss < 60)
}
fn nullable_date(o: &Map<String, Value>, key: &'static str) -> Result<(), ParseError> {
    match &o[key] {
        Value::Null => Ok(()),
        Value::String(s) if valid_date(s) => Ok(()),
        _ => Err(ParseError(key)),
    }
}
fn normalize(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n").nfc().collect()
}
fn canonical(v: &Value) -> Value {
    match v {
        Value::String(s) => Value::String(normalize(s)),
        Value::Array(a) => Value::Array(a.iter().map(canonical).collect()),
        Value::Object(o) => {
            // Sort keys independent of serde_json's object map feature flags;
            // fixed ASCII schema keys have already been validated.
            let sorted: BTreeMap<_, _> = o.iter().map(|(k, v)| (k.clone(), canonical(v))).collect();
            Value::Object(sorted.into_iter().collect())
        }
        other => other.clone(),
    }
}

pub fn parse_synthetic(line: &str) -> Result<Candidate, ParseError> {
    if line.len() > 1024 * 1024 {
        return Err(ParseError("record exceeds 1 MiB"));
    }
    let StrictValue(mut payload) = serde_json::from_str::<StrictValue>(line)
        .map_err(|_| ParseError("invalid JSON or ambiguous member names"))?;
    let fields = object(&payload, TOP)?;
    if fields["schema_version"].as_u64() != Some(1) {
        return Err(ParseError("unsupported schema_version"));
    }
    if string(fields, "source_id")? != "demo" || string(fields, "kind")? != "demo" {
        return Err(ParseError("synthetic demo only"));
    }
    let external = string(fields, "external_id")?;
    if !id(external) {
        return Err(ParseError("invalid external_id"));
    }
    if string(fields, "canonical_url")? != format!("https://example.invalid/{external}") {
        return Err(ParseError("invalid canonical_url"));
    }
    for key in ["number_raw", "issuer", "title"] {
        string(fields, key)?;
    }
    nullable_date(fields, "issued_on")?;
    nullable_date(fields, "effective_on")?;
    let observed_at = string(fields, "observed_at")?.to_owned();
    if !valid_observed_at(&observed_at) {
        return Err(ParseError("invalid observed_at"));
    }
    let rows = fields["provisions"]
        .as_array()
        .ok_or(ParseError("provisions must be array"))?;
    if rows.is_empty() {
        return Err(ParseError("empty provisions"));
    }
    let mut parents = BTreeMap::new();
    for row in rows {
        let p = object(row, PROVISION)?;
        let scope = string(p, "scope_id")?;
        let anchor = string(p, "source_anchor")?;
        if !id(scope) || !id(anchor) {
            return Err(ParseError("invalid provision identifier"));
        }
        string(p, "label_raw")?;
        string(p, "text")?;
        let parent = match &p["parent_scope"] {
            Value::Null => None,
            Value::String(s) if id(s) => Some(s.as_str()),
            _ => return Err(ParseError("invalid parent_scope")),
        };
        if parents.insert(scope, parent).is_some() {
            return Err(ParseError("duplicate scope_id"));
        }
    }
    for scope in parents.keys().copied() {
        let mut visited = BTreeSet::new();
        let mut cursor = Some(scope);
        while let Some(current) = cursor {
            if !visited.insert(current) {
                return Err(ParseError("cyclic scope relationship"));
            }
            cursor = *parents
                .get(current)
                .ok_or(ParseError("missing parent_scope"))?;
        }
    }
    let doc_key = format!("demo:{external}");
    // Exclude observation time but retain original display payload in the candidate.
    payload
        .as_object_mut()
        .expect("validated object")
        .remove("observed_at");
    let normalized = serde_json::to_vec(&canonical(&payload))
        .map_err(|_| ParseError("canonical serialization"))?;
    let mut fingerprint = String::with_capacity(64);
    for byte in Sha256::digest(&normalized) {
        write!(&mut fingerprint, "{byte:02x}").expect("format into String");
    }
    payload
        .as_object_mut()
        .expect("validated object")
        .insert("observed_at".into(), Value::String(observed_at.clone()));
    Ok(Candidate {
        doc_key,
        observed_at,
        fingerprint,
        payload,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIXTURE: &str = include_str!("../tests/fixtures/vbpl/history-v1.jsonl");
    fn sample() -> Value {
        serde_json::from_str(FIXTURE.lines().next().unwrap()).unwrap()
    }
    fn parse(v: Value) -> Result<Candidate, ParseError> {
        parse_synthetic(&v.to_string())
    }

    #[test]
    fn normalized_fingerprint_retains_display_and_ignores_observation_time() {
        let mut first = sample();
        first["title"] = Value::String("Điều\r\nkiện".into());
        let mut second = first.clone();
        second["title"] = Value::String("Đie\u{302}\u{300}u\nkiện".into());
        second["observed_at"] = Value::String("2026-01-03T01:00:00Z".into());
        let a = parse(first).unwrap();
        let b = parse(second).unwrap();
        assert_eq!(a.doc_key, "demo:001");
        assert_eq!(a.fingerprint.len(), 64);
        assert_eq!(a.fingerprint, b.fingerprint);
        assert_ne!(a.payload, b.payload);
    }
    #[test]
    fn strict_dates_and_timestamps() {
        assert!(valid_date("2000-02-29"));
        for d in [
            "1900-02-29",
            "2026-02-30",
            "0000-01-01",
            "2026-13-01",
            "2026-04-31",
        ] {
            assert!(!valid_date(d));
        }
        for t in [
            "2026-02-30T01:02:03Z",
            "2026-01-01T24:00:00Z",
            "2026-01-01T00:00:00+00:00",
            "2026-01-01T00:00:60Z",
        ] {
            assert!(!valid_observed_at(t));
        }
        assert!(valid_observed_at("2024-02-29T23:59:59Z"));
    }
    #[test]
    fn rejects_path_escape_wrong_source_unknown_and_invalid_types() {
        for (k, v) in [
            ("source_id", Value::String("vbpl".into())),
            ("external_id", Value::String("../x".into())),
            (
                "canonical_url",
                Value::String("https://example.invalid/001?x=1".into()),
            ),
            ("schema_version", Value::from(2)),
            ("issued_on", Value::String("2025-02-29".into())),
            ("unsupported", Value::Bool(false)),
        ] {
            let mut a = sample();
            a[k] = v;
            assert!(parse(a).is_err(), "{k}");
        }
    }
    #[test]
    fn rejects_duplicate_keys_and_large_or_deep_input() {
        let line = FIXTURE.lines().next().unwrap();
        // Even identical duplicate keys are ambiguous. Escaped member names
        // compare after JSON decoding so they cannot evade duplicate checks.
        for change in [
            line.replace(
                "\"source_id\":\"demo\"",
                "\"source_id\":\"vbpl\",\"source_id\":\"demo\"",
            ),
            line.replace(
                "\"scope_id\":\"d1\"",
                "\"scope_id\":\"d1\",\"scope_id\":\"d1\"",
            ),
            line.replace(
                "\"source_id\":",
                "\"source_\\u0069d\":\"vbpl\",\"source_id\":",
            ),
        ] {
            assert_ne!(change, line);
            assert!(parse_synthetic(&change).is_err());
        }
        assert!(parse_synthetic(&" ".repeat(1024 * 1024 + 1)).is_err());
        let deep = format!("{}null{}", "[".repeat(200), "]".repeat(200));
        assert!(parse_synthetic(&deep).is_err());
    }
    #[test]
    fn relationship_and_provision_order_participate() {
        let mut a = sample();
        let mut child = a["provisions"][0].clone();
        child["scope_id"] = Value::String("child".into());
        child["parent_scope"] = Value::String("d1".into());
        a["provisions"].as_array_mut().unwrap().push(child);
        let one = parse(a.clone()).unwrap();
        a["provisions"].as_array_mut().unwrap().reverse();
        assert_ne!(one.fingerprint, parse(a.clone()).unwrap().fingerprint);
        a["provisions"][1]["parent_scope"] = Value::String("child".into());
        assert!(parse(a).is_err());
    }
}

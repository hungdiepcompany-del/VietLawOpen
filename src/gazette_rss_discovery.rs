//! Private offline interchange for the Gazette discovery planner/bridge.
//! The receipt shape is only candidate metadata, not a proof or acquisition runtime.
use crate::gazette_rss_candidate::observe_metadata;
use serde::Serialize;
use sha2::{Digest, Sha256};

pub const SOURCE: &str = "gazette_rss";
pub const MODE: &str = "rss_metadata";
pub const EXACT_URL: &str = "https://congbao.chinhphu.vn/cac-van-ban-moi-ban-hanh.rss";
pub const MAX_BODY: usize = 1_048_576;
const MAX_METADATA: usize = 262_144;

#[derive(Debug, PartialEq, Eq)]
pub enum Hold {
    Scope,
    Bounds,
    DigestMismatch,
    InvalidNotice,
    Serialization,
}
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct CandidateBatch {
    pub metadata_json: Vec<String>,
    // Digest of the sorted candidate metadata only, never legal-status or source approval.
    pub next_cursor_sha256: String,
}

#[derive(Serialize)]
struct Notice<'a> {
    schema: u8,
    source: &'static str,
    kind: &'static str,
    legal_status: &'static str,
    title: &'a str,
    notice_url: &'a str,
    rss_published_raw: &'a str,
}
fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Matches the bridge parser contract, with the independent approved response
/// bound additionally supplied by caller. All scope fields must match, but
/// matching them does NOT authenticate a controller or grant network access.
pub fn observe_for_discovery(
    source: &str,
    mode: &str,
    exact_url: &str,
    bytes: &[u8],
    body_sha256: &str,
    max_items: usize,
    max_response_bytes: usize,
) -> Result<CandidateBatch, Hold> {
    if (source, mode, exact_url) != (SOURCE, MODE, EXACT_URL) {
        return Err(Hold::Scope);
    }
    if !(1..=MAX_BODY).contains(&max_response_bytes)
        || !(1..=50).contains(&max_items)
        || bytes.is_empty()
        || bytes.len() > max_response_bytes
    {
        return Err(Hold::Bounds);
    }
    if sha(bytes) != body_sha256 {
        return Err(Hold::DigestMismatch);
    }
    let mut candidates = observe_metadata(bytes).map_err(|_| Hold::InvalidNotice)?;
    if candidates.len() > max_items {
        return Err(Hold::Bounds);
    }
    candidates.sort_unstable_by(|a, b| a.notice_url.cmp(&b.notice_url));
    let metadata_json = candidates
        .iter()
        .map(|c| {
            serde_json::to_string(&Notice {
                schema: 1,
                source: SOURCE,
                kind: "gazette_notice_candidate_only",
                legal_status: "unverified",
                title: &c.title,
                notice_url: &c.notice_url,
                rss_published_raw: &c.published_raw,
            })
            .map_err(|_| Hold::Serialization)
        })
        .collect::<Result<Vec<_>, _>>()?;
    if metadata_json.iter().map(String::len).sum::<usize>() > MAX_METADATA.min(max_response_bytes) {
        return Err(Hold::Bounds);
    }
    let cursor = serde_json::to_vec(&metadata_json).map_err(|_| Hold::Serialization)?;
    Ok(CandidateBatch {
        metadata_json,
        next_cursor_sha256: sha(&cursor),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synthetic_bridge_contract_stays_candidate_only() {
        let a = r#"<item><title>Fixture A</title><link>https://congbao.chinhphu.vn/van-ban/fixture-a</link><pubDate>Fri, 01 Jan 2027 00:00:00 GMT</pubDate><guid>discard</guid></item>"#;
        let b = r#"<item><title>Fixture B</title><link>https://congbao.chinhphu.vn/van-ban/fixture-b</link><pubDate>Sat, 02 Jan 2027 00:00:00 GMT</pubDate><description>discard</description></item>"#;
        let wrap = |x: &str, y: &str| format!("<rss><channel>{x}{y}</channel></rss>");
        let raw = wrap(a, b);
        let reordered = wrap(b, a);
        let parse = |s: &str, cap| {
            observe_for_discovery(
                SOURCE,
                MODE,
                EXACT_URL,
                s.as_bytes(),
                &sha(s.as_bytes()),
                cap,
                4096,
            )
        };
        let out = parse(&raw, 2).unwrap();
        assert_eq!(out, parse(&reordered, 2).unwrap());
        let item: serde_json::Value = serde_json::from_str(&out.metadata_json[0]).unwrap();
        assert_eq!(item.as_object().unwrap().len(), 7);
        assert_eq!(item["kind"], "gazette_notice_candidate_only");
        assert_eq!(item["legal_status"], "unverified");
        assert!(
            item.get("source_key").is_none()
                && item.get("issued_on").is_none()
                && item.get("description").is_none()
        );
        assert_eq!(parse(&raw, 1), Err(Hold::Bounds));
        assert_eq!(
            observe_for_discovery(
                SOURCE,
                MODE,
                EXACT_URL,
                raw.as_bytes(),
                &"0".repeat(64),
                2,
                4096
            ),
            Err(Hold::DigestMismatch)
        );
        assert_eq!(
            observe_for_discovery(
                SOURCE,
                MODE,
                "https://example.invalid/",
                raw.as_bytes(),
                &sha(raw.as_bytes()),
                2,
                4096
            ),
            Err(Hold::Scope)
        );
    }
}

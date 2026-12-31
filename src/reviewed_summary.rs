//! Offline acceptance of one source-bound Worker receipt. A digest proves
//! byte identity, not provider authenticity or semantic correctness. A trusted
//! release controller must independently obtain the receipt and pin the reviewed
//! artifact digest; browser or arbitrary client input must never supply that pin.
use crate::{
    corpus::{CorpusDocument, CorpusError, hex_hash},
    summary::{SummaryBullet, SummaryDraft},
    vbpl::valid_date,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const SOURCE: &str = "9be2e0fc53e46cc81c08e50a44674e48cc4c889eb71aefa9182fbcb0ef55af15";
const VERSION: &str = "098cda19b333ddf6f0ef0a3de52232f1f8dcc5d54ea559eaf76e573c5ebad884";
const PROMPT: &str = "0d2b7c62f6014b0313878af37d2e8fc6ce5bc311f24d94240012b2d8e0383c3c";
const PDF: &str = "a3be08b853f05ce12a0a89ea392ae362b1f71184bb8cd22b05a345b67a6fe44a";
const MODEL: &str = crate::summary_worker::MODEL_ID;
const ANCHOR: &str = "d1";
const SOURCE_BOUND: u32 = 1232;
const OUTPUT_BOUND: u32 = 500;
const RESERVED_NEURONS: u64 = 160;
const MAX_ARTIFACT_BYTES: usize = 8192;

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Usage {
    prompt_tokens: u32,
    completion_tokens: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Draft {
    bullets: Vec<SummaryBullet>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    status: String,
    source_sha256: String,
    prompt_sha256: String,
    document_version_sha256: String,
    anchor: String,
    model: String,
    provider_receipt_id: String,
    draft: Draft,
    usage: Usage,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SemanticBulletReview {
    /// Zero-based position and digest of exact text, anchor and quote tuple.
    index: usize,
    bullet_sha256: String,
    meaning_supported_by_quote_and_section: bool,
    preserves_qualifications_numbers_and_scope: bool,
    no_current_status_claim_or_legal_advice: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    schema_version: u32,
    receipt_sha256: String,
    source_sha256: String,
    prompt_sha256: String,
    document_version_sha256: String,
    anchor: String,
    provider_receipt_id: String,
    /// Digest of the independently retained authenticated capture evidence.
    /// This is not a provider-signed token; trust resides in release review.
    capture_evidence_sha256: String,
    receipt_origin: String,
    worker_version: String,
    reviewer: String,
    reviewed_on: String,
    current_legal_status: String,
    semantic_verdict: String,
    bullets: Vec<SemanticBulletReview>,
}
/// Only returned after exact receipt, source, evidence and semantic-review
/// identity checks. Rendering must still disclose that this is a summary of
/// the historical text and current legal effect is unknown.
pub struct ReviewedSectionSummary {
    bullets: Vec<SummaryBullet>,
    receipt_sha256: String,
    review_sha256: String,
    reviewed_on: String,
}
impl ReviewedSectionSummary {
    pub(crate) fn matches_document(&self, doc: &CorpusDocument) -> bool {
        doc.text().doc_key == "chinhphu:215927"
            && doc.version_hash() == VERSION
            && doc
                .source_proof()
                .is_some_and(|proof| proof.pdf_sha256 == PDF)
            && doc.section(ANCHOR).is_some_and(|section| {
                serde_json::to_vec(&(VERSION, ANCHOR, &section.text))
                    .is_ok_and(|source| sha(&source) == SOURCE)
            })
    }
    pub fn bullets(&self) -> &[SummaryBullet] {
        &self.bullets
    }
    pub fn receipt_sha256(&self) -> &str {
        &self.receipt_sha256
    }
    pub fn review_sha256(&self) -> &str {
        &self.review_sha256
    }
    pub fn reviewed_on(&self) -> &str {
        &self.reviewed_on
    }
    pub fn anchor(&self) -> &'static str {
        ANCHOR
    }
    pub fn model(&self) -> &'static str {
        MODEL
    }
    pub fn current_legal_status(&self) -> &'static str {
        "unknown"
    }
}
fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
}
fn bullet_sha(b: &SummaryBullet) -> Result<String, CorpusError> {
    let bytes = serde_json::to_vec(&(&b.text, &b.anchor, &b.exact_supporting_quote))
        .map_err(|_| CorpusError("bullet serialization"))?;
    Ok(sha(&bytes))
}

/// `trusted_review_sha256` MUST come from a source-controlled release allowlist
/// independently reviewed against private authenticated response evidence. It
/// MUST NOT be supplied by an HTTP request or computed from untrusted bytes
/// on the fly. No production pin/artifact is included in this module.
///
/// This API performs no inference, I/O, network, activation or publication.
pub fn accept_pinned(
    doc: &CorpusDocument,
    receipt_bytes: &[u8],
    review_bytes: &[u8],
    trusted_review_sha256: &str,
) -> Result<ReviewedSectionSummary, CorpusError> {
    if receipt_bytes.is_empty()
        || receipt_bytes.len() > MAX_ARTIFACT_BYTES
        || review_bytes.is_empty()
        || review_bytes.len() > MAX_ARTIFACT_BYTES
        || !hex_hash(trusted_review_sha256)
        || sha(review_bytes) != trusted_review_sha256
    {
        return Err(CorpusError("missing or mismatched trusted semantic review"));
    }
    let section = doc
        .section(ANCHOR)
        .ok_or(CorpusError("missing admitted section"))?;
    let source = serde_json::to_vec(&(VERSION, ANCHOR, &section.text))
        .map_err(|_| CorpusError("source serialization"))?;
    if doc.text().doc_key != "chinhphu:215927"
        || doc.version_hash() != VERSION
        || !doc.source_proof().is_some_and(|p| p.pdf_sha256 == PDF)
        || sha(&source) != SOURCE
    {
        return Err(CorpusError("source is not the exact admitted version"));
    }
    let r: Receipt =
        serde_json::from_slice(receipt_bytes).map_err(|_| CorpusError("invalid Worker receipt"))?;
    if r.status != "DraftUnverified"
        || r.source_sha256 != SOURCE
        || r.prompt_sha256 != PROMPT
        || r.document_version_sha256 != VERSION
        || r.anchor != ANCHOR
        || r.model != MODEL
        || r.provider_receipt_id != PROMPT
        || r.draft.bullets.is_empty()
        || r.draft.bullets.len() > 6
        || !(1..=SOURCE_BOUND).contains(&r.usage.prompt_tokens)
        || !(1..=OUTPUT_BOUND).contains(&r.usage.completion_tokens)
        || (u64::from(r.usage.prompt_tokens) * 31876 + u64::from(r.usage.completion_tokens) * 50488)
            .div_ceil(1_000_000)
            > RESERVED_NEURONS
    {
        return Err(CorpusError("receipt identity or usage mismatch"));
    }
    if r.draft.bullets.iter().any(|b| {
        b.anchor != ANCHOR
            || b.text.contains('\0')
            || b.exact_supporting_quote.contains('\0')
            || b.text.encode_utf16().count() > 1024
    }) {
        return Err(CorpusError("draft outside admitted scope"));
    }
    let draft = SummaryDraft {
        document_version_sha256: r.document_version_sha256.clone(),
        provider: "Cloudflare Workers AI".into(),
        model: r.model.clone(),
        provider_receipt_id: r.provider_receipt_id.clone(),
        prompt_sha256: r.prompt_sha256.clone(),
        bullets: r.draft.bullets,
    };
    draft.check(doc)?;
    let review: Review =
        serde_json::from_slice(review_bytes).map_err(|_| CorpusError("invalid semantic review"))?;
    let receipt_sha256 = sha(receipt_bytes);
    if review.schema_version != 1
        || review.receipt_sha256 != receipt_sha256
        || review.source_sha256 != SOURCE
        || review.prompt_sha256 != PROMPT
        || review.document_version_sha256 != VERSION
        || review.anchor != ANCHOR
        || review.provider_receipt_id != PROMPT
        || !hex_hash(&review.capture_evidence_sha256)
        || review.receipt_origin != "authenticated-worker-response-recorded"
        || !uuid(&review.worker_version)
        || review.reviewer.trim().is_empty()
        || review.reviewer.len() > 128
        || !valid_date(&review.reviewed_on)
        || review.current_legal_status != "unknown"
        || review.semantic_verdict != "accepted"
        || review.bullets.len() != draft.bullets.len()
    {
        return Err(CorpusError("semantic review identity or decision mismatch"));
    }
    for (i, (bullet, assessment)) in draft.bullets.iter().zip(&review.bullets).enumerate() {
        if assessment.index != i
            || assessment.bullet_sha256 != bullet_sha(bullet)?
            || !assessment.meaning_supported_by_quote_and_section
            || !assessment.preserves_qualifications_numbers_and_scope
            || !assessment.no_current_status_claim_or_legal_advice
        {
            return Err(CorpusError("bullet semantic review incomplete"));
        }
    }
    Ok(ReviewedSectionSummary {
        bullets: draft.bullets,
        receipt_sha256,
        review_sha256: trusted_review_sha256.to_owned(),
        reviewed_on: review.reviewed_on,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::real_reader::load_registry;
    // Synthetic in-memory mock only: no provider response or production
    // capture/review is fabricated in repository data.
    fn fixture() -> (CorpusDocument, Receipt, Review) {
        let d = load_registry()
            .unwrap()
            .into_iter()
            .find(|d| d.document.text().doc_key == "chinhphu:215927")
            .unwrap()
            .document;
        let b = SummaryBullet {
            text: "Mẫu kiểm thử nội bộ, không phải tóm tắt AI đã phát hành".into(),
            anchor: ANCHOR.into(),
            exact_supporting_quote: "mỗi người phụ thuộc".into(),
        };
        let a = SemanticBulletReview {
            index: 0,
            bullet_sha256: bullet_sha(&b).unwrap(),
            meaning_supported_by_quote_and_section: true,
            preserves_qualifications_numbers_and_scope: true,
            no_current_status_claim_or_legal_advice: true,
        };
        let r = Receipt {
            status: "DraftUnverified".into(),
            source_sha256: SOURCE.into(),
            prompt_sha256: PROMPT.into(),
            document_version_sha256: VERSION.into(),
            anchor: ANCHOR.into(),
            model: MODEL.into(),
            provider_receipt_id: PROMPT.into(),
            draft: Draft { bullets: vec![b] },
            usage: Usage {
                prompt_tokens: 270,
                completion_tokens: 100,
            },
        };
        let review = Review {
            schema_version: 1,
            receipt_sha256: sha(&serde_json::to_vec(&r).unwrap()),
            source_sha256: SOURCE.into(),
            prompt_sha256: PROMPT.into(),
            document_version_sha256: VERSION.into(),
            anchor: ANCHOR.into(),
            provider_receipt_id: PROMPT.into(),
            capture_evidence_sha256: "a".repeat(64),
            receipt_origin: "authenticated-worker-response-recorded".into(),
            worker_version: "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa".into(),
            reviewer: "mock test".into(),
            reviewed_on: "2026-12-30".into(),
            current_legal_status: "unknown".into(),
            semantic_verdict: "accepted".into(),
            bullets: vec![a],
        };
        (d, r, review)
    }
    #[test]
    fn reviewed_reader_only_for_admitted_section() {
        let (d, mut r, mut a) = fixture();
        r.draft.bullets[0].text = "<em>synthetic sentinel</em>".into();
        a.bullets[0].bullet_sha256 = bullet_sha(&r.draft.bullets[0]).unwrap();
        let rb = serde_json::to_vec(&r).unwrap();
        a.receipt_sha256 = sha(&rb);
        let ab = serde_json::to_vec(&a).unwrap();
        let review = accept_pinned(&d, &rb, &ab, &sha(&ab)).unwrap();
        let pages = crate::real_reader::pages_with_review(Some(&review)).unwrap();
        for doc in load_registry().unwrap() {
            let p = &pages[&format!("{}index.html", doc.route.trim_start_matches('/'))];
            if doc.document.text().doc_key == "chinhphu:215927" {
                assert!(p.contains("&lt;em&gt;synthetic sentinel&lt;/em&gt;"));
                assert!(!p.contains("<em>synthetic sentinel</em>"));
                assert!(p.contains(review.review_sha256()) && p.contains(review.receipt_sha256()));
                assert!(p.contains(&r.draft.bullets[0].exact_supporting_quote));
                assert!(p.contains("Đọc trích dẫn trong Điều 1"));
                assert!(
                    crate::reader_view::render_document(&doc)
                        .unwrap()
                        .contains("Chưa có tóm tắt AI được kiểm chứng")
                );
            } else {
                assert!(p.contains("Chưa có tóm tắt AI được kiểm chứng"));
                assert!(!p.contains("synthetic sentinel"));
            }
        }
    }
    fn check(doc: &CorpusDocument, r: &Receipt, a: &Review) -> bool {
        let mut a = a.clone();
        let rb = serde_json::to_vec(r).unwrap();
        a.receipt_sha256 = sha(&rb);
        let ab = serde_json::to_vec(&a).unwrap();
        accept_pinned(doc, &rb, &ab, &sha(&ab)).is_ok()
    }
    #[test]
    fn exact_receipt_and_review_binding() {
        let (d, r, a) = fixture();
        let rb = serde_json::to_vec(&r).unwrap();
        let ab = serde_json::to_vec(&a).unwrap();
        let accepted = accept_pinned(&d, &rb, &ab, &sha(&ab)).unwrap();
        assert_eq!(accepted.current_legal_status(), "unknown");
        assert_eq!(accepted.anchor(), "d1");
        assert_eq!(accepted.bullets().len(), 1);
        assert!(accept_pinned(&d, &rb, &ab, &"0".repeat(64)).is_err());
        let mut changed = rb.clone();
        changed.push(b' ');
        assert!(accept_pinned(&d, &changed, &ab, &sha(&ab)).is_err());
        assert!(accept_pinned(&d, &rb, &[], &sha(&ab)).is_err());
    }
    #[test]
    fn fail_closed_for_identity_usage_scope_and_semantics() {
        let (d, r, a) = fixture();
        for n in [0, SOURCE_BOUND + 1] {
            let mut b = r.clone();
            b.usage.prompt_tokens = n;
            assert!(!check(&d, &b, &a));
        }
        let mut b = r.clone();
        b.usage.completion_tokens = 501;
        assert!(!check(&d, &b, &a));
        let mut b = r.clone();
        b.model = "other".into();
        assert!(!check(&d, &b, &a));
        let mut b = r.clone();
        b.provider_receipt_id = "a".repeat(64);
        assert!(!check(&d, &b, &a));
        let mut b = r.clone();
        b.draft.bullets[0].anchor = "d2".into();
        assert!(!check(&d, &b, &a));
        let mut b = r.clone();
        b.draft.bullets[0].exact_supporting_quote = "does not occur".into();
        assert!(!check(&d, &b, &a));
        let mut b = r.clone();
        b.draft.bullets[0].text = "changed post-review".into();
        assert!(!check(&d, &b, &a));
        let mut c = a.clone();
        c.current_legal_status = "effective".into();
        assert!(!check(&d, &r, &c));
        let mut c = a.clone();
        c.bullets[0].no_current_status_claim_or_legal_advice = false;
        assert!(!check(&d, &r, &c));
        let mut c = a.clone();
        c.semantic_verdict = "pending".into();
        assert!(!check(&d, &r, &c));
        let mut c = a.clone();
        c.bullets.clear();
        assert!(!check(&d, &r, &c));
    }
}

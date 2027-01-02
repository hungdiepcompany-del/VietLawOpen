//! Private scanned-PDF OCR evidence adapter. No OCR execution, acquisition,
//! source admission, legal-status inference, AI, image/text persistence.
//! Confidence is diagnostic, not a proof of correctness. A distinct,
//! independently pinned visual review is mandatory even at high confidence.
use crate::{
    corpus::hex_hash,
    source_bundle::{AnchorProof, Component, canonical_section_sha256},
    vbpl::valid_date,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScanObservation {
    pub schema: u8,
    pub source_key: String,
    pub pdf_url: String,
    pub pdf_sha256: String,
    pub page_count: u32,
    pub physical_page: u32, // 1-based physical page, not printed pagination
    /// Hash of actual rendered crop bytes; never the complete page by assumption.
    pub crop_sha256: String,
    pub page_pixels: [u32; 2],
    pub crop_rect_pixels: [u32; 4], // left, top, right, bottom
    pub renderer: String,
    pub renderer_version: String,
    pub dpi: u32,
    pub engine: String,
    pub engine_version: String,
    pub language: String,
    /// Digest of exact locally installed language-model set manifest.
    pub model_set_sha256: String,
    /// Hash of exact OCR output for this narrow crop (even if imperfect).
    pub ocr_output_sha256: String,
    /// Reported mean recognized-word confidence, basis points 0..10000,
    /// excluding non-word sentinel scores. Not an accuracy estimate.
    pub mean_word_confidence_bp: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualReview {
    pub schema: u8,
    pub source_key: String,
    pub pdf_sha256: String,
    pub crop_sha256: String,
    pub physical_page: u32,
    pub observation_sha256: String,
    pub reviewed_on: String,
    pub anchor: String,
    pub section_sha256: String,
    pub independent_visual_review: bool,
    pub exact_complete_clause: bool,
    pub normative_nonpersonal_only: bool,
    pub source_identity_independently_verified: bool,
}

/// Supplies independently managed immutable review pins, not caller-supplied
/// assertions embedded in OCR JSON. This adapter cannot authenticate their
/// custody or grant source rights; its output remains a candidate.
pub struct ReviewPins<'a> {
    pub source_key: &'a str,
    pub pdf_sha256: &'a str,
    pub crop_sha256: &'a str,
    pub observation_sha256: &'a str,
    pub review_sha256: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Hold {
    EvidenceBounds,
    EvidencePin,
    ObservationInvalid,
    ReviewIncomplete,
    SectionMismatch,
}
#[derive(Debug, PartialEq, Eq)]
pub struct ReviewedOcrCandidate {
    pub source_key: String,
    pub pdf_sha256: String,
    pub crop_sha256: String,
    pub observation_sha256: String,
    pub review_sha256: String,
    pub diagnostic_confidence_bp: u16,
    /// Source-bundle-compatible *proposed* anchor, not an admitted section.
    pub anchor_candidate: AnchorProof,
}
fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn source_key_valid(s: &str) -> bool {
    s.strip_prefix("chinhphu:").is_some_and(|id| {
        !id.is_empty()
            && id.len() <= 20
            && !id.starts_with('0')
            && id.bytes().all(|b| b.is_ascii_digit())
    })
}
fn version(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}
fn official_pdf(s: &str) -> bool {
    s.strip_prefix("https://datafiles.chinhphu.vn/cpp/files/vbpq/")
        .is_some_and(|p| {
            !p.is_empty()
                && p.len() <= 2048
                && p.ends_with(".pdf")
                && !p.contains("..")
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'-' | b'_'))
        })
}
fn anchor_valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s.as_bytes()[0].is_ascii_lowercase()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
fn crop_valid(o: &ScanObservation) -> bool {
    let [w, h] = o.page_pixels;
    let [l, t, r, b] = o.crop_rect_pixels;
    (1..=8192).contains(&w)
        && (1..=8192).contains(&h)
        && l < r
        && t < b
        && r <= w
        && b <= h
        && u64::from(r - l) * u64::from(b - t) <= 20_000_000
}
/// Bind exact already-reviewed NFC section text to independent visual evidence.
/// No raw OCR contents or reviewed text are copied into the returned record.
/// Caller must obtain lawful source access and verified document identity before
/// independent pins can exist; this doesn't establish corpus completeness.
pub fn review_scanned_clause(
    observation_bytes: &[u8],
    review_bytes: &[u8],
    pins: &ReviewPins<'_>,
    label: &str,
    text: &str,
) -> Result<ReviewedOcrCandidate, Hold> {
    if observation_bytes.is_empty()
        || review_bytes.is_empty()
        || observation_bytes.len() > 8192
        || review_bytes.len() > 8192
        || label.is_empty()
        || label.len() > 256
        || text.trim().is_empty()
        || text.len() > 8192
    {
        return Err(Hold::EvidenceBounds);
    }
    if !source_key_valid(pins.source_key)
        || ![
            pins.pdf_sha256,
            pins.crop_sha256,
            pins.observation_sha256,
            pins.review_sha256,
        ]
        .iter()
        .all(|h| hex_hash(h))
        || sha(observation_bytes) != pins.observation_sha256
        || sha(review_bytes) != pins.review_sha256
    {
        return Err(Hold::EvidencePin);
    }
    let o: ScanObservation =
        serde_json::from_slice(observation_bytes).map_err(|_| Hold::ObservationInvalid)?;
    if o.schema != 1
        || o.source_key != pins.source_key
        || o.pdf_sha256 != pins.pdf_sha256
        || o.crop_sha256 != pins.crop_sha256
        || !official_pdf(&o.pdf_url)
        || !(1..=4096).contains(&o.page_count)
        || !(1..=o.page_count).contains(&o.physical_page)
        || !crop_valid(&o)
        || !(120..=600).contains(&o.dpi)
        || o.renderer != "PyMuPDF"
        || !version(&o.renderer_version)
        || o.engine != "Tesseract"
        || !version(&o.engine_version)
        || !matches!(o.language.as_str(), "vie" | "eng" | "vie+eng")
        || !hex_hash(&o.model_set_sha256)
        || !hex_hash(&o.ocr_output_sha256)
        || o.mean_word_confidence_bp > 10_000
    {
        return Err(Hold::ObservationInvalid);
    }
    let r: VisualReview =
        serde_json::from_slice(review_bytes).map_err(|_| Hold::ReviewIncomplete)?;
    if r.schema != 1
        || r.source_key != o.source_key
        || r.pdf_sha256 != o.pdf_sha256
        || r.crop_sha256 != o.crop_sha256
        || r.physical_page != o.physical_page
        || r.observation_sha256 != pins.observation_sha256
        || !valid_date(&r.reviewed_on)
        || !anchor_valid(&r.anchor)
        || !r.independent_visual_review
        || !r.exact_complete_clause
        || !r.normative_nonpersonal_only
        || !r.source_identity_independently_verified
    {
        return Err(Hold::ReviewIncomplete);
    }
    if !label.nfc().eq(label.chars())
        || !text.nfc().eq(text.chars())
        || canonical_section_sha256(label, text).map_err(|_| Hold::SectionMismatch)?
            != r.section_sha256
    {
        return Err(Hold::SectionMismatch);
    }
    Ok(ReviewedOcrCandidate {
        source_key: o.source_key,
        pdf_sha256: o.pdf_sha256,
        crop_sha256: o.crop_sha256,
        observation_sha256: pins.observation_sha256.into(),
        review_sha256: pins.review_sha256.into(),
        diagnostic_confidence_bp: o.mean_word_confidence_bp,
        anchor_candidate: AnchorProof {
            anchor: r.anchor,
            component: Component::Main,
            pages: vec![o.physical_page],
            section_sha256: r.section_sha256,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synthetic_ocr_candidate_requires_independent_visual_and_source_pins() {
        let pdf = "a".repeat(64);
        let crop = "b".repeat(64);
        let o = ScanObservation {
            schema: 1,
            source_key: "chinhphu:12345".into(),
            pdf_url: "https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/1/fixture.pdf".into(),
            pdf_sha256: pdf.clone(),
            page_count: 3,
            physical_page: 2,
            crop_sha256: crop.clone(),
            page_pixels: [1200, 1600],
            crop_rect_pixels: [20, 100, 780, 380],
            renderer: "PyMuPDF".into(),
            renderer_version: "1.26.6".into(),
            dpi: 180,
            engine: "Tesseract".into(),
            engine_version: "5.5.0".into(),
            language: "eng".into(),
            model_set_sha256: "c".repeat(64),
            ocr_output_sha256: "d".repeat(64),
            mean_word_confidence_bp: 9_900,
        };
        let label = "Điều 1";
        let text = "Nội dung giả lập.";
        let ob = serde_json::to_vec(&o).unwrap();
        let oh = sha(&ob);
        let mut review = VisualReview {
            schema: 1,
            source_key: o.source_key.clone(),
            pdf_sha256: pdf.clone(),
            crop_sha256: crop.clone(),
            physical_page: 2,
            observation_sha256: oh.clone(),
            reviewed_on: "2027-01-02".into(),
            anchor: "dieu-1".into(),
            section_sha256: canonical_section_sha256(label, text).unwrap(),
            independent_visual_review: true,
            exact_complete_clause: true,
            normative_nonpersonal_only: true,
            source_identity_independently_verified: true,
        };
        let rb = serde_json::to_vec(&review).unwrap();
        let rh = sha(&rb);
        let pins = ReviewPins {
            source_key: &o.source_key,
            pdf_sha256: &pdf,
            crop_sha256: &crop,
            observation_sha256: &oh,
            review_sha256: &rh,
        };
        let c = review_scanned_clause(&ob, &rb, &pins, label, text).unwrap();
        assert_eq!(c.anchor_candidate.pages, vec![2]);
        assert_eq!(c.diagnostic_confidence_bp, 9900);
        assert_eq!(
            review_scanned_clause(&ob, &rb, &pins, label, "changed"),
            Err(Hold::SectionMismatch)
        );
        review.independent_visual_review = false;
        let bad = serde_json::to_vec(&review).unwrap();
        let bh = sha(&bad);
        assert_eq!(
            review_scanned_clause(&ob, &bad, &pins, label, text),
            Err(Hold::EvidencePin)
        );
        let matching_but_incomplete = ReviewPins {
            review_sha256: &bh,
            ..pins
        };
        assert_eq!(
            review_scanned_clause(&ob, &bad, &matching_but_incomplete, label, text),
            Err(Hold::ReviewIncomplete)
        );
    }
}

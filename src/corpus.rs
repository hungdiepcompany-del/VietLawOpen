//! Private on-site document intake. Production publication remains disabled.
use crate::vbpl::valid_date;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fmt::Write};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub anchor: String,
    pub label: String,
    pub text: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentText {
    pub doc_key: String,
    pub number: String,
    pub title: String,
    pub issuer: String,
    pub issued_on: Option<String>,
    pub stated_effective_on: Option<String>,
    pub sections: Vec<Section>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfficialSourceProof {
    pub portal_url: String,
    pub signed_pdf_url: String,
    pub pdf_sha256: String,
    pub attribution: String,
    pub reuse_basis_url: String,
    pub attribution_terms_url: String,
    pub reviewed_on: String,
    pub acquisition_method: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorpusError(pub &'static str);
impl std::fmt::Display for CorpusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for CorpusError {}
fn sha(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(64);
    for b in Sha256::digest(bytes) {
        write!(&mut s, "{b:02x}").expect("String");
    }
    s
}
pub(crate) fn hex_hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn official(s: &str) -> bool {
    let Some(t) = s.strip_prefix("https://") else {
        return false;
    };
    let (h, p) = t.split_once('/').unwrap_or((t, ""));
    matches!(
        h,
        "congbao.chinhphu.vn" | "vanban.chinhphu.vn" | "datafiles.chinhphu.vn" | "vbpl.vn"
    ) && !p.is_empty()
        && s.len() <= 2048
        && p.bytes()
            .all(|b| b.is_ascii_graphic() && b != 92 && b != b'<' && b != b'>')
}
// Source-specific reviewed provincial admission. This is deliberately not a host-wide
// allowlist or permission to scrape other records.
const KH_RECORD: &str = "https://congbao.khanhhoa.gov.vn/noi-dung-van-ban/vanbanid/23058";
const KH_PDF: &str =
    "https://congbao.khanhhoa.gov.vn/Portals/0/FileVanBans/03_2026_NQ_H%C4%90ND.signed.pdf";
const KH_SHA: &str = "20c926c24f4fb38d4c08bda001d6d0386cb0ecf4c4012bc33910a87f49e0f5fe";
const KH_ACK: &str =
    "Nguồn: Công báo Khánh Hòa (congbao.khanhhoa.gov.vn), Hội đồng nhân dân tỉnh Khánh Hòa";
fn approved_provincial(key: &str, proof: &OfficialSourceProof) -> bool {
    key == "congbaokhanhhoa:23058"
        && proof.portal_url == KH_RECORD
        && proof.signed_pdf_url == KH_PDF
        && proof.pdf_sha256 == KH_SHA
        && proof.attribution == KH_ACK
        && official(&proof.reuse_basis_url)
        && proof.attribution_terms_url == KH_RECORD
}
// One separately reviewed government portal alias/record. Not a host-wide grant.
const TT130_RECORD: &str = "https://chinhphu.vn/default.aspx?docid=193144&pageid=27160";
const TT130_PDF: &str = "https://datafiles.chinhphu.vn/cpp/files/vbpq/2018/03/130-btc.signed.pdf";
const TT130_SHA: &str = "70790a410002cc3b9f1ad1c40e3ab448d658a54e81da9a7e0172342a2a711a41";
fn approved_tt130_alias(key: &str, proof: &OfficialSourceProof) -> bool {
    key == "chinhphu:193144"
        && proof.portal_url == TT130_RECORD
        && proof.signed_pdf_url == TT130_PDF
        && proof.pdf_sha256 == TT130_SHA
        && proof.attribution == "Nguồn: Cục Thông tin và Truyền thông Chính phủ (www.chinhphu.vn)"
        && proof.reuse_basis_url
            == "https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/10/160-vbhn-vpqh.signed.pdf#page=14"
        && proof.attribution_terms_url == TT130_RECORD
}
fn validate(doc: &DocumentText) -> Result<(), CorpusError> {
    let (n, k) = doc
        .doc_key
        .split_once(':')
        .ok_or(CorpusError("missing source namespace"))?;
    if !matches!(
        n,
        "demo" | "congbao" | "chinhphu" | "vbpl" | "congbaokhanhhoa"
    ) || !id(k)
        || [&doc.number, &doc.title, &doc.issuer]
            .iter()
            .any(|s| s.trim().is_empty() || s.len() > 1024)
        || [&doc.issued_on, &doc.stated_effective_on]
            .iter()
            .any(|s| s.as_deref().is_some_and(|d| !valid_date(d)))
        || doc.sections.is_empty()
        || doc.sections.len() > 1024
    {
        return Err(CorpusError("invalid document fields"));
    }
    let mut seen = BTreeSet::new();
    let mut bytes = 0usize;
    for sec in &doc.sections {
        bytes = bytes
            .checked_add(sec.text.len())
            .ok_or(CorpusError("document too large"))?;
        if !id(&sec.anchor)
            || !seen.insert(&sec.anchor)
            || sec.label.trim().is_empty()
            || sec.label.len() > 1024
            || sec.text.trim().is_empty()
            || bytes > 1024 * 1024
            || sec.text.bytes().any(|b| b == 0)
        {
            return Err(CorpusError("invalid section"));
        }
    }
    Ok(())
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusDocument {
    text: DocumentText,
    source_url: String,
    attribution: String,
    version_hash: String,
    proof: Option<OfficialSourceProof>,
}
impl CorpusDocument {
    pub fn synthetic(text: DocumentText) -> Result<Self, CorpusError> {
        validate(&text)?;
        if !text.doc_key.starts_with("demo:") {
            return Err(CorpusError("demo required"));
        }
        Self::new(
            text,
            "https://example.invalid/fixture".into(),
            "Dữ liệu giả lập".into(),
            None,
        )
    }
    /// Structural provenance validation is NOT source approval or actual permission.
    pub fn official_intake(
        text: DocumentText,
        proof: &OfficialSourceProof,
    ) -> Result<Self, CorpusError> {
        validate(&text)?;
        let source_allowed = if text.doc_key.starts_with("congbaokhanhhoa:") {
            approved_provincial(&text.doc_key, proof)
        } else if text.doc_key == "chinhphu:193144" {
            approved_tt130_alias(&text.doc_key, proof)
        } else {
            [
                &proof.portal_url,
                &proof.signed_pdf_url,
                &proof.reuse_basis_url,
                &proof.attribution_terms_url,
            ]
            .iter()
            .all(|u| official(u))
        };
        if text.doc_key.starts_with("demo:")
            || !source_allowed
            || !hex_hash(&proof.pdf_sha256)
            || !valid_date(&proof.reviewed_on)
            || proof.attribution.trim().is_empty()
            || proof.attribution.len() > 1024
            || proof.acquisition_method != "manual-individual-official-text"
        {
            return Err(CorpusError("invalid source proof"));
        }
        Self::new(
            text,
            proof.portal_url.clone(),
            proof.attribution.clone(),
            Some(proof.clone()),
        )
    }
    fn new(
        text: DocumentText,
        source_url: String,
        attribution: String,
        proof: Option<OfficialSourceProof>,
    ) -> Result<Self, CorpusError> {
        let bytes = serde_json::to_vec(&(
            &text,
            &source_url,
            &attribution,
            proof.as_ref().map(|p| p.pdf_sha256.as_str()),
        ))
        .map_err(|_| CorpusError("serialization"))?;
        Ok(Self {
            text,
            source_url,
            attribution,
            version_hash: sha(&bytes),
            proof,
        })
    }
    pub fn text(&self) -> &DocumentText {
        &self.text
    }
    pub fn source_url(&self) -> &str {
        &self.source_url
    }
    pub fn attribution(&self) -> &str {
        &self.attribution
    }
    pub fn version_hash(&self) -> &str {
        &self.version_hash
    }
    pub fn source_proof(&self) -> Option<&OfficialSourceProof> {
        self.proof.as_ref()
    }
    pub fn requires_source_review(&self) -> bool {
        self.proof.is_some()
    }
    pub fn section(&self, anchor: &str) -> Option<&Section> {
        self.text.sections.iter().find(|s| s.anchor == anchor)
    }
}

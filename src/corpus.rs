//! Private on-site document intake. Production publication remains disabled.
use crate::source_bundle::{SourceBundle, canonical_section_sha256};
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
// Explicit two-record Huế admission; no host-wide permit.
fn approved_hue_pair(key: &str, proof: &OfficialSourceProof) -> bool {
    let expected = match key {
        "huegov:45261" => (
            "https://hue.gov.vn/Trang-chu/He-thong-van-ban-phap-luat/doc/all/vb/45261",
            "https://hue.gov.vn/Portals/0/VBPL/Nam2024/T11/000.00.00.K57-21-2024-NQ-HDND-2024-PL1.pdf",
            "6135d9556a8e19105fba4c4980903db04aafa1ca2c1fa39246d743a5a59f5ac7",
            "Nguồn: Cổng thông tin điện tử Thành phố Huế (hue.gov.vn), Hội đồng nhân dân tỉnh Thừa Thiên Huế",
        ),
        "huegov:63048" => (
            "https://hue.gov.vn/Trang-chu/He-thong-van-ban-phap-luat/doc/all/vb/63048",
            "https://hue.gov.vn/Portals/0/Uploads/VBPL/Nam2026/Thang8/000.00.00.K57-35-2026-NQ-HDND-2026-PL1.pdf",
            "79b9eaa42c951200aca89c5d97378b55179018f3e91cde1704186df11bb9ee68",
            "Nguồn: Cổng thông tin điện tử Thành phố Huế (hue.gov.vn), Hội đồng nhân dân thành phố Huế",
        ),
        _ => return false,
    };
    (
        proof.portal_url.as_str(),
        proof.signed_pdf_url.as_str(),
        proof.pdf_sha256.as_str(),
        proof.attribution.as_str(),
    ) == expected
        && proof.attribution_terms_url == expected.0
        && proof.reuse_basis_url
            == "https://datafiles.chinhphu.vn/cpp/files/vbpq/2026/10/160-vbhn-vpqh.signed.pdf#page=14"
}
fn validate(doc: &DocumentText) -> Result<(), CorpusError> {
    let (n, k) = doc
        .doc_key
        .split_once(':')
        .ok_or(CorpusError("missing source namespace"))?;
    if !matches!(
        n,
        "demo" | "congbao" | "chinhphu" | "vbpl" | "congbaokhanhhoa" | "huegov"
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
    bundle: Option<SourceBundle>,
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
        } else if text.doc_key.starts_with("huegov:") {
            approved_hue_pair(&text.doc_key, proof)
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
    /// Offline provenance validation. The loader must supply a separately reviewed
    /// pinned manifest digest and pin the reviewed record bytes (including metadata).
    /// Never take either trust decision from a request or the manifest being checked.
    pub fn official_bundle_intake(
        text: DocumentText,
        bundle: &SourceBundle,
        reviewed_pin: &str,
        provenance_receipt: &[u8],
    ) -> Result<Self, CorpusError> {
        validate(&text)?;
        bundle
            .verify_provenance_receipt(reviewed_pin, provenance_receipt)
            .map_err(|_| CorpusError("bundle review or receipt mismatch"))?;
        if text.doc_key != bundle.source_doc_key
            || text.number != bundle.number
            || text.sections.len() != bundle.anchors.len()
        {
            return Err(CorpusError("bundle identity or section count mismatch"));
        }
        for (sec, anchor) in text.sections.iter().zip(&bundle.anchors) {
            if sec.anchor != anchor.anchor
                || canonical_section_sha256(&sec.label, &sec.text)
                    .map_err(|_| CorpusError("invalid bundle section"))?
                    != anchor.section_sha256
            {
                return Err(CorpusError("bundle section order or content mismatch"));
            }
        }
        // reviewed_pin equals version_digest(), as checked above. This distinct
        // domain binds metadata + text to BOTH component proofs and the receipt.
        let bytes = serde_json::to_vec(&("vietlawopen/corpus-bundle/v1", &text, reviewed_pin))
            .map_err(|_| CorpusError("serialization"))?;
        Ok(Self {
            text,
            source_url: bundle.portal_url.clone(),
            attribution: bundle.attribution.clone(),
            version_hash: sha(&bytes),
            proof: None,
            bundle: Some(bundle.clone()),
        })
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
            bundle: None,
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
    pub fn source_bundle(&self) -> Option<&SourceBundle> {
        self.bundle.as_ref()
    }
    /// Exact component URL and byte digest for this anchor; unknown anchors
    /// and synthetic sections have no official source.
    pub fn section_source(&self, anchor: &str) -> Option<(&str, &str)> {
        self.section(anchor)?;
        if let Some(proof) = &self.proof {
            return Some((&proof.signed_pdf_url, &proof.pdf_sha256));
        }
        let bundle = self.bundle.as_ref()?;
        let item = bundle.anchors.iter().find(|a| a.anchor == anchor)?;
        let component = bundle
            .components
            .iter()
            .find(|c| c.component == item.component)?;
        Some((&component.exact_url, &component.pdf_sha256))
    }
    pub fn requires_source_review(&self) -> bool {
        self.proof.is_some() || self.bundle.is_some()
    }
    pub fn section(&self, anchor: &str) -> Option<&Section> {
        self.text.sections.iter().find(|s| s.anchor == anchor)
    }
}

#[cfg(test)]
mod bundle_adapter_tests {
    use super::*;
    use crate::source_bundle::{AnchorProof, Component, ComponentProof};
    #[test]
    fn reviewed_bundle_binds_sections_metadata_receipt_and_both_files() {
        let sections = ["main", "annex"]
            .map(|k| Section {
                anchor: k.into(),
                label: format!("Test {k}"),
                text: format!("Synthetic {k}"),
            })
            .to_vec();
        let text = DocumentText {
            doc_key: "chinhphu:9999".into(),
            number: "TEST".into(),
            title: "Fixture".into(),
            issuer: "Synthetic".into(),
            issued_on: None,
            stated_effective_on: None,
            sections,
        };
        let receipt = b"test receipt";
        let mut bundle = SourceBundle {
            schema_version: 2,
            source_doc_key: text.doc_key.clone(),
            number: text.number.clone(),
            portal_url: "https://vanban.chinhphu.vn/test".into(),
            attribution: "TEST".into(),
            attribution_terms_url: "https://vanban.chinhphu.vn/test-terms".into(),
            reuse_basis_url: "https://datafiles.chinhphu.vn/cpp/files/vbpq/test-rights.pdf".into(),
            provenance_receipt_sha256: sha(receipt),
            components: vec![],
            anchors: vec![],
        };
        for (component, s) in [Component::Main, Component::Annex]
            .into_iter()
            .zip(&text.sections)
        {
            bundle.components.push(ComponentProof {
                component,
                exact_url: format!(
                    "https://datafiles.chinhphu.vn/cpp/files/vbpq/test-{}.pdf",
                    s.anchor
                ),
                pdf_sha256: sha(s.anchor.as_bytes()),
                page_count: 1,
                blank_pages: vec![],
            });
            bundle.anchors.push(AnchorProof {
                anchor: s.anchor.clone(),
                component,
                pages: vec![1],
                section_sha256: canonical_section_sha256(&s.label, &s.text).unwrap(),
            });
        }
        let pin = bundle.version_digest().unwrap();
        let intake =
            |d: DocumentText| CorpusDocument::official_bundle_intake(d, &bundle, &pin, receipt);
        let doc = intake(text.clone()).unwrap();
        assert!(doc.requires_source_review() && doc.source_proof().is_none());
        assert_eq!(doc.source_bundle(), Some(&bundle));
        assert!(doc.section_source("absent").is_none());
        for (sec, c) in text.sections.iter().zip(&bundle.components) {
            assert_eq!(
                doc.section_source(&sec.anchor),
                Some((c.exact_url.as_str(), c.pdf_sha256.as_str()))
            );
        }
        assert!(
            CorpusDocument::official_bundle_intake(text.clone(), &bundle, &pin, b"other").is_err()
        );
        assert!(
            CorpusDocument::official_bundle_intake(text.clone(), &bundle, &sha(b"other"), receipt)
                .is_err()
        );
        let mut t = text.clone();
        t.sections.swap(0, 1);
        assert!(intake(t).is_err());
        let mut t = text.clone();
        t.sections[1].label.push('x');
        assert!(intake(t).is_err());
        let mut t = text.clone();
        t.sections[1].text.push('x');
        assert!(intake(t).is_err());
        let mut t = text.clone();
        t.sections.pop();
        assert!(intake(t).is_err());
        let mut t = text.clone();
        t.number.push('x');
        assert!(intake(t).is_err());
        let mut t = text.clone();
        t.doc_key.push('1');
        assert!(intake(t).is_err());
        let mut t = text.clone();
        t.issuer.push('x');
        assert_ne!(intake(t).unwrap().version_hash(), doc.version_hash());
        let mut b = bundle.clone();
        b.components[1].pdf_sha256 = sha(b"new annex");
        assert!(CorpusDocument::official_bundle_intake(text.clone(), &b, &pin, receipt).is_err());
        let updated =
            CorpusDocument::official_bundle_intake(text, &b, &b.version_digest().unwrap(), receipt)
                .unwrap();
        assert_ne!(updated.version_hash(), doc.version_hash());
    }
}

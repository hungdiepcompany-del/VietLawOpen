//! Offline multi-file provenance contract. No fetch, source admission or
//! assertion of legal effect. Caller must provide independently trusted pins.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Component {
    Main,
    Annex,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentProof {
    pub component: Component,
    pub exact_url: String,
    pub pdf_sha256: String,
    pub page_count: u32,
    /// Physical one-based PDF pages independently verified entirely blank.
    pub blank_pages: Vec<u32>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorProof {
    pub anchor: String,
    pub component: Component,
    /// Physical pages of this component, NOT concatenated page numbers.
    pub pages: Vec<u32>,
    /// Domain-separated hash of canonical JSON [review-normalized label, text].
    pub section_sha256: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceBundle {
    pub schema_version: u32,
    pub source_doc_key: String,
    pub number: String,
    pub portal_url: String,
    pub attribution: String,
    pub attribution_terms_url: String,
    pub reuse_basis_url: String,
    /// SHA-256 of exact independently reviewed provenance/rights receipt.
    pub provenance_receipt_sha256: String,
    pub components: Vec<ComponentProof>,
    /// Document reading order; IDs must be unique across components.
    pub anchors: Vec<AnchorProof>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleError(pub &'static str);
fn hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn safe_text(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && !s.chars().any(char::is_control)
}
fn valid_url(s: &str, prefix: &str) -> bool {
    safe_text(s, 2048)
        && s.starts_with(prefix)
        && s.len() > prefix.len()
        && !s.chars().any(char::is_whitespace)
        && !s.contains(['#', '\\', '@'])
        && !s.contains("/../")
        && !s.contains("/./")
}
fn valid_pages(p: &[u32], total: u32) -> bool {
    p.iter().all(|&x| x > 0 && x <= total) && p.windows(2).all(|w| w[0] < w[1])
}
fn valid_anchor(a: &str) -> bool {
    safe_text(a, 96)
        && a.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && a.as_bytes()[0].is_ascii_lowercase()
}
/// Hash exact already-reviewed UTF-8 normalized label and body as a JSON tuple.
/// Do not trim, collapse whitespace, re-normalize or hash only the body.
/// This binds label and text unambiguously even if either contains a delimiter.
pub fn canonical_section_sha256(label: &str, text: &str) -> Result<String, BundleError> {
    if !safe_text(label, 4096)
        || text.is_empty()
        || text.len() > 2_000_000
        || text
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(BundleError("invalid normalized section"));
    }
    let encoded =
        serde_json::to_vec(&(label, text)).map_err(|_| BundleError("serialize section failed"))?;
    let mut bytes = b"vietlawopen/source-bundle/section/v1\0".to_vec();
    bytes.extend_from_slice(&encoded);
    Ok(hash(&bytes))
}
fn valid_doc_key(s: &str) -> bool {
    s.strip_prefix("chinhphu:").is_some_and(|id| {
        !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit())
    })
}
impl SourceBundle {
    /// Validate structural completeness, not textual accuracy. Exact pins from
    /// reviewed source evidence remain required before material can be trusted.
    pub fn validate(&self) -> Result<(), BundleError> {
        if self.schema_version != 2
            || !valid_doc_key(&self.source_doc_key)
            || !safe_text(&self.number, 160)
            || !hex(&self.provenance_receipt_sha256)
            || !valid_url(&self.attribution_terms_url, "https://vanban.chinhphu.vn/")
            || !valid_url(
                self.reuse_basis_url.split('#').next().unwrap_or(""),
                "https://datafiles.chinhphu.vn/cpp/files/vbpq/",
            )
            || !safe_text(&self.reuse_basis_url, 2048)
            || !valid_url(&self.portal_url, "https://vanban.chinhphu.vn/")
            || !safe_text(&self.attribution, 512)
            || self.components.len() != 2
            || self.components[0].component != Component::Main
            || self.components[1].component != Component::Annex
            || self.anchors.is_empty()
            || self.anchors.len() > 4096
        {
            return Err(BundleError("invalid bundle identity/order"));
        }
        let mut urls = BTreeSet::new();
        let mut hashes = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for c in &self.components {
            if !valid_url(
                &c.exact_url,
                "https://datafiles.chinhphu.vn/cpp/files/vbpq/",
            ) || !c.exact_url.ends_with(".pdf")
                || !hex(&c.pdf_sha256)
                || !urls.insert(&c.exact_url)
                || !hashes.insert(&c.pdf_sha256)
                || c.page_count == 0
                || c.page_count > 4096
                || !valid_pages(&c.blank_pages, c.page_count)
                || c.blank_pages.len() == c.page_count as usize
            {
                return Err(BundleError("invalid or duplicate component"));
            }
            let mut covered: BTreeSet<u32> = c.blank_pages.iter().copied().collect();
            for a in self.anchors.iter().filter(|a| a.component == c.component) {
                if !valid_anchor(&a.anchor)
                    || !ids.insert(&a.anchor)
                    || !hex(&a.section_sha256)
                    || a.pages.is_empty()
                    || !valid_pages(&a.pages, c.page_count)
                    || a.pages
                        .iter()
                        .any(|p| c.blank_pages.binary_search(p).is_ok())
                {
                    return Err(BundleError("invalid, duplicate or blank-page anchor"));
                }
                covered.extend(a.pages.iter().copied());
            }
            if covered.len() != c.page_count as usize {
                return Err(BundleError("uncovered component page"));
            }
        }
        if self
            .anchors
            .windows(2)
            .any(|w| w[0].component > w[1].component)
        {
            return Err(BundleError("invalid reading order"));
        }
        Ok(())
    }
    /// Domain-separated deterministic digest of typed ordered JSON. Struct
    /// serialization field order is fixed by schema v2. Vec order is bound.
    pub fn version_digest(&self) -> Result<String, BundleError> {
        self.validate()?;
        let encoded = serde_json::to_vec(self).map_err(|_| BundleError("serialize failed"))?;
        let mut bytes = b"vietlawopen/source-bundle/v2\0".to_vec();
        bytes.extend_from_slice(&encoded);
        Ok(hash(&bytes))
    }
    /// A structurally valid self-asserted bundle is not independently reviewed.
    /// Supply the exact expected digest from a separately reviewed allowlist.
    pub fn verify_review_pin(&self, expected: &str) -> Result<(), BundleError> {
        if !hex(expected) || self.version_digest()? != expected {
            return Err(BundleError("reviewed bundle digest mismatch"));
        }
        Ok(())
    }
    /// No PDF parsing here: count remains a reviewer observation.
    pub fn verify_component_bytes(
        &self,
        component: Component,
        bytes: &[u8],
    ) -> Result<(), BundleError> {
        self.validate()?;
        let c = self
            .components
            .iter()
            .find(|c| c.component == component)
            .ok_or(BundleError("component absent"))?;
        if hash(bytes) != c.pdf_sha256 {
            return Err(BundleError("component bytes mismatch"));
        }
        Ok(())
    }
    pub fn verify_provenance_receipt(
        &self,
        expected_pin: &str,
        receipt: &[u8],
    ) -> Result<(), BundleError> {
        self.verify_review_pin(expected_pin)?;
        if hash(receipt) != self.provenance_receipt_sha256 {
            return Err(BundleError("provenance receipt mismatch"));
        }
        Ok(())
    }
    pub fn verify_section(&self, anchor: &str, label: &str, text: &str) -> Result<(), BundleError> {
        self.validate()?;
        let a = self
            .anchors
            .iter()
            .find(|a| a.anchor == anchor)
            .ok_or(BundleError("anchor absent"))?;
        if canonical_section_sha256(label, text)? != a.section_sha256 {
            return Err(BundleError("section bytes mismatch"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Synthetic byte strings and never-fetched placeholder URLs, not law.
    fn fixture() -> SourceBundle {
        SourceBundle {
            schema_version: 2,
            source_doc_key: "chinhphu:99999999999999999999".into(),
            number: "TEST-ONLY".into(),
            portal_url: "https://vanban.chinhphu.vn/test-fixture-only".into(),
            attribution: "TEST ONLY".into(),
            attribution_terms_url: "https://vanban.chinhphu.vn/test-fixture-terms".into(),
            reuse_basis_url:
                "https://datafiles.chinhphu.vn/cpp/files/vbpq/test-only-rights.pdf#page=1".into(),
            provenance_receipt_sha256: hash(b"test independent receipt"),
            components: vec![
                ComponentProof {
                    component: Component::Main,
                    exact_url: "https://datafiles.chinhphu.vn/cpp/files/vbpq/test-only-main.pdf"
                        .into(),
                    pdf_sha256: hash(b"test-only main"),
                    page_count: 3,
                    blank_pages: vec![3],
                },
                ComponentProof {
                    component: Component::Annex,
                    exact_url: "https://datafiles.chinhphu.vn/cpp/files/vbpq/test-only-annex.pdf"
                        .into(),
                    pdf_sha256: hash(b"test-only annex"),
                    page_count: 2,
                    blank_pages: vec![],
                },
            ],
            anchors: vec![
                AnchorProof {
                    anchor: "test-one".into(),
                    component: Component::Main,
                    pages: vec![1, 2],
                    section_sha256: canonical_section_sha256("TEST LABEL", "test section").unwrap(),
                },
                AnchorProof {
                    anchor: "test-two".into(),
                    component: Component::Main,
                    pages: vec![2],
                    section_sha256: canonical_section_sha256("TEST LABEL", "test second").unwrap(),
                },
                AnchorProof {
                    anchor: "form-test".into(),
                    component: Component::Annex,
                    pages: vec![1, 2],
                    section_sha256: canonical_section_sha256("TEST LABEL", "test form").unwrap(),
                },
            ],
        }
    }
    #[test]
    fn exact_bundle_and_tampering() {
        let b = fixture();
        let pin = b.version_digest().unwrap();
        assert_eq!(b.clone().version_digest().unwrap(), pin);
        assert!(b.verify_review_pin(&pin).is_ok());
        assert!(
            b.verify_component_bytes(Component::Annex, b"test-only annex")
                .is_ok()
        );
        assert!(
            b.verify_component_bytes(Component::Main, b"test-only annex")
                .is_err()
        );
        assert!(
            b.verify_section("form-test", "TEST LABEL", "test form")
                .is_ok()
        );
        assert!(
            b.verify_section("form-test", "TEST LABEL", "tampered")
                .is_err()
        );
        assert!(
            b.verify_section("form-test", "CHANGED LABEL", "test form")
                .is_err()
        );
        assert!(
            b.verify_provenance_receipt(&pin, b"test independent receipt")
                .is_ok()
        );
        assert!(
            b.verify_provenance_receipt(&pin, b"tampered receipt")
                .is_err()
        );
        let identity_edits: [fn(&mut SourceBundle); 5] = [
            |v| v.source_doc_key = "chinhphu:99999999999999999998".into(),
            |v| v.number = "TEST-ALTERED".into(),
            |v| v.attribution = "TEST ALTERED".into(),
            |v| v.reuse_basis_url.push('2'),
            |v| v.provenance_receipt_sha256 = hash(b"other receipt"),
        ];
        for edit in identity_edits {
            let mut other = b.clone();
            edit(&mut other);
            assert!(other.verify_review_pin(&pin).is_err());
        }
        let mut other = b.clone();
        other.anchors.swap(0, 1);
        assert!(other.validate().is_ok());
        assert!(other.verify_review_pin(&pin).is_err());
        other = b.clone();
        other.components[1].exact_url.push_str(".pdf");
        assert!(other.verify_review_pin(&pin).is_err());
    }
    #[test]
    fn invalid_coverage_and_identity_rejected() {
        let b = fixture();
        let edits: [fn(&mut SourceBundle); 10] = [
            |v| v.components[1].component = Component::Main,
            |v| v.components[1].pdf_sha256 = v.components[0].pdf_sha256.clone(),
            |v| v.components[1].exact_url = v.components[0].exact_url.clone(),
            |v| v.anchors[2].anchor = v.anchors[0].anchor.clone(),
            |v| v.anchors[2].pages = vec![1],
            |v| v.anchors[0].pages = vec![1, 2, 3],
            |v| v.anchors[0].pages = vec![0, 1, 2],
            |v| v.anchors[2].pages = vec![2, 1],
            |v| {
                v.components[1].exact_url =
                    "https://datafiles.chinhphu.vn.evil.invalid/cpp/files/vbpq/fixture.pdf".into()
            },
            |v| v.components[0].blank_pages.clear(),
        ];
        for edit in edits {
            let mut other = b.clone();
            edit(&mut other);
            assert!(other.validate().is_err());
        }
    }
}

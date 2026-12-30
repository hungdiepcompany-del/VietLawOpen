//! Manual, metadata-only source observations. No fetch, parser, registry, legal
//! status, admission, scheduler, or AI side effects. Results remain private.
use crate::{
    corpus::{CorpusError, hex_hash},
    vbpl::valid_date,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    GovernmentPortal,
    KhanhHoaGazette,
}

/// Schema v1: a manual metadata observation, never an entitlement to fetch
/// or publish. Dates observed in record metadata are not legal-status evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub schema_version: u32,
    pub provider: Provider,
    pub source_id: String,
    pub portal_url: String,
    pub observed_portal_url: String,
    pub title: String,
    pub number: String,
    pub issuer: String,
    pub jurisdiction: String,
    pub issued_on: Option<String>,
    pub stated_effective_on: Option<String>,
    pub observed_on: String,
    pub pdf_url: Option<String>,
    pub pdf_sha256: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Disposition {
    MissingPdfEvidence,
    NewReviewRequired,
    ChangedReviewRequired,
    UnchangedObservation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct QueueEntry {
    pub source_key: String,
    pub metadata_sha256: String,
    pub disposition: Disposition,
    pub receipt: Receipt,
    pub comparison_metadata_sha256: Option<String>,
    pub comparison_pdf_sha256: Option<String>,
}
fn normalized(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn sane(s: &str, limit: usize) -> bool {
    !s.trim().is_empty() && s.len() <= limit && !s.chars().any(char::is_control)
}
fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn government_observed_url(url: &str, id: &str) -> bool {
    if !strict_url(url, "vanban.chinhphu.vn") {
        return false;
    }
    let Some((path, query)) = url.split_once('?') else {
        return false;
    };
    if !matches!(
        path,
        "https://vanban.chinhphu.vn/" | "https://vanban.chinhphu.vn/default.aspx"
    ) {
        return false;
    }
    let mut ids = query
        .split('&')
        .filter_map(|pair| pair.strip_prefix("docid="));
    ids.next() == Some(id) && ids.next().is_none()
}
fn strict_url(url: &str, host: &str) -> bool {
    let prefix = format!("https://{host}/");
    let Some(path) = url.strip_prefix(&prefix) else {
        return false;
    };
    !path.is_empty()
        && url.len() <= 2048
        && !path.contains('#')
        && !path.contains("..")
        && path
            .bytes()
            .all(|b| b.is_ascii_graphic() && !matches!(b, b'\\' | b'<' | b'>' | b'"' | b'\''))
}
impl Receipt {
    fn source_key(&self) -> String {
        let ns = match self.provider {
            Provider::GovernmentPortal => "chinhphu",
            Provider::KhanhHoaGazette => "congbaokhanhhoa",
        };
        format!("{ns}:{}", self.source_id)
    }
    fn validate(&self) -> Result<(), CorpusError> {
        let id = &self.source_id;
        if self.schema_version != 1
            || id.is_empty()
            || id.len() > 20
            || !id.bytes().all(|b| b.is_ascii_digit())
            || id.starts_with('0')
            || !sane(&self.title, 4096)
            || !sane(&self.number, 128)
            || !sane(&self.issuer, 512)
            || !sane(&self.jurisdiction, 256)
            || !valid_date(&self.observed_on)
            || self.issued_on.as_ref().is_some_and(|d| !valid_date(d))
            || self
                .stated_effective_on
                .as_ref()
                .is_some_and(|d| !valid_date(d))
            || self.pdf_sha256.as_ref().is_some_and(|s| !hex_hash(s))
            || self.pdf_sha256.is_some() && self.pdf_url.is_none()
        {
            return Err(CorpusError("invalid manual source receipt"));
        }
        let good_url = match self.provider {
            Provider::GovernmentPortal => {
                // Canonical record identity for queue deduplication. Preserve exact
                // official URL from reviewed intake separately, not a fetched URL.
                self.portal_url == format!("https://vanban.chinhphu.vn/?docid={id}&pageid=27160")
                    && government_observed_url(&self.observed_portal_url, id)
                    && self
                        .pdf_url
                        .as_ref()
                        .is_none_or(|u| strict_url(u, "datafiles.chinhphu.vn"))
            }
            Provider::KhanhHoaGazette => {
                self.portal_url
                    == format!("https://congbao.khanhhoa.gov.vn/noi-dung-van-ban/vanbanid/{id}")
                    && self.observed_portal_url == self.portal_url
                    && self.jurisdiction == "Khánh Hòa"
                    && self
                        .pdf_url
                        .as_ref()
                        .is_none_or(|u| strict_url(u, "congbaokhanhhoa.gov.vn"))
            }
        };
        if !good_url {
            return Err(CorpusError("source identity or official URL mismatch"));
        }
        Ok(())
    }
    fn metadata_digest(&self) -> Result<String, CorpusError> {
        self.validate()?;
        // Serialization of a fixed ordered tuple avoids ambiguous delimiters.
        // Observation date and PDF hash are deliberately independent.
        let payload = serde_json::to_vec(&(
            self.schema_version,
            self.source_key(),
            &self.portal_url,
            normalized(&self.title),
            normalized(&self.number),
            normalized(&self.issuer),
            normalized(&self.jurisdiction),
            &self.issued_on,
            &self.stated_effective_on,
            &self.pdf_url,
        ))
        .map_err(|_| CorpusError("source metadata digest"))?;
        Ok(hash(&payload))
    }
}

/// Reviewed baseline receipts are manual comparison input, never a registry
/// authority. Pass only actual source metadata from current reviewed manifests.
/// Same-day conflicting receipts fail closed, while identical duplicates coalesce.
/// Historical versions are retained by the caller; no file is modified here.
pub fn compare(
    observed: &[Receipt],
    reviewed_baseline: &[Receipt],
) -> Result<Vec<QueueEntry>, CorpusError> {
    let mut baseline = BTreeMap::new();
    for r in reviewed_baseline {
        let digest = r.metadata_digest()?;
        if r.pdf_sha256.is_none() || baseline.insert(r.source_key(), (r, digest)).is_some() {
            return Err(CorpusError("baseline missing PDF or duplicate identity"));
        }
    }
    let mut queue = BTreeMap::<(String, String), QueueEntry>::new();
    for r in observed {
        let metadata_sha256 = r.metadata_digest()?;
        let source_key = r.source_key();
        let previous = baseline.get(&source_key);
        // A historical observation predating baseline belongs in a distinct
        // history review, not a misleading current change queue.
        if previous.is_some_and(|(p, _)| r.observed_on < p.observed_on) {
            return Err(CorpusError("observation predates reviewed baseline"));
        }
        let disposition = if r.pdf_sha256.is_none() {
            Disposition::MissingPdfEvidence
        } else if let Some((p, digest)) = previous {
            if metadata_sha256 == *digest && r.pdf_sha256 == p.pdf_sha256 {
                Disposition::UnchangedObservation
            } else {
                Disposition::ChangedReviewRequired
            }
        } else {
            Disposition::NewReviewRequired
        };
        let qkey = (source_key.clone(), r.observed_on.clone());
        let entry = QueueEntry {
            source_key,
            metadata_sha256,
            disposition,
            receipt: r.clone(),
            comparison_metadata_sha256: previous.map(|(_, d)| d.clone()),
            comparison_pdf_sha256: previous.and_then(|(p, _)| p.pdf_sha256.clone()),
        };
        if let Some(old) = queue.insert(qkey, entry.clone())
            && old != entry
        {
            return Err(CorpusError("conflicting same-date observation"));
        }
    }
    Ok(queue.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Receipt {
        Receipt {
            schema_version: 1,
            provider: Provider::GovernmentPortal,
            source_id: "123".into(),
            portal_url: "https://vanban.chinhphu.vn/?docid=123&pageid=27160".into(),
            observed_portal_url:
                "https://vanban.chinhphu.vn/default.aspx?classid=1&docid=123&pageid=27160".into(),
            title: "Văn bản ví dụ".into(),
            number: "01/2026".into(),
            issuer: "Ví dụ".into(),
            jurisdiction: "Toàn quốc".into(),
            issued_on: Some("2026-12-01".into()),
            stated_effective_on: Some("2027-03-01".into()),
            observed_on: "2026-12-30".into(),
            pdf_url: Some("https://datafiles.chinhphu.vn/example.pdf".into()),
            pdf_sha256: Some("a".repeat(64)),
        }
    }
    #[test]
    fn bounded_queue_not_admission() {
        let p = sample();
        let mut changed = p.clone();
        changed.observed_on = "2026-12-31".into();
        assert_eq!(
            compare(std::slice::from_ref(&changed), std::slice::from_ref(&p)).unwrap()[0]
                .disposition,
            Disposition::UnchangedObservation
        );
        changed.pdf_sha256 = Some("b".repeat(64));
        assert_eq!(
            compare(std::slice::from_ref(&changed), std::slice::from_ref(&p)).unwrap()[0]
                .disposition,
            Disposition::ChangedReviewRequired
        );
        changed.pdf_sha256 = None;
        assert_eq!(
            compare(&[changed], std::slice::from_ref(&p)).unwrap()[0].disposition,
            Disposition::MissingPdfEvidence
        );
        assert_eq!(
            compare(std::slice::from_ref(&p), &[]).unwrap()[0].disposition,
            Disposition::NewReviewRequired
        );
        let mut v = p.clone();
        v.title = "Văn bản   ví dụ".into();
        assert_eq!(
            compare(&[v], &[p]).unwrap()[0].disposition,
            Disposition::UnchangedObservation
        );
    }
    #[test]
    fn identity_and_conflicts_fail_closed() {
        let p = sample();
        let mut q = p.clone();
        q.portal_url = "https://vanban.chinhphu.vn.evil.test/?docid=123&pageid=27160".into();
        assert!(compare(&[q], &[]).is_err());
        let mut q = p.clone();
        q.title = "Khác".into();
        assert!(compare(&[q, p.clone()], &[]).is_err());
        let mut q = p.clone();
        q.observed_on = "2026-12-29".into();
        assert!(compare(&[q], std::slice::from_ref(&p)).is_err());
        let mut q = p.clone();
        q.provider = Provider::KhanhHoaGazette;
        q.portal_url = "https://congbao.khanhhoa.gov.vn/noi-dung-van-ban/vanbanid/123".into();
        q.observed_portal_url = q.portal_url.clone();
        q.pdf_url = Some("https://congbaokhanhhoa.gov.vn/example.pdf".into());
        assert!(compare(&[q.clone()], &[]).is_err());
        q.jurisdiction = "Khánh Hòa".into();
        assert!(compare(&[q], &[]).is_ok());
    }
}

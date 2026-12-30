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
    HuePortal,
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
    // Only the exact alternate host locator already reviewed for TT130.
    if id == "193144" && url == "https://chinhphu.vn/default.aspx?docid=193144&pageid=27160" {
        return true;
    }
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
// Individual reviewed records only. This is not a host-wide permission
// to request, ingest, or publish documents. Pin the reviewed baseline digest;
// a later observed digest for the exact URL is a private review candidate.
fn hue_reviewed_source(id: &str) -> Option<(&'static str, &'static str)> {
    match id {
        "45261" => Some((
            "https://hue.gov.vn/Portals/0/VBPL/Nam2024/T11/000.00.00.K57-21-2024-NQ-HDND-2024-PL1.pdf",
            "6135d9556a8e19105fba4c4980903db04aafa1ca2c1fa39246d743a5a59f5ac7",
        )),
        "63048" => Some((
            "https://hue.gov.vn/Portals/0/Uploads/VBPL/Nam2026/Thang8/000.00.00.K57-35-2026-NQ-HDND-2026-PL1.pdf",
            "79b9eaa42c951200aca89c5d97378b55179018f3e91cde1704186df11bb9ee68",
        )),
        _ => None,
    }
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
            Provider::HuePortal => "huegov",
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
        if self.provider == Provider::GovernmentPortal && id == "219043" {
            // NĐ301 has a main PDF and a distinct annex PDF. Receipt v1 cannot
            // represent both digests, so a single-PDF observation cannot be
            // labeled unchanged. Defer to manual multi-component review.
            return Err(CorpusError(
                "source requires manual multi-component PDF review",
            ));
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
            Provider::HuePortal => hue_reviewed_source(id).is_some_and(|(exact_pdf, _)| {
                self.portal_url
                    == format!(
                        "https://hue.gov.vn/Trang-chu/He-thong-van-ban-phap-luat/doc/all/vb/{id}"
                    )
                    && self.observed_portal_url == self.portal_url
                    && self.jurisdiction == "Huế"
                    && self.pdf_url.as_ref().is_none_or(|u| u == exact_pdf)
            }),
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
        if r.provider == Provider::HuePortal
            && !hue_reviewed_source(&r.source_id)
                .is_some_and(|(_, pin)| r.pdf_sha256.as_deref() == Some(pin))
        {
            return Err(CorpusError("Huế baseline must match reviewed PDF digest"));
        }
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
    fn hue_sample(id: &str) -> Receipt {
        let (url, sha) = hue_reviewed_source(id).unwrap();
        let mut r = sample();
        r.provider = Provider::HuePortal;
        r.source_id = id.into();
        r.portal_url =
            format!("https://hue.gov.vn/Trang-chu/He-thong-van-ban-phap-luat/doc/all/vb/{id}");
        r.observed_portal_url = r.portal_url.clone();
        r.jurisdiction = "Huế".into();
        r.pdf_url = Some(url.into());
        r.pdf_sha256 = Some(sha.into());
        r
    }

    #[test]
    fn hue_exact_sources_private_changes_only() {
        for id in ["45261", "63048"] {
            let r = hue_sample(id);
            let mut q = r.clone();
            q.observed_on = "2026-12-31".into();
            let baseline = std::slice::from_ref(&r);
            let result = compare(std::slice::from_ref(&q), baseline).unwrap();
            assert_eq!(result[0].source_key, format!("huegov:{id}"));
            assert_eq!(result[0].disposition, Disposition::UnchangedObservation);
            q.pdf_sha256 = Some("0".repeat(64));
            assert_eq!(
                compare(std::slice::from_ref(&q), baseline).unwrap()[0].disposition,
                Disposition::ChangedReviewRequired
            );
            assert_eq!(
                compare(std::slice::from_ref(&q), &[]).unwrap()[0].disposition,
                Disposition::NewReviewRequired
            );
            assert!(compare(&[], std::slice::from_ref(&q)).is_err());
            q.pdf_sha256 = None;
            q.pdf_url = None;
            assert_eq!(
                compare(std::slice::from_ref(&q), baseline).unwrap()[0].disposition,
                Disposition::MissingPdfEvidence
            );
            let mut q = r.clone();
            q.jurisdiction = "Toàn quốc".into();
            assert!(compare(&[q], baseline).is_err());
            let mut q = r.clone();
            q.pdf_url = Some("https://hue.gov.vn/unreviewed.pdf".into());
            assert!(compare(&[q], baseline).is_err());
            let mut q = r.clone();
            q.observed_portal_url = format!("{}?alternate=1", q.portal_url);
            assert!(compare(&[q], baseline).is_err());
            let mut q = r.clone();
            q.source_id = "99999".into();
            q.portal_url =
                "https://hue.gov.vn/Trang-chu/He-thong-van-ban-phap-luat/doc/all/vb/99999".into();
            q.observed_portal_url = q.portal_url.clone();
            assert!(compare(&[q], &[]).is_err());
        }
    }

    #[test]
    fn bundle_identity_defers_and_nullable_dates_remain_supported() {
        let mut r = sample();
        r.source_id = "219043".into();
        r.portal_url = "https://vanban.chinhphu.vn/?docid=219043&pageid=27160".into();
        r.observed_portal_url = r.portal_url.clone();
        assert_eq!(
            compare(&[r], &[]).unwrap_err().0,
            "source requires manual multi-component PDF review"
        );
        let mut r = sample();
        r.issued_on = None;
        r.stated_effective_on = None;
        assert_eq!(
            compare(&[r], &[]).unwrap()[0].disposition,
            Disposition::NewReviewRequired
        );
    }

    #[test]
    fn tt130_exact_reviewed_alias_only() {
        let mut r = sample();
        r.source_id = "193144".into();
        r.portal_url = "https://vanban.chinhphu.vn/?docid=193144&pageid=27160".into();
        r.observed_portal_url = "https://chinhphu.vn/default.aspx?docid=193144&pageid=27160".into();
        assert_eq!(
            compare(std::slice::from_ref(&r), &[]).unwrap()[0].source_key,
            "chinhphu:193144"
        );
        r.observed_portal_url.push_str("&extra=1");
        assert!(compare(&[r], &[]).is_err());
        let mut r = sample();
        r.observed_portal_url = "https://chinhphu.vn/default.aspx?docid=123&pageid=27160".into();
        assert!(compare(&[r], &[]).is_err());
    }
}

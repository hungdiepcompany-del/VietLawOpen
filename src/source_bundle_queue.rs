//! Private, offline re-comparison of receipts for the one reviewed two-file source.
//! Observed hashes are operator assertions, not fetched bytes, new admission or legal status.
use crate::corpus::{CorpusDocument, CorpusError, hex_hash};
use crate::source_bundle::{Component, SourceBundle};
use crate::vbpl::valid_date;
use serde::{Deserialize, Serialize};

// These are historical trusted pins, not values chosen by the receipt author.
// CORPUS additionally binds metadata, not only the bundle and its section text.
const KEY: &str = "chinhphu:219043";
const BUNDLE: &str = "df3a13b3a9b55725856988cf2f460fc9d2629f25f2b4a2010cab2305e19b6cbf";
const PROVENANCE: &str = "e75101bfdb605d4b08e99c90abf32b31d3ed8920c155233be463cbcfe6bc23e4";
const CORPUS: &str = "a7988bb397c84e9cc3100c91d9b6d0d7aacc3e5d86c5abf52ac64d3372d99f02";
const REVIEWED_ON: &str = "2026-12-30";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub schema_version: u32,
    pub reviewed_baseline: Option<Receipt>,
    pub observed: Receipt,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub source_doc_key: String,
    pub number: String,
    pub portal_url: String,
    /// Identifies the historical review against which observed component hashes are compared.
    pub bundle_version_sha256: String,
    pub provenance_receipt_sha256: String,
    pub attribution: String,
    pub attribution_terms_url: String,
    pub reuse_basis_url: String,
    pub observed_on: String,
    pub components: Vec<ObservedComponent>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ObservedComponent {
    pub component: Component,
    pub exact_url: String,
    pub pdf_sha256: Option<String>,
}
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Disposition {
    Unchanged,
    ChangedReviewRequired,
    DeferredMissingComponentEvidence,
    DeferredMissingReviewedBaseline,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub purpose: &'static str,
    pub comparison_basis: &'static str,
    pub schema_version: u32,
    pub source_doc_key: &'static str,
    pub reviewed_bundle_version_sha256: &'static str,
    pub corpus_version_sha256: &'static str,
    pub provenance_receipt_sha256: &'static str,
    pub disposition: Disposition,
    pub changed_components: Vec<Component>,
    pub missing_components: Vec<Component>,
}

fn evidence(
    r: &Receipt,
    b: &SourceBundle,
) -> Result<(Vec<Component>, Vec<Component>), CorpusError> {
    if r.source_doc_key != KEY
        || r.number != b.number
        || r.portal_url != b.portal_url
        || r.bundle_version_sha256 != BUNDLE
        || r.provenance_receipt_sha256 != PROVENANCE
        || r.attribution != b.attribution
        || r.attribution_terms_url != b.attribution_terms_url
        || r.reuse_basis_url != b.reuse_basis_url
        || !valid_date(&r.observed_on)
        || r.observed_on.as_str() < REVIEWED_ON
        || r.components.len() > 2
    {
        return Err(CorpusError(
            "invalid bundle receipt identity, rights, date or scope",
        ));
    }
    if r.components
        .windows(2)
        .any(|w| w[0].component >= w[1].component)
    {
        return Err(CorpusError("duplicate or noncanonical component order"));
    }
    let mut changed = Vec::new();
    let mut missing = Vec::new();
    for original in &b.components {
        match r
            .components
            .iter()
            .find(|c| c.component == original.component)
        {
            None => missing.push(original.component),
            Some(c) => {
                if c.exact_url != original.exact_url {
                    return Err(CorpusError("component URL outside reviewed receipt"));
                }
                match c.pdf_sha256.as_deref() {
                    None => missing.push(original.component),
                    Some(h) if !hex_hash(h) => {
                        return Err(CorpusError("invalid observed component digest"));
                    }
                    Some(h) if h != original.pdf_sha256 => changed.push(original.component),
                    Some(_) => (),
                }
            }
        }
    }
    Ok((changed, missing))
}

/// No storage, network, admission or status mutation. Incomplete evidence never yields unchanged.
/// A valid absent baseline takes precedence over incomplete observations; report still lists gaps.
pub fn compare(input: &Input, doc: &CorpusDocument) -> Result<Report, CorpusError> {
    let b = doc
        .source_bundle()
        .ok_or(CorpusError("not a reviewed bundle"))?;
    if input.schema_version != 2
        || b.source_doc_key != KEY
        || doc.version_hash() != CORPUS
        || b.provenance_receipt_sha256 != PROVENANCE
        || b.verify_review_pin(BUNDLE).is_err()
    {
        return Err(CorpusError("unsupported or unpinned source bundle"));
    }
    let (changed_components, missing_components) = evidence(&input.observed, b)?;
    let disposition = if let Some(r) = &input.reviewed_baseline {
        let (changed, missing) = evidence(r, b)?;
        if !changed.is_empty() || !missing.is_empty() || r.observed_on != REVIEWED_ON {
            return Err(CorpusError(
                "baseline incomplete, changed or not the historical review date",
            ));
        }
        if !missing_components.is_empty() {
            Disposition::DeferredMissingComponentEvidence
        } else if !changed_components.is_empty() {
            Disposition::ChangedReviewRequired
        } else {
            Disposition::Unchanged
        }
    } else {
        Disposition::DeferredMissingReviewedBaseline
    };
    Ok(Report {
        purpose: "private offline component digest comparison; not source admission or legal status",
        comparison_basis: "caller-asserted evidence relative to exact reviewed historical bundle; no fetch performed",
        schema_version: 2,
        source_doc_key: KEY,
        reviewed_bundle_version_sha256: BUNDLE,
        corpus_version_sha256: CORPUS,
        provenance_receipt_sha256: PROVENANCE,
        disposition,
        changed_components,
        missing_components,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::real_reader::load_registry;

    fn sample(doc: &CorpusDocument) -> Input {
        let b = doc.source_bundle().unwrap();
        let r = Receipt {
            source_doc_key: KEY.into(),
            number: b.number.clone(),
            portal_url: b.portal_url.clone(),
            bundle_version_sha256: BUNDLE.into(),
            provenance_receipt_sha256: PROVENANCE.into(),
            attribution: b.attribution.clone(),
            attribution_terms_url: b.attribution_terms_url.clone(),
            reuse_basis_url: b.reuse_basis_url.clone(),
            observed_on: REVIEWED_ON.into(),
            components: b
                .components
                .iter()
                .map(|c| ObservedComponent {
                    component: c.component,
                    exact_url: c.exact_url.clone(),
                    pdf_sha256: Some(c.pdf_sha256.clone()),
                })
                .collect(),
        };
        Input {
            schema_version: 2,
            reviewed_baseline: Some(r.clone()),
            observed: r,
        }
    }
    #[test]
    fn complete_partial_and_changed_offline_comparisons() {
        let registry = load_registry().unwrap();
        let d = registry
            .iter()
            .map(|d| d.corpus_document())
            .find(|d| d.text().doc_key == KEY)
            .unwrap();
        let mut i = sample(d);
        let s = serde_json::to_value(compare(&i, d).unwrap()).unwrap();
        assert_eq!(s["disposition"], "unchanged");
        assert_eq!(
            s["purpose"],
            "private offline component digest comparison; not source admission or legal status"
        );
        assert_eq!(
            s["comparison_basis"],
            "caller-asserted evidence relative to exact reviewed historical bundle; no fetch performed"
        );
        i.observed.components[1].pdf_sha256 = Some("a".repeat(64));
        let r = compare(&i, d).unwrap();
        assert_eq!(r.disposition, Disposition::ChangedReviewRequired);
        assert_eq!(r.changed_components, [Component::Annex]);
        i.observed.components.remove(0);
        let r = compare(&i, d).unwrap();
        assert_eq!(r.disposition, Disposition::DeferredMissingComponentEvidence);
        assert_eq!(r.missing_components, [Component::Main]);
        assert_eq!(r.changed_components, [Component::Annex]);
        i.observed.components[0].pdf_sha256 = None;
        assert_eq!(
            compare(&i, d).unwrap().missing_components,
            [Component::Main, Component::Annex]
        );
        i.reviewed_baseline = None;
        assert_eq!(
            compare(&i, d).unwrap().disposition,
            Disposition::DeferredMissingReviewedBaseline
        );
    }

    #[test]
    fn malformed_forged_or_unreviewed_evidence_is_rejected() {
        let registry = load_registry().unwrap();
        let d = registry
            .iter()
            .map(|d| d.corpus_document())
            .find(|d| d.text().doc_key == KEY)
            .unwrap();
        let original = sample(d);
        for mutate in [
            |i: &mut Input| i.reviewed_baseline.as_mut().unwrap().components[0].pdf_sha256 = None,
            |i: &mut Input| {
                i.reviewed_baseline.as_mut().unwrap().components[1].pdf_sha256 =
                    Some("b".repeat(64))
            },
            |i: &mut Input| i.reviewed_baseline.as_mut().unwrap().observed_on = "2026-12-31".into(),
            |i: &mut Input| {
                i.reviewed_baseline.as_mut().unwrap().observed_on = "2099-01-01".into();
                i.observed.observed_on = "2099-01-01".into();
            },
            |i: &mut Input| i.observed.components[1].component = Component::Main,
            |i: &mut Input| i.observed.components[1].exact_url.push_str("?changed"),
            |i: &mut Input| i.observed.components[0].pdf_sha256 = Some("bad".into()),
            |i: &mut Input| i.observed.reuse_basis_url.clear(),
            |i: &mut Input| i.observed.source_doc_key.push('0'),
            |i: &mut Input| i.observed.attribution_terms_url.clear(),
            |i: &mut Input| i.observed.provenance_receipt_sha256.clear(),
            |i: &mut Input| i.observed.bundle_version_sha256.clear(),
            |i: &mut Input| i.observed.observed_on = "2026-02-31".into(),
            |i: &mut Input| i.schema_version = 1,
        ] {
            let mut i = original.clone();
            mutate(&mut i);
            assert!(compare(&i, d).is_err());
        }
        let mut fake = d.text().clone();
        fake.title.push_str(" altered");
        let fake = CorpusDocument::official_bundle_intake(
            fake,
            d.source_bundle().unwrap(),
            BUNDLE,
            include_bytes!("../data/evidence/nd301-provenance-review.json"),
        )
        .unwrap();
        assert!(compare(&original, &fake).is_err());
    }
}

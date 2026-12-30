//! Validates evidence links in a draft, not legal status or semantic truth.
use crate::corpus::{CorpusDocument, CorpusError, hex_hash};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SummaryBullet {
    pub text: String,
    pub anchor: String,
    pub exact_supporting_quote: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SummaryDraft {
    pub document_version_sha256: String,
    pub provider: String,
    pub model: String,
    pub provider_receipt_id: String,
    pub prompt_sha256: String,
    pub bullets: Vec<SummaryBullet>,
}
pub struct EvidenceCheckedDraft<'a> {
    pub draft: &'a SummaryDraft,
}
impl SummaryDraft {
    pub fn check<'a>(
        &'a self,
        doc: &CorpusDocument,
    ) -> Result<EvidenceCheckedDraft<'a>, CorpusError> {
        if self.document_version_sha256 != doc.version_hash()
            || !hex_hash(&self.prompt_sha256)
            || self.bullets.is_empty()
            || self.bullets.len() > 12
            || [&self.provider, &self.model, &self.provider_receipt_id]
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > 256)
        {
            return Err(CorpusError("wrong version or missing provenance"));
        }
        let mut seen = BTreeSet::new();
        for b in &self.bullets {
            if b.text.trim().is_empty()
                || b.text.len() > 2048
                || b.exact_supporting_quote.trim().is_empty()
                || b.exact_supporting_quote.len() > 4096
                || !seen.insert((&b.anchor, &b.text))
            {
                return Err(CorpusError("invalid bullet"));
            }
            let sec = doc
                .section(&b.anchor)
                .ok_or(CorpusError("missing source anchor"))?;
            if !sec.text.contains(&b.exact_supporting_quote) {
                return Err(CorpusError("quote mismatch"));
            }
        }
        Ok(EvidenceCheckedDraft { draft: self })
    }
}

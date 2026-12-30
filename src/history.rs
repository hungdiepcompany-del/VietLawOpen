//! In-memory synthetic P1 history. Input is a validated, canonical Candidate.
//! No durable-state or publication guarantees are provided by this module.

use crate::model::Candidate;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Appended,
    Unchanged,
    QuarantineLate,
    Conflict,
}

#[derive(Default)]
struct DocumentHistory {
    versions: Vec<Candidate>,
    // Canonical UTC second timestamps sort chronologically. Keep even unchanged
    // observations, both for the watermark and for detecting conflicting replay.
    observations: BTreeMap<String, String>,
}

struct Batch {
    rows: Vec<Candidate>,
    effects: Vec<Effect>,
}

#[derive(Default)]
pub struct History {
    documents: HashMap<String, DocumentHistory>,
    quarantine: Vec<Candidate>,
    batches: HashMap<String, Batch>,
}

impl History {
    pub fn ingest(&mut self, candidate: Candidate) -> Effect {
        let doc = self.documents.entry(candidate.doc_key.clone()).or_default();
        let effect = if let Some(fingerprint) = doc.observations.get(&candidate.observed_at) {
            if fingerprint == &candidate.fingerprint {
                return Effect::Unchanged;
            }
            Effect::Conflict
        } else if doc
            .observations
            .last_key_value()
            .is_some_and(|(latest, _)| latest > &candidate.observed_at)
        {
            Effect::QuarantineLate
        } else {
            doc.observations
                .insert(candidate.observed_at.clone(), candidate.fingerprint.clone());
            if doc
                .versions
                .last()
                .is_some_and(|version| version.fingerprint == candidate.fingerprint)
            {
                return Effect::Unchanged;
            }
            doc.versions.push(candidate);
            return Effect::Appended;
        };

        if !self.quarantine.contains(&candidate) {
            self.quarantine.push(candidate);
        }
        effect
    }

    /// Submission order is significant. Exact batch replay returns the original
    /// effects without mutating any state; reusing an ID with different rows fails.
    pub fn ingest_batch(
        &mut self,
        batch_id: &str,
        rows: Vec<Candidate>,
    ) -> Result<Vec<Effect>, &'static str> {
        if let Some(batch) = self.batches.get(batch_id) {
            return if batch.rows == rows {
                Ok(batch.effects.clone())
            } else {
                Err("batch id already used with different rows")
            };
        }

        let effects: Vec<_> = rows
            .iter()
            .cloned()
            .map(|candidate| self.ingest(candidate))
            .collect();
        self.batches.insert(
            batch_id.to_owned(),
            Batch {
                rows,
                effects: effects.clone(),
            },
        );
        Ok(effects)
    }

    pub fn versions(&self, doc_key: &str) -> &[Candidate] {
        self.documents
            .get(doc_key)
            .map_or(&[], |doc| doc.versions.as_slice())
    }

    /// Number of distinct quarantined candidates; does not include legal versions.
    pub fn quarantined(&self) -> usize {
        self.quarantine.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vbpl::parse_synthetic;

    fn fixtures() -> Vec<Candidate> {
        include_str!("../tests/fixtures/vbpl/history-v1.jsonl")
            .lines()
            .take(7)
            .map(|line| parse_synthetic(line).unwrap())
            .collect()
    }

    #[test]
    fn replay_and_reversion_keep_distinct_legal_versions() {
        let rows = fixtures();
        let mut history = History::default();
        let effects = history.ingest_batch("b1", rows.clone()).unwrap();

        assert_eq!(
            effects,
            [
                Effect::Appended,
                Effect::Unchanged,
                Effect::Unchanged,
                Effect::Appended,
                Effect::Appended,
                Effect::Appended,
                Effect::QuarantineLate,
            ]
        );
        assert_eq!(
            history.versions("demo:001"),
            &[rows[0].clone(), rows[3].clone(), rows[4].clone()]
        );
        assert_eq!(history.versions("demo:002"), &[rows[5].clone()]);
        assert!(history.versions("demo:unknown").is_empty());
        assert_eq!(history.quarantined(), 1);

        assert_eq!(history.ingest_batch("b1", rows.clone()).unwrap(), effects);
        assert_eq!(history.quarantined(), 1);
        assert_eq!(history.versions("demo:001").len(), 3);

        let mut changed = rows.clone();
        changed.push(rows[0].clone());
        assert!(history.ingest_batch("b1", changed).is_err());
        assert_eq!(history.quarantined(), 1);
        assert_eq!(history.versions("demo:001").len(), 3);
    }

    #[test]
    fn unchanged_observation_advances_watermark_and_conflict_is_quarantined() {
        let rows = fixtures();
        let mut history = History::default();

        assert_eq!(history.ingest(rows[0].clone()), Effect::Appended);
        assert_eq!(history.ingest(rows[2].clone()), Effect::Unchanged);
        assert_eq!(history.ingest(rows[6].clone()), Effect::QuarantineLate);
        assert_eq!(history.ingest(rows[0].clone()), Effect::Unchanged);

        let mut conflict = rows[3].clone();
        conflict.observed_at = rows[2].observed_at.clone();
        assert_eq!(history.ingest(conflict.clone()), Effect::Conflict);
        assert_eq!(history.ingest(conflict), Effect::Conflict);
        assert_eq!(history.quarantined(), 2);
        assert_eq!(history.versions("demo:001"), &[rows[0].clone()]);

        assert_eq!(history.ingest(rows[3].clone()), Effect::Appended);
        assert_eq!(history.versions("demo:001").len(), 2);
    }
}

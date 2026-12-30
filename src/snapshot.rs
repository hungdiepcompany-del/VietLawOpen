//! Synthetic snapshot linkage. This module does not read or publish real law.
use crate::history::{Effect, History};
use crate::model::Candidate;
use crate::snapshot_model::{
    Bundle, MAX_BUNDLE_BYTES, MAX_EVENTS, MAX_ROWS, SnapshotError, safe_id,
};
use crate::validity::{Action, Decision, Event, Status, resolve};
use crate::vbpl::{parse_synthetic, valid_date, valid_observed_at};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionRecord {
    pub version_id: String,
    pub doc_key: String,
    pub observed_at: String,
    pub fingerprint: String,
    scopes: BTreeSet<String>,
    candidate: Candidate,
}
impl VersionRecord {
    /// Display payload of this exact historical synthetic version, not the latest observation.
    pub fn payload(&self) -> &serde_json::Value {
        self.candidate.payload()
    }
}
pub struct Snapshot {
    versions: BTreeMap<String, VersionRecord>,
    events: Vec<Event>,
    effects: BTreeMap<String, Vec<Effect>>,
    quarantine_count: usize,
    unresolved_conflicts: Vec<(String, String)>,
}
fn scope_ids(c: &Candidate) -> BTreeSet<String> {
    let rows = c.payload()["provisions"]
        .as_array()
        .expect("validated parser");
    let parents: BTreeSet<_> = rows
        .iter()
        .filter_map(|v| v["parent_scope"].as_str())
        .collect();
    rows.iter()
        .map(|v| v["scope_id"].as_str().expect("validated parser"))
        .filter(|id| !parents.contains(id))
        .map(str::to_owned)
        .collect()
}
fn unknown(on_date: &str, known_at: &str, reason: &str) -> Decision {
    Decision {
        status: Status::Unknown,
        scope_id: None,
        on_date: on_date.into(),
        known_at: known_at.into(),
        version_id: None,
        evidence: Vec::new(),
        reason: reason.into(),
        checked_through: None,
        parts: Vec::new(),
    }
}
fn trusted_link(s: &str) -> bool {
    s.len() <= 512
        && s.strip_prefix("https://example.invalid/")
            .is_some_and(|tail| {
                let (path, fragment) = tail
                    .split_once('#')
                    .map_or((tail, None), |(p, f)| (p, Some(f)));
                path.split('/').all(safe_id) && fragment.is_none_or(safe_id)
            })
}
fn visible(e: &Event, known_at: &str) -> bool {
    e.verified && (!valid_observed_at(&e.known_at) || e.known_at.as_str() <= known_at)
}
fn covers(e: &Event, on_date: &str) -> bool {
    e.start_on.as_deref().is_none_or(|d| d <= on_date)
        && e.end_exclusive.as_deref().is_none_or(|d| on_date < d)
        && e.checked_through.as_deref().is_none_or(|d| on_date <= d)
}
impl Snapshot {
    pub fn build(bundle: &Bundle) -> Result<Self, SnapshotError> {
        if bundle.schema_version != 1
            || bundle.batches.len() > MAX_ROWS
            || bundle.events.len() > MAX_EVENTS
        {
            return Err(SnapshotError("unsupported or oversized snapshot schema"));
        }
        let mut bytes = 0usize;
        let mut rows_count = 0usize;
        let mut history = History::default();
        let mut known = BTreeSet::new();
        let mut batches = BTreeMap::new();
        let mut effects = BTreeMap::new();
        let mut unresolved_conflicts = Vec::new();
        for batch in &bundle.batches {
            if !safe_id(&batch.batch_id) || batch.rows.is_empty() {
                return Err(SnapshotError("invalid batch id or empty batch"));
            }
            rows_count = rows_count
                .checked_add(batch.rows.len())
                .ok_or(SnapshotError("too many rows"))?;
            if rows_count > MAX_ROWS {
                return Err(SnapshotError("too many rows"));
            }
            for row in &batch.rows {
                bytes = bytes
                    .checked_add(row.len())
                    .ok_or(SnapshotError("bundle too large"))?;
                if bytes > MAX_BUNDLE_BYTES {
                    return Err(SnapshotError("bundle too large"));
                }
            }
            if let Some(original) = batches.get(&batch.batch_id) {
                if *original != &batch.rows {
                    return Err(SnapshotError("batch id reused with different input"));
                }
                continue;
            }
            batches.insert(batch.batch_id.clone(), &batch.rows);
            let rows = batch
                .rows
                .iter()
                .map(|r| {
                    parse_synthetic(r).map_err(|_| SnapshotError("invalid synthetic observation"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            known.extend(rows.iter().map(|c| c.doc_key().to_owned()));
            let run = history
                .ingest_batch(&batch.batch_id, rows.clone())
                .map_err(SnapshotError)?;
            for (candidate, effect) in rows.iter().zip(&run) {
                if *effect == Effect::Conflict {
                    unresolved_conflicts.push((
                        candidate.doc_key().to_owned(),
                        candidate.observed_at().to_owned(),
                    ));
                }
            }
            effects.insert(batch.batch_id.clone(), run);
        }
        let mut versions = BTreeMap::new();
        for doc in known {
            for (i, c) in history.versions(&doc).iter().enumerate() {
                let version_id = format!("{doc}-v{:06}", i + 1);
                if !version_id.strip_prefix("demo:").is_some_and(safe_id) {
                    return Err(SnapshotError("version id too long"));
                }
                versions.insert(
                    version_id.clone(),
                    VersionRecord {
                        version_id,
                        doc_key: doc.clone(),
                        observed_at: c.observed_at().to_owned(),
                        fingerprint: c.fingerprint().to_owned(),
                        scopes: scope_ids(c),
                        candidate: c.clone(),
                    },
                );
            }
        }
        // Size bound applies to every event field as well as input rows; no real-source URLs.
        let mut event_ids = BTreeSet::new();
        for e in &bundle.events {
            if !safe_id(&e.event_id)
                || !event_ids.insert(&e.event_id)
                || !trusted_link(&e.evidence_url)
                || !e.target_doc.strip_prefix("demo:").is_some_and(safe_id)
                || !e.basis_doc.strip_prefix("demo:").is_some_and(safe_id)
                || e.target_scope.as_deref().is_some_and(|s| !safe_id(s))
                || e.basis_scope.as_deref().is_some_and(|s| !safe_id(s))
                || e.version_id
                    .as_deref()
                    .is_some_and(|s| !s.strip_prefix("demo:").is_some_and(safe_id))
                || !valid_observed_at(&e.known_at)
                || [&e.start_on, &e.end_exclusive, &e.checked_through]
                    .into_iter()
                    .any(|s| s.as_deref().is_some_and(|d| !valid_date(d)))
            {
                return Err(SnapshotError("invalid or non-synthetic event"));
            }
        }
        Ok(Self {
            versions,
            events: bundle.events.clone(),
            effects,
            quarantine_count: history.quarantined(),
            unresolved_conflicts,
        })
    }
    pub fn versions(&self) -> impl Iterator<Item = &VersionRecord> {
        self.versions.values()
    }
    pub fn version(&self, id: &str) -> Option<&VersionRecord> {
        self.versions.get(id)
    }
    pub fn effects(&self, batch_id: &str) -> Option<&[Effect]> {
        self.effects.get(batch_id).map(Vec::as_slice)
    }
    pub fn quarantined(&self) -> usize {
        self.quarantine_count
    }
    fn reference(&self, e: &Event) -> Option<&VersionRecord> {
        let v = self.versions.get(e.version_id.as_deref()?)?;
        if v.doc_key != e.target_doc
            || v.observed_at > e.known_at
            || e.target_scope
                .as_ref()
                .is_some_and(|s| !v.scopes.contains(s))
        {
            return None;
        }
        // Event carries basis_doc and optional stable scope, not a basis version. Require
        // the basis to be present by known_at and the scope unambiguous across its known versions.
        let mut bases = self
            .versions
            .values()
            .filter(|b| b.doc_key == e.basis_doc && b.observed_at <= e.known_at)
            .peekable();
        bases.peek()?;
        if e.basis_scope
            .as_ref()
            .is_some_and(|s| bases.any(|b| !b.scopes.contains(s)))
        {
            return None;
        }
        Some(v)
    }
    pub fn resolve(&self, doc_key: &str, on_date: &str, known_at: &str) -> Decision {
        if !doc_key.strip_prefix("demo:").is_some_and(safe_id)
            || !valid_date(on_date)
            || !valid_observed_at(known_at)
        {
            return unknown(on_date, known_at, "invalid synthetic query");
        }
        let all: Vec<_> = self
            .events
            .iter()
            .filter(|e| {
                visible(e, known_at) && e.end_exclusive.as_deref().is_none_or(|end| on_date < end)
            })
            .collect();
        // Validate linked evidence transitively, without allowing unrelated docs to poison a query.
        let mut reachable = BTreeSet::from([doc_key.to_owned()]);
        loop {
            let before = reachable.len();
            for e in &all {
                if reachable.contains(&e.target_doc) {
                    reachable.insert(e.basis_doc.clone());
                }
            }
            if reachable.len() == before {
                break;
            }
        }
        if self
            .unresolved_conflicts
            .iter()
            .any(|(doc, when)| reachable.contains(doc) && when.as_str() <= known_at)
        {
            return unknown(
                on_date,
                known_at,
                "unresolved same-observation conflict in linked history",
            );
        }
        let mut linked = Vec::new();
        let mut invalid_links = Vec::new();
        for e in all
            .into_iter()
            .filter(|e| reachable.contains(&e.target_doc))
        {
            if self.reference(e).is_none() {
                invalid_links.push(e.evidence_url.clone());
            }
            linked.push(e.clone());
        }
        if !invalid_links.is_empty() {
            let mut d = unknown(
                on_date,
                known_at,
                "missing or incompatible historical version or basis reference",
            );
            invalid_links.sort();
            invalid_links.dedup();
            d.evidence = invalid_links;
            return d;
        }
        // Select scope shape from dated, cited historical versions, not latest observation.
        let relevant: Vec<_> = linked
            .iter()
            .filter(|e| e.target_doc == doc_key && covers(e, on_date))
            .collect();
        let voters = if relevant.is_empty() {
            linked
                .iter()
                .filter(|e| {
                    e.target_doc == doc_key
                        && e.action == Action::ConfirmActive
                        && e.start_on.as_deref().is_some_and(|d| on_date < d)
                })
                .collect()
        } else {
            relevant
        };
        let shapes: BTreeSet<_> = voters
            .iter()
            .filter_map(|e| self.reference(e).map(|v| v.scopes.clone()))
            .collect();
        if shapes.len() != 1 {
            let mut d = unknown(
                on_date,
                known_at,
                "missing or ambiguous historical scope shape",
            );
            d.evidence = voters.iter().map(|e| e.evidence_url.clone()).collect();
            d.evidence.sort();
            d.evidence.dedup();
            return d;
        }
        let scopes: Vec<_> = shapes.into_iter().next().unwrap().into_iter().collect();
        linked.retain(|e| {
            e.target_doc != doc_key
                || e.start_on.as_deref().is_none_or(|day| day <= on_date)
                || e.target_scope
                    .as_ref()
                    .is_none_or(|scope| scopes.contains(scope))
        });
        let mut d = resolve(doc_key, &scopes, &linked, on_date, known_at);
        // No invented or newer version may escape the resolver through an aggregate.
        self.validate_decision(&mut d, doc_key, known_at);
        d
    }
    fn validate_decision(&self, d: &mut Decision, doc_key: &str, known_at: &str) {
        for part in &mut d.parts {
            self.validate_decision(part, doc_key, known_at);
        }
        if let Some(v) = &d.version_id {
            let ok = self.versions.get(v).is_some_and(|r| {
                r.doc_key == doc_key
                    && r.observed_at.as_str() <= known_at
                    && d.scope_id.as_ref().is_none_or(|s| r.scopes.contains(s))
            });
            if !ok {
                d.version_id = None;
                d.status = Status::Unknown;
                d.reason = "unverified historical version".into();
            }
        } else if matches!(d.status, Status::Active | Status::Draft) && d.parts.is_empty() {
            d.status = Status::Unknown;
            d.reason = "no confirmed historical version".into();
        }
        if d.parts.iter().any(|p| p.status == Status::Unknown) {
            d.status = Status::Unknown;
            d.version_id = None;
            d.reason = "at least one unresolved historical scope".into();
        }
    }
}

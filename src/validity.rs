//! Synthetic evidence resolver; not legal advice or a real-law authority.
use crate::vbpl::{valid_date, valid_observed_at};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Action {
    Draft,
    ConfirmActive,
    Amend,
    Correct,
    Suspend,
    Restore,
    Repeal,
    Replace,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Draft,
    Upcoming,
    Active,
    Suspended,
    Expired,
    Partial,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub event_id: String,
    pub target_doc: String,
    pub target_scope: Option<String>,
    pub action: Action,
    pub start_on: Option<String>,
    pub end_exclusive: Option<String>,
    pub basis_doc: String,
    pub basis_scope: Option<String>,
    pub evidence_url: String,
    pub known_at: String,
    pub verified: bool,
    pub checked_through: Option<String>,
    pub version_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub status: Status,
    pub scope_id: Option<String>,
    pub on_date: String,
    pub known_at: String,
    pub version_id: Option<String>,
    pub evidence: Vec<String>,
    pub reason: String,
    pub checked_through: Option<String>,
    pub parts: Vec<Decision>,
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}
fn doc_id(s: &str) -> bool {
    s.strip_prefix("demo:").is_some_and(id)
}
fn evidence_url(s: &str) -> bool {
    s.len() <= 512
        && s.strip_prefix("https://example.invalid/")
            .is_some_and(|tail| {
                let (p, fragment) = tail
                    .split_once('#')
                    .map_or((tail, None), |(p, f)| (p, Some(f)));
                p.split('/').all(id) && fragment.is_none_or(id)
            })
}
fn decision(
    status: Status,
    scope: Option<&str>,
    date: &str,
    cutoff: &str,
    reason: &str,
) -> Decision {
    Decision {
        status,
        scope_id: scope.map(str::to_owned),
        on_date: date.into(),
        known_at: cutoff.into(),
        reason: reason.into(),
        version_id: None,
        evidence: vec![],
        checked_through: None,
        parts: vec![],
    }
}
fn valid_event(e: &Event) -> bool {
    id(&e.event_id)
        && doc_id(&e.target_doc)
        && doc_id(&e.basis_doc)
        && e.target_scope.as_deref().is_none_or(id)
        && e.basis_scope.as_deref().is_none_or(id)
        && e.version_id.as_deref().is_none_or(doc_id)
        && evidence_url(&e.evidence_url)
        && valid_observed_at(&e.known_at)
        && e.start_on
            .as_deref()
            .map_or(e.action == Action::Draft, valid_date)
        && e.end_exclusive.as_deref().is_none_or(valid_date)
        && e.checked_through.as_deref().is_none_or(valid_date)
        && match (&e.start_on, &e.end_exclusive) {
            (Some(a), Some(b)) => a < b,
            (None, Some(_)) => false,
            _ => true,
        }
        && (!matches!(e.action, Action::Amend | Action::Correct) || e.version_id.is_some())
}
fn event_status(e: &Event, date: &str) -> Option<Status> {
    if e.end_exclusive.as_deref().is_some_and(|end| date >= end) {
        return None;
    }
    let future = e.start_on.as_deref().is_some_and(|start| date < start);
    if future && e.action != Action::ConfirmActive {
        return None;
    }
    // An open interval needs affirmative coverage, never an assumption.
    let checked = e.checked_through.as_deref().is_some_and(|day| date <= day);
    if (e.end_exclusive.is_none()
        || matches!(
            e.action,
            Action::ConfirmActive | Action::Amend | Action::Correct | Action::Restore
        ))
        && !checked
    {
        return None;
    }
    if future {
        return Some(Status::Upcoming);
    }
    Some(match e.action {
        Action::Draft => Status::Draft,
        Action::ConfirmActive | Action::Amend | Action::Correct | Action::Restore => Status::Active,
        Action::Suspend => Status::Suspended,
        Action::Repeal | Action::Replace => Status::Expired,
    })
}
fn attach(d: &mut Decision, e: &Event) {
    if evidence_url(&e.evidence_url) && !d.evidence.contains(&e.evidence_url) {
        d.evidence.push(e.evidence_url.clone());
        d.evidence.sort();
    }
    // Earliest evidence coverage is the conservative aggregate bound.
    if let Some(day) = &e.checked_through
        && valid_date(day)
        && d.checked_through.as_ref().is_none_or(|old| day < old)
    {
        d.checked_through = Some(day.clone());
    }
}
fn one(scope: Option<&str>, events: &[&Event], date: &str, cutoff: &str) -> Decision {
    let mut d = decision(
        Status::Unknown,
        scope,
        date,
        cutoff,
        "no verified evidence covering query",
    );
    let mut statuses = Vec::new();
    let mut upcoming = Vec::new();
    let mut invalid = false;
    let mut stale_adverse = BTreeSet::new();
    for e in events
        .iter()
        .copied()
        .filter(|e| e.target_scope.as_deref() == scope)
    {
        if !valid_event(e) {
            attach(&mut d, e);
            invalid = true;
            continue;
        }
        // Amendment/correction metadata is overlaid only after confirmed status.
        if matches!(e.action, Action::Amend | Action::Correct) {
            continue;
        }
        match event_status(e, date) {
            Some(Status::Upcoming) => upcoming.push(e),
            Some(status) => statuses.push((status, e)),
            None => {
                // Stale affirmative evidence alone is not a conflict; a later, separate
                // in-scope confirmation can establish coverage. Adverse events must
                // never silently fall back to the previous active state.
                if matches!(e.action, Action::Suspend | Action::Repeal | Action::Replace)
                    && e.start_on.as_deref().is_some_and(|start| start <= date)
                    && e.end_exclusive.as_deref().is_none_or(|end| date < end)
                {
                    attach(&mut d, e);
                    stale_adverse.insert(if e.action == Action::Suspend {
                        "suspended"
                    } else {
                        "expired"
                    });
                }
            }
        }
    }
    if statuses.is_empty() && !upcoming.is_empty() {
        statuses = upcoming
            .into_iter()
            .map(|e| (Status::Upcoming, e))
            .collect();
    }
    let mut version: Option<String> = None;
    let mut selected = None;
    for (status, e) in statuses {
        attach(&mut d, e);
        if selected.is_some_and(|prev| prev != status) {
            invalid = true;
        }
        selected = Some(status);
        if (status == Status::Active || status == Status::Draft)
            && let Some(v) = &e.version_id
        {
            if version.as_ref().is_some_and(|old| old != v) {
                invalid = true;
            }
            version = Some(v.clone());
        }
    }
    if invalid {
        d.reason = "conflicting or invalid verified evidence".into();
    } else if !stale_adverse.is_empty() {
        d.reason = if selected.is_none()
            && stale_adverse.len() == 1
            && stale_adverse.contains("expired")
        {
            "stale expired scope"
        } else {
            "stale adverse evidence"
        }
        .into();
    } else if let Some(status) = selected {
        d.status = status;
        d.version_id = version;
        d.reason = "verified evidence covers query".into();
    }
    d
}

// A content change is not a status assertion. It can identify a new historical
// version only when an independent legal-status assertion covers the same day.
fn content_version(d: &mut Decision, events: &[&Event], scope: Option<&str>, date: &str) {
    let changes: Vec<_> = events
        .iter()
        .copied()
        .filter(|e| {
            e.target_scope.as_deref() == scope
                && matches!(e.action, Action::Amend | Action::Correct)
                && e.start_on.as_deref().is_none_or(|start| start <= date)
                && e.end_exclusive.as_deref().is_none_or(|end| date < end)
        })
        .collect();
    if changes.is_empty() {
        return;
    }
    let mut versions = BTreeSet::new();
    let mut uncertain = false;
    for e in changes {
        attach(d, e);
        if !valid_event(e) || e.checked_through.as_deref().is_none_or(|end| end < date) {
            uncertain = true;
            continue;
        }
        if let Some(version) = &e.version_id {
            versions.insert(version.clone());
        }
    }
    if uncertain || versions.len() != 1 || d.status != Status::Active {
        d.version_id = None;
        if d.status == Status::Active || d.status == Status::Unknown {
            d.status = Status::Unknown;
            d.reason =
                "content change without a uniquely confirmed applicable version/status".into();
        }
    } else {
        d.version_id = versions.into_iter().next();
    }
}
fn conflict(d: &Decision) -> bool {
    d.status == Status::Unknown && !d.evidence.is_empty()
}
fn inherit(part: &mut Decision, whole: &Decision) {
    for link in &whole.evidence {
        if !part.evidence.contains(link) {
            part.evidence.push(link.clone());
        }
    }
    part.evidence.sort();
    if let Some(day) = &whole.checked_through
        && part.checked_through.as_ref().is_none_or(|old| day < old)
    {
        part.checked_through = Some(day.clone());
    }
}
fn has_cycle(
    doc: &str,
    events: &[&Event],
    active: &mut BTreeSet<String>,
    done: &mut BTreeSet<String>,
    depth: usize,
) -> bool {
    if done.contains(doc) {
        return false;
    }
    if depth >= 128 || !active.insert(doc.to_owned()) {
        return true;
    }
    for e in events
        .iter()
        .filter(|e| e.target_doc == doc && e.basis_doc != doc)
    {
        if has_cycle(&e.basis_doc, events, active, done, depth + 1) {
            return true;
        }
    }
    active.remove(doc);
    done.insert(doc.to_owned());
    false
}

pub fn resolve(
    doc_key: &str,
    scopes: &[String],
    events: &[Event],
    on_date: &str,
    known_at: &str,
) -> Decision {
    let mut result = decision(
        Status::Unknown,
        None,
        on_date,
        known_at,
        "invalid synthetic query",
    );
    let mut ids = BTreeSet::new();
    if !doc_id(doc_key)
        || !valid_date(on_date)
        || !valid_observed_at(known_at)
        || scopes.len() > 1024
        || events.len() > 4096
        || scopes.iter().any(|s| !id(s) || !ids.insert(s))
    {
        return result;
    }
    // Do not inspect later observations to decide earlier known-at state.
    let visible: Vec<_> = events
        .iter()
        .filter(|e| {
            e.verified && (!valid_observed_at(&e.known_at) || e.known_at.as_str() <= known_at)
        })
        .collect();
    let relevant: Vec<_> = visible
        .iter()
        .copied()
        .filter(|e| e.target_doc == doc_key)
        .collect();
    let mut seen = BTreeSet::new();
    if relevant.iter().any(|e| !seen.insert(&e.event_id))
        || relevant
            .iter()
            .any(|e| e.target_scope.as_ref().is_some_and(|s| !ids.contains(s)))
    {
        result.reason = "duplicate event ID or unknown scope".into();
        for e in relevant {
            attach(&mut result, e);
        }
        return result;
    }
    if has_cycle(
        doc_key,
        &visible,
        &mut BTreeSet::new(),
        &mut BTreeSet::new(),
        0,
    ) {
        result.reason = "cyclic or excessively deep evidence relationship".into();
        for e in visible {
            attach(&mut result, e);
        }
        return result;
    }
    let mut whole = one(None, &relevant, on_date, known_at);
    content_version(&mut whole, &relevant, None, on_date);
    if scopes.is_empty() {
        return whole;
    }
    result = whole.clone();
    for scope in scopes {
        let mut part = one(Some(scope), &relevant, on_date, known_at);
        if conflict(&whole) {
            part.status = Status::Unknown;
            part.version_id = None;
            part.reason = "unresolved whole-document evidence".into();
        } else if !conflict(&part)
            || (whole.status == Status::Expired && part.reason == "stale expired scope")
        {
            match (whole.status, part.status) {
                (Status::Expired, Status::Unknown | Status::Expired) => {
                    part.status = Status::Expired;
                    part.version_id = None;
                    part.checked_through = whole.checked_through.clone();
                    part.reason = "whole document expired".into();
                }
                (Status::Suspended, Status::Unknown | Status::Suspended) => {
                    part.status = Status::Suspended;
                    part.version_id = None;
                    part.reason = "whole document suspended".into();
                }
                (Status::Active, Status::Expired | Status::Suspended | Status::Active) => {}
                (Status::Active, Status::Upcoming)
                | (Status::Active | Status::Draft | Status::Upcoming, Status::Unknown) => {
                    let inherited_scope = part.scope_id.clone();
                    part = whole.clone();
                    part.scope_id = inherited_scope;
                    part.reason = "verified whole-document evidence".into();
                }
                (Status::Unknown, _) => {}
                (a, b) if a == b => {}
                (_, _) => {
                    part.status = Status::Unknown;
                    part.version_id = None;
                    part.reason = "incompatible whole-document and scope evidence".into();
                }
            }
        }
        inherit(&mut part, &whole);
        content_version(&mut part, &relevant, Some(scope), on_date);
        result.parts.push(part);
    }
    let first = result
        .parts
        .first()
        .map(|p| p.status)
        .unwrap_or(Status::Unknown);
    let all_equal = result.parts.iter().all(|p| p.status == first);
    let unresolved = result.parts.iter().any(|p| p.status == Status::Unknown);
    result.status = if unresolved {
        Status::Unknown
    } else if all_equal {
        first
    } else if result
        .parts
        .iter()
        .all(|p| matches!(p.status, Status::Active | Status::Expired))
    {
        Status::Partial
    } else {
        Status::Unknown
    };
    result.reason = match result.status {
        Status::Unknown => "unresolved or incompatible scope evidence",
        Status::Partial => "verified active and expired scopes",
        _ => "verified status across all requested scopes",
    }
    .into();
    result.version_id = if matches!(result.status, Status::Active | Status::Draft) {
        let first = result.parts[0].version_id.clone();
        if result.parts.iter().all(|p| p.version_id == first) {
            first
        } else {
            None
        }
    } else {
        None
    };
    for p in result.parts.clone() {
        inherit(&mut result, &p);
    }
    result
}

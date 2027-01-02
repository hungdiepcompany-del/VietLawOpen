//! Offline, bounded P3 planner. No collector, scheduler, HTTP, credential,
//! admission or legal-status logic. A plan is NOT permission to dispatch.
//! Trust is a control-plane obligation: caller bytes cannot supply trust pins.
use crate::corpus::hex_hash;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const DAY: u64 = 86_400;
const JOURNAL_FRESH: u64 = 300;
const APPROVAL_MAX_AGE: u64 = 30 * DAY;
const MAX_ENTRIES: usize = 1024;
const MAX_APPROVALS: usize = 16;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Source {
    Government,
    KhanhHoa,
    Hue,
    GazetteRss,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    ExactMetadataGet,
    RssMetadataGet,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    schema: u32,
    source: Source,
    mode: Mode,
    exact_url: String,
    rights_review_sha256: String,
    attribution_terms_sha256: String,
    eligibility_evidence_sha256: String,
    attribution: String,
    retain_seconds: u64,
    interval_seconds: u64,
    daily_cap: u32,
    max_response_bytes: u32,
    max_items: u32,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    schema: u32,
    policy_sha256: String,
    approval_revision: String,
    approved_at_utc: u64,
    expires_at_utc: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Reserved,
    Success,
    Auth,
    Rate,
    Uncertain,
    Stop,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Attempt {
    source: Source,
    approval_sha256: String,
    request_id: String,
    reserved_at_utc: u64,
    outcome: Outcome,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    schema: u32,
    revision: u64,
    complete_through_utc: u64,
    attempts: Vec<Attempt>,
}
/// Separate controller pins, never deserialized from candidate or receipt input.
struct Pin<'a> {
    policy_sha256: &'a str,
    approval_sha256: &'a str,
}
struct Authority<'a> {
    entries: &'a [Pin<'a>],
    journal_sha256: &'a str,
}
// No source permission or authoritative journal adapter has been admitted.
// A future reviewed controller must bind its own immutable approval pins and
// independently authenticated journal revision here; never use request input.
const ENABLED: &[Pin<'static>] = &[];

pub struct CandidateInput<'a> {
    pub policy_bytes: &'a [u8],
    pub approval_bytes: &'a [u8],
}
#[derive(Debug, Eq, PartialEq)]
pub enum HoldReason {
    NoEnabledSources,
    InvalidAuthority,
    MissingOrInvalidJournal,
    InvalidCandidate,
    StaleApproval,
    Stopped,
    InFlight,
    ReplayOrBudget,
    NoCandidate,
}
#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct CandidatePlan {
    schema: u32,
    source: Source,
    policy_sha256: String,
    planned_at_utc: u64,
    valid_before_utc: u64,
    interval_seconds: u64,
    daily_cap: u32,
    exact_url: String,
    method: &'static str,
    mode: &'static str,
    attribution: String,
    retain_seconds: u64,
    max_response_bytes: u32,
    max_items: u32,
    approval_sha256: String,
    expected_journal_sha256: String,
    expected_journal_revision: u64,
    request_id: String,
}
#[derive(Debug, Eq, PartialEq)]
pub enum Plan {
    Hold(HoldReason),
    CandidateOnly(Box<CandidatePlan>),
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn valid_exact_url(url: &str, host: &str) -> bool {
    url.len() <= 2048
        && url
            .strip_prefix(&format!("https://{host}/"))
            .is_some_and(|path| {
                !path.is_empty()
                    && !path.contains("..")
                    && !path.contains('#')
                    && !path.contains('%')
                    && path.bytes().all(|b| {
                        b.is_ascii_graphic() && !matches!(b, b'\\' | b'<' | b'>' | b'"' | b'\'')
                    })
            })
}
fn valid_policy(p: &Policy) -> bool {
    let (host, min_interval, max_daily, max_items) = match p.source {
        Source::Government => ("vanban.chinhphu.vn", 600, 6, 1),
        Source::KhanhHoa => ("congbao.khanhhoa.gov.vn", 600, 6, 1),
        Source::Hue => ("hue.gov.vn", 600, 6, 1),
        Source::GazetteRss => ("congbao.chinhphu.vn", 3600, 24, 50),
    };
    let mode_ok = if p.source == Source::GazetteRss {
        p.mode == Mode::RssMetadataGet
            && p.exact_url == "https://congbao.chinhphu.vn/cac-van-ban-moi-ban-hanh.rss"
    } else {
        p.mode == Mode::ExactMetadataGet && !p.exact_url.to_ascii_lowercase().contains(".pdf")
    };
    p.schema == 1
        && mode_ok
        && valid_exact_url(&p.exact_url, host)
        && [
            &p.rights_review_sha256,
            &p.attribution_terms_sha256,
            &p.eligibility_evidence_sha256,
        ]
        .iter()
        .all(|s| hex_hash(s))
        && !p.attribution.trim().is_empty()
        && p.attribution.len() <= 512
        && !p.attribution.chars().any(char::is_control)
        && (1..=DAY).contains(&p.retain_seconds)
        && p.interval_seconds >= min_interval
        && p.interval_seconds <= DAY
        && (1..=max_daily).contains(&p.daily_cap)
        && (1..=1_048_576).contains(&p.max_response_bytes)
        && (1..=max_items).contains(&p.max_items)
}
/// Source-ready *draft* reviewed for one supervised internal RSS observation.
/// Returns no dispatch permission. The controller must still supply an independent
/// approval pin and authoritative journal; production ENABLED remains empty.
pub fn reviewed_gazette_rss_draft_policy() -> Option<&'static [u8]> {
    const POLICY: &[u8] =
        include_bytes!("../docs/source-rights/gazette-rss/policy-draft-20270102.json");
    const RIGHTS: &[u8] = include_bytes!("../docs/source-rights/gazette-rss/rights-20270102.json");
    const ATTRIBUTION: &[u8] =
        include_bytes!("../docs/source-rights/gazette-rss/attrib-20270102.json");
    const ELIGIBILITY: &[u8] =
        include_bytes!("../docs/source-rights/gazette-rss/eligibility-20270102.json");
    let p: Policy = serde_json::from_slice(POLICY).ok()?;
    if !valid_policy(&p)
        || p.source != Source::GazetteRss
        || p.mode != Mode::RssMetadataGet
        || p.exact_url != crate::gazette_rss_discovery::EXACT_URL
        || p.rights_review_sha256 != sha(RIGHTS)
        || p.attribution_terms_sha256 != sha(ATTRIBUTION)
        || p.eligibility_evidence_sha256 != sha(ELIGIBILITY)
        || p.interval_seconds != 3600
        || p.daily_cap != 1
        || p.retain_seconds != 3600
        || p.max_response_bytes != crate::gazette_rss_discovery::MAX_BODY as u32
        || p.max_items != 50
    {
        return None;
    }
    Some(POLICY)
}

/// Pure planning entry point, currently always NoEnabledSources. All request
/// bodies are untrusted. There is deliberately no production pin argument.
pub fn plan_discovery(now_utc: u64, inputs: &[CandidateInput<'_>], journal: &[u8]) -> Plan {
    plan_from_authority(
        now_utc,
        inputs,
        journal,
        Authority {
            entries: ENABLED,
            journal_sha256: "",
        },
    )
}
fn plan_from_authority(
    now: u64,
    inputs: &[CandidateInput<'_>],
    journal_bytes: &[u8],
    a: Authority<'_>,
) -> Plan {
    use HoldReason::*;
    if a.entries.is_empty() {
        return Plan::Hold(NoEnabledSources);
    }
    if now > 253_402_300_799 {
        return Plan::Hold(InvalidAuthority);
    }
    let mut policy_pins = BTreeSet::new();
    let mut approval_pins = BTreeSet::new();
    if a.entries.len() > MAX_APPROVALS
        || a.entries.iter().any(|p| {
            !hex_hash(p.policy_sha256)
                || !hex_hash(p.approval_sha256)
                || !policy_pins.insert(p.policy_sha256)
                || !approval_pins.insert(p.approval_sha256)
        })
    {
        return Plan::Hold(InvalidAuthority);
    }
    if !hex_hash(a.journal_sha256)
        || journal_bytes.len() > 512 * 1024
        || sha(journal_bytes) != a.journal_sha256
    {
        return Plan::Hold(MissingOrInvalidJournal);
    }
    let Ok(j) = serde_json::from_slice::<Journal>(journal_bytes) else {
        return Plan::Hold(MissingOrInvalidJournal);
    };
    let mut ids = BTreeSet::new();
    if j.schema != 1
        || j.revision == 0
        || j.revision >= 9_007_199_254_740_991
        || j.complete_through_utc > now
        || now - j.complete_through_utc > JOURNAL_FRESH
        || j.complete_through_utc / DAY != now / DAY
        || j.attempts.len() > MAX_ENTRIES
        || j.attempts.iter().any(|r| {
            !hex_hash(&r.approval_sha256)
                || !hex_hash(&r.request_id)
                || !ids.insert(&r.request_id)
                || r.reserved_at_utc > j.complete_through_utc
        })
        || j.attempts
            .windows(2)
            .any(|w| w[0].reserved_at_utc > w[1].reserved_at_utc)
    {
        return Plan::Hold(MissingOrInvalidJournal);
    }
    if j.attempts.iter().any(|r| {
        matches!(
            r.outcome,
            Outcome::Auth | Outcome::Rate | Outcome::Uncertain | Outcome::Stop
        )
    }) {
        return Plan::Hold(Stopped);
    }
    if j.attempts.iter().any(|r| r.outcome == Outcome::Reserved) {
        return Plan::Hold(InFlight);
    }
    if inputs.len() > MAX_APPROVALS {
        return Plan::Hold(InvalidCandidate);
    }
    let mut seen = BTreeSet::new();
    let mut plans = Vec::new();
    let mut budget_hold = false;
    for input in inputs {
        if input.policy_bytes.len() > 8192 || input.approval_bytes.len() > 4096 {
            return Plan::Hold(InvalidCandidate);
        }
        let ph = sha(input.policy_bytes);
        let ah = sha(input.approval_bytes);
        if !a
            .entries
            .iter()
            .any(|p| p.policy_sha256 == ph && p.approval_sha256 == ah)
            || !seen.insert(ah.clone())
        {
            return Plan::Hold(InvalidCandidate);
        }
        let (Ok(p), Ok(r)) = (
            serde_json::from_slice::<Policy>(input.policy_bytes),
            serde_json::from_slice::<Approval>(input.approval_bytes),
        ) else {
            return Plan::Hold(InvalidCandidate);
        };
        if !valid_policy(&p)
            || r.schema != 1
            || r.policy_sha256 != ph
            || !hex_hash(&r.approval_revision)
        {
            return Plan::Hold(InvalidCandidate);
        }
        if r.approved_at_utc > now
            || r.expires_at_utc <= now
            || r.expires_at_utc <= r.approved_at_utc
            || r.expires_at_utc - r.approved_at_utc > APPROVAL_MAX_AGE
        {
            return Plan::Hold(StaleApproval);
        }
        // Stable scope approval can cover later valid cycles. Every attempt counts.
        let count = j
            .attempts
            .iter()
            .filter(|x| x.source == p.source && x.reserved_at_utc / DAY == now / DAY)
            .count();
        if count >= p.daily_cap as usize
            || j.attempts
                .iter()
                .any(|x| x.source == p.source && now - x.reserved_at_utc < p.interval_seconds)
        {
            budget_hold = true;
            continue;
        }
        let request_id =
            sha(format!("discovery-v1|{}|{}|{}", ph, ah, now / p.interval_seconds).as_bytes());
        if ids.contains(&request_id) {
            budget_hold = true;
            continue;
        }
        plans.push((
            p.source,
            ph.clone(),
            CandidatePlan {
                schema: 1,
                source: p.source,
                policy_sha256: ph,
                planned_at_utc: now,
                valid_before_utc: r
                    .expires_at_utc
                    .min(j.complete_through_utc + JOURNAL_FRESH + 1)
                    .min((now / DAY + 1) * DAY)
                    .min((now / p.interval_seconds + 1).saturating_mul(p.interval_seconds)),
                interval_seconds: p.interval_seconds,
                daily_cap: p.daily_cap,
                exact_url: p.exact_url,
                method: "GET",
                mode: if p.mode == Mode::RssMetadataGet {
                    "rss_metadata"
                } else {
                    "exact_metadata"
                },
                attribution: p.attribution,
                retain_seconds: p.retain_seconds,
                max_response_bytes: p.max_response_bytes,
                max_items: p.max_items,
                approval_sha256: ah,
                expected_journal_sha256: a.journal_sha256.to_owned(),
                expected_journal_revision: j.revision,
                request_id,
            },
        ));
    }
    // Deterministic order regardless of delivery order. Future dispatcher must
    // atomically reserve against expected journal revision+hash before any GET.
    plans.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    match plans.into_iter().next() {
        Some((_, _, p)) => Plan::CandidateOnly(Box::new(p)),
        None => Plan::Hold(if budget_hold {
            ReplayOrBudget
        } else {
            NoCandidate
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reviewed_gazette_draft_does_not_enable_dispatch() {
        let policy = reviewed_gazette_rss_draft_policy().expect("pinned draft");
        let p: Policy = serde_json::from_slice(policy).unwrap();
        assert!(p.attribution.contains("congbao.chinhphu.vn"));
        let input = [CandidateInput {
            policy_bytes: policy,
            approval_bytes: b"{}",
        }];
        assert_eq!(
            plan_discovery(1_798_891_200, &input, b"{}"),
            Plan::Hold(HoldReason::NoEnabledSources)
        );
    }

    #[test]
    fn pinned_discovery_gate_fixture() {
        // Test-only trust authority, not production approval or transport.
        let now = DAY * 20_000 + 7_200;
        let mut policy = Policy {
            schema: 1,
            source: Source::GazetteRss,
            mode: Mode::RssMetadataGet,
            exact_url: "https://congbao.chinhphu.vn/cac-van-ban-moi-ban-hanh.rss".into(),
            rights_review_sha256: "a".repeat(64),
            attribution_terms_sha256: "b".repeat(64),
            eligibility_evidence_sha256: "c".repeat(64),
            attribution: "Synthetic fixture only".into(),
            retain_seconds: 3600,
            interval_seconds: 3600,
            daily_cap: 2,
            max_response_bytes: 1024,
            max_items: 10,
        };
        let pb = serde_json::to_vec(&policy).unwrap();
        let ph = sha(&pb);
        let mut approval = Approval {
            schema: 1,
            policy_sha256: ph.clone(),
            approval_revision: "d".repeat(64),
            approved_at_utc: now - 60,
            expires_at_utc: now + 60,
        };
        let ab = serde_json::to_vec(&approval).unwrap();
        let ah = sha(&ab);
        let pins = [Pin {
            policy_sha256: &ph,
            approval_sha256: &ah,
        }];
        let mut j = Journal {
            schema: 1,
            revision: 1,
            complete_through_utc: now,
            attempts: vec![],
        };
        let inputs = [CandidateInput {
            policy_bytes: &pb,
            approval_bytes: &ab,
        }];
        let run = |j: &Journal| {
            let bytes = serde_json::to_vec(j).unwrap();
            plan_from_authority(
                now,
                &inputs,
                &bytes,
                Authority {
                    entries: &pins,
                    journal_sha256: &sha(&bytes),
                },
            )
        };
        assert_eq!(
            plan_discovery(now, &inputs, b"{}"),
            Plan::Hold(HoldReason::NoEnabledSources)
        );
        let Plan::CandidateOnly(p) = run(&j) else {
            panic!("fixture blocked")
        };
        assert_eq!(p.expected_journal_revision, 1);
        assert_eq!(p.method, "GET");
        assert_eq!(
            p,
            match run(&j) {
                Plan::CandidateOnly(v) => v,
                _ => panic!(),
            }
        );
        assert_eq!(
            plan_from_authority(
                now,
                &inputs,
                b"{}",
                Authority {
                    entries: &pins,
                    journal_sha256: &"0".repeat(64)
                }
            ),
            Plan::Hold(HoldReason::MissingOrInvalidJournal)
        );
        let record = |stamp, outcome, hash: String, id: String| Attempt {
            source: Source::GazetteRss,
            approval_sha256: hash,
            request_id: id,
            reserved_at_utc: stamp,
            outcome,
        };
        j.attempts.push(record(
            now - 1,
            Outcome::Reserved,
            ah.clone(),
            p.request_id.clone(),
        ));
        assert_eq!(run(&j), Plan::Hold(HoldReason::InFlight));
        j.attempts[0].outcome = Outcome::Uncertain;
        assert_eq!(run(&j), Plan::Hold(HoldReason::Stopped));
        j.attempts[0].outcome = Outcome::Auth;
        assert_eq!(run(&j), Plan::Hold(HoldReason::Stopped));
        j.attempts[0].outcome = Outcome::Rate;
        assert_eq!(run(&j), Plan::Hold(HoldReason::Stopped));
        j.attempts[0].outcome = Outcome::Success;
        assert_eq!(run(&j), Plan::Hold(HoldReason::ReplayOrBudget));
        j.attempts[0] = record(now - 100, Outcome::Success, "e".repeat(64), "f".repeat(64));
        assert_eq!(run(&j), Plan::Hold(HoldReason::ReplayOrBudget));
        j.attempts[0].reserved_at_utc = now - 7200;
        j.attempts[0].approval_sha256 = ah.clone();
        assert!(matches!(run(&j), Plan::CandidateOnly(_)));
        j.attempts.push(record(
            now - 3600,
            Outcome::Success,
            "1".repeat(64),
            "2".repeat(64),
        ));
        assert_eq!(run(&j), Plan::Hold(HoldReason::ReplayOrBudget));
        j.attempts[1].request_id = j.attempts[0].request_id.clone();
        assert_eq!(run(&j), Plan::Hold(HoldReason::MissingOrInvalidJournal));
        j.attempts.clear();
        j.complete_through_utc = now - 301;
        assert_eq!(run(&j), Plan::Hold(HoldReason::MissingOrInvalidJournal));
        j.complete_through_utc = now;
        approval.expires_at_utc = now;
        let stale = serde_json::to_vec(&approval).unwrap();
        let stale_hash = sha(&stale);
        let jb = serde_json::to_vec(&j).unwrap();
        assert_eq!(
            plan_from_authority(
                now,
                &[CandidateInput {
                    policy_bytes: &pb,
                    approval_bytes: &stale
                }],
                &jb,
                Authority {
                    entries: &[Pin {
                        policy_sha256: &ph,
                        approval_sha256: &stale_hash
                    }],
                    journal_sha256: &sha(&jb)
                }
            ),
            Plan::Hold(HoldReason::StaleApproval)
        );
        policy.daily_cap = 25;
        assert!(!valid_policy(&policy));
        policy.daily_cap = 2;
        policy.exact_url = "https://example.invalid/".into();
        assert!(!valid_policy(&policy));
    }
}

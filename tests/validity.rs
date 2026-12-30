use vietlawopen::validity::{Action, Decision, Event, Status, resolve};

const DOC: &str = "demo:001";
const KNOWN: &str = "2026-07-01T00:00:00Z";

fn scopes() -> Vec<String> {
    vec!["d1".into(), "d2".into()]
}

fn event(
    id: &str,
    scope: Option<&str>,
    action: Action,
    start: Option<&str>,
    known: &str,
    checked: Option<&str>,
) -> Event {
    Event {
        event_id: id.into(),
        target_doc: DOC.into(),
        target_scope: scope.map(str::to_owned),
        action,
        start_on: start.map(str::to_owned),
        end_exclusive: None,
        basis_doc: format!("demo:basis-{id}"),
        basis_scope: None,
        evidence_url: format!("https://example.invalid/{id}"),
        known_at: known.into(),
        verified: true,
        checked_through: checked.map(str::to_owned),
        version_id: Some("demo:version-1".into()),
    }
}

fn timeline() -> Vec<Event> {
    vec![
        event(
            "initial",
            None,
            Action::ConfirmActive,
            Some("2026-02-01"),
            "2026-01-05T00:00:00Z",
            Some("2026-03-31"),
        ),
        event(
            "d1-repeal",
            Some("d1"),
            Action::Repeal,
            Some("2026-04-01"),
            "2026-04-03T00:00:00Z",
            Some("2026-05-31"),
        ),
        event(
            "d2-confirm",
            Some("d2"),
            Action::ConfirmActive,
            Some("2026-04-01"),
            "2026-04-03T00:00:00Z",
            Some("2026-05-31"),
        ),
        event(
            "final-repeal",
            None,
            Action::Repeal,
            Some("2026-06-01"),
            "2026-05-15T00:00:00Z",
            Some("2026-06-30"),
        ),
    ]
}

fn part<'a>(decision: &'a Decision, scope: &str) -> &'a Decision {
    decision
        .parts
        .iter()
        .find(|part| part.scope_id.as_deref() == Some(scope))
        .expect("missing scope decision")
}

fn shows(decision: &Decision, id: &str) -> bool {
    decision
        .evidence
        .iter()
        .any(|url| url == &format!("https://example.invalid/{id}"))
}

#[test]
fn documented_timeline_and_knowledge_cutoff() {
    let events = timeline();
    for (date, expected) in [
        ("2026-01-31", Status::Upcoming),
        ("2026-02-01", Status::Active),
        ("2026-03-31", Status::Active),
        ("2026-04-01", Status::Partial),
        ("2026-05-31", Status::Partial),
        ("2026-06-01", Status::Expired),
    ] {
        let decision = resolve(DOC, &scopes(), &events, date, KNOWN);
        assert_eq!(decision.status, expected, "wrong status at {date}");
        assert_eq!(decision.scope_id, None);
        assert_eq!(decision.on_date, date);
        assert_eq!(decision.known_at, KNOWN);
        assert!(!decision.reason.is_empty());
        if expected == Status::Partial {
            assert_eq!(part(&decision, "d1").status, Status::Expired);
            assert_eq!(part(&decision, "d2").status, Status::Active);
            assert!(shows(part(&decision, "d1"), "d1-repeal"));
            assert!(shows(part(&decision, "d2"), "d2-confirm"));
        }
    }
    let before_known = resolve(
        DOC,
        &scopes(),
        &events,
        "2026-04-02",
        "2026-04-02T23:59:59Z",
    );
    assert_eq!(before_known.status, Status::Unknown);
    assert!(!shows(&before_known, "d1-repeal"));
    assert!(!shows(part(&before_known, "d1"), "d1-repeal"));
}

#[test]
fn conflicting_sources_are_not_selected_by_fetch_order() {
    let mut events = vec![
        event(
            "confirm",
            Some("d1"),
            Action::ConfirmActive,
            Some("2026-04-01"),
            "2026-04-04T00:00:00Z",
            Some("2026-06-30"),
        ),
        event(
            "repeal",
            Some("d1"),
            Action::Repeal,
            Some("2026-04-01"),
            "2026-04-05T00:00:00Z",
            Some("2026-06-30"),
        ),
        event(
            "other",
            Some("d2"),
            Action::ConfirmActive,
            Some("2026-04-01"),
            "2026-04-06T00:00:00Z",
            Some("2026-06-30"),
        ),
    ];
    for _ in 0..2 {
        let decision = resolve(DOC, &scopes(), &events, "2026-04-30", KNOWN);
        assert_eq!(decision.status, Status::Unknown);
        let unresolved = part(&decision, "d1");
        assert_eq!(unresolved.status, Status::Unknown);
        assert!(shows(unresolved, "confirm"));
        assert!(shows(unresolved, "repeal"));
        assert_eq!(part(&decision, "d2").status, Status::Active);
        events.reverse();
    }
}

#[test]
fn missing_dates_and_unverified_records_are_not_active() {
    let missing = event(
        "missing-date",
        None,
        Action::ConfirmActive,
        None,
        "2026-03-01T00:00:00Z",
        Some("2026-06-30"),
    );
    assert_eq!(
        resolve(DOC, &scopes(), &[missing], "2026-04-01", KNOWN).status,
        Status::Unknown
    );
    let mut unverified = timeline()[0].clone();
    unverified.verified = false;
    assert_eq!(
        resolve(DOC, &scopes(), &[unverified], "2026-03-01", KNOWN).status,
        Status::Unknown
    );
    assert_eq!(
        resolve(DOC, &scopes(), &timeline(), "2026-02-30", KNOWN).status,
        Status::Unknown
    );
    let wrong_scope = event(
        "wrong-scope",
        Some("missing"),
        Action::Repeal,
        Some("2026-03-01"),
        "2026-03-01T00:00:00Z",
        Some("2026-06-30"),
    );
    let mut events = vec![timeline()[0].clone(), wrong_scope];
    assert_eq!(
        resolve(DOC, &scopes(), &events, "2026-03-01", KNOWN).status,
        Status::Unknown
    );
    events.clear();
    assert_eq!(
        resolve(DOC, &scopes(), &events, "2026-03-01", KNOWN).status,
        Status::Unknown
    );
}

#[test]
fn draft_and_unrestored_suspension_remain_distinct() {
    let draft = event(
        "draft",
        None,
        Action::Draft,
        None,
        "2026-01-01T00:00:00Z",
        Some("2026-06-30"),
    );
    assert_eq!(
        resolve(DOC, &scopes(), &[draft], "2026-02-01", KNOWN).status,
        Status::Draft
    );

    let mut suspension = event(
        "suspension",
        None,
        Action::Suspend,
        Some("2026-03-01"),
        "2026-03-01T00:00:00Z",
        Some("2026-04-30"),
    );
    let mut prior = timeline()[0].clone();
    prior.end_exclusive = Some("2026-03-01".into());
    let events = vec![prior.clone(), suspension.clone()];
    assert_eq!(
        resolve(DOC, &scopes(), &events, "2026-03-31", KNOWN).status,
        Status::Suspended
    );
    assert_eq!(
        resolve(DOC, &scopes(), &events, "2026-05-01", KNOWN).status,
        Status::Unknown
    );
    suspension.end_exclusive = Some("2026-04-01".into());
    let events = vec![prior, suspension];
    assert_eq!(
        resolve(DOC, &scopes(), &events, "2026-04-01", KNOWN).status,
        Status::Unknown
    );
}

#[test]
fn amendments_and_corrections_change_version_not_status() {
    for action in [Action::Amend, Action::Correct] {
        let mut change = event(
            "change",
            Some("d1"),
            action,
            Some("2026-03-01"),
            "2026-03-01T00:00:00Z",
            Some("2026-03-31"),
        );
        change.version_id = Some("demo:version-2".into());
        let events = vec![timeline()[0].clone(), change];
        let answer = resolve(DOC, &scopes(), &events, "2026-03-15", KNOWN);
        assert_eq!(answer.status, Status::Active);
        assert_eq!(part(&answer, "d1").status, Status::Active);
        assert_eq!(
            part(&answer, "d1").version_id.as_deref(),
            Some("demo:version-2")
        );
    }
}

#[test]
fn whole_replacement_and_relation_cycle() {
    let mut replacement = event(
        "replacement",
        None,
        Action::Replace,
        Some("2026-03-01"),
        "2026-03-01T00:00:00Z",
        Some("2026-06-30"),
    );
    replacement.basis_doc = "demo:002".into();
    let mut prior = timeline()[0].clone();
    prior.end_exclusive = Some("2026-03-01".into());
    let events = vec![prior.clone(), replacement.clone()];
    assert_eq!(
        resolve(DOC, &scopes(), &events, "2026-03-01", KNOWN).status,
        Status::Expired
    );

    let mut back = event(
        "cycle",
        None,
        Action::Replace,
        Some("2026-03-01"),
        "2026-03-01T00:00:00Z",
        Some("2026-06-30"),
    );
    back.target_doc = "demo:002".into();
    back.basis_doc = DOC.into();
    let events = vec![prior, replacement, back];
    assert_eq!(
        resolve(DOC, &scopes(), &events, "2026-03-01", KNOWN).status,
        Status::Unknown
    );
}

#[test]
fn stale_adverse_and_overlapping_whole_expiry_fail_closed() {
    let mut initial = timeline()[0].clone();
    initial.checked_through = Some("2026-06-30".into());
    let mut adverse = event(
        "old-suspend",
        Some("d1"),
        Action::Suspend,
        Some("2026-03-01"),
        "2026-03-01T00:00:00Z",
        Some("2026-03-31"),
    );
    let decision = resolve(
        DOC,
        &scopes(),
        &[initial.clone(), adverse.clone()],
        "2026-04-10",
        KNOWN,
    );
    assert_eq!(decision.status, Status::Unknown);
    assert_eq!(part(&decision, "d1").status, Status::Unknown);
    assert!(shows(part(&decision, "d1"), "old-suspend"));
    // An explicit scoped confirmation contradicts an overlapping whole repeal.
    adverse.action = Action::ConfirmActive;
    adverse.checked_through = Some("2026-06-30".into());
    let mut expiry = timeline()[3].clone();
    expiry.start_on = Some("2026-04-01".into());
    let decision = resolve(DOC, &scopes(), &[adverse, expiry], "2026-04-10", KNOWN);
    assert_eq!(decision.status, Status::Unknown);
    assert_eq!(part(&decision, "d1").status, Status::Unknown);
    assert!(shows(part(&decision, "d1"), "final-repeal"));
}

#[test]
fn content_changes_and_elapsed_suspension_are_not_proof_of_active_status() {
    let change = event(
        "change-only",
        Some("d1"),
        Action::Correct,
        Some("2026-02-01"),
        "2026-02-01T00:00:00Z",
        Some("2026-06-30"),
    );
    assert_eq!(
        resolve(DOC, &scopes(), &[change], "2026-03-01", KNOWN).status,
        Status::Unknown
    );
    let mut suspend = event(
        "suspend",
        None,
        Action::Suspend,
        Some("2026-03-01"),
        "2026-03-01T00:00:00Z",
        Some("2026-03-31"),
    );
    suspend.end_exclusive = Some("2026-04-01".into());
    let restore = event(
        "restore",
        None,
        Action::Restore,
        Some("2026-04-01"),
        "2026-04-01T00:00:00Z",
        Some("2026-04-30"),
    );
    assert_eq!(
        resolve(DOC, &scopes(), &[suspend.clone()], "2026-04-01", KNOWN).status,
        Status::Unknown
    );
    assert_eq!(
        resolve(DOC, &scopes(), &[suspend, restore], "2026-04-01", KNOWN).status,
        Status::Active
    );
}

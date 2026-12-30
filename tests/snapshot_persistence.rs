use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use vietlawopen::{
    history::Effect,
    persistence::{load, save},
    snapshot::Snapshot,
    snapshot_model::{BatchRecord, Bundle},
    validity::{Action, Event, Status},
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);
const DOC: &str = "demo:001";
const V1: &str = "demo:001-v000001";
const V2: &str = "demo:001-v000002";
const V3: &str = "demo:001-v000003";
const FINAL_KNOWN: &str = "2026-07-01T00:00:00Z";

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let parent = std::env::temp_dir().canonicalize().unwrap();
        loop {
            let path = parent.join(format!(
                "vietlaw-synthetic-test-{}-{}",
                std::process::id(),
                NEXT_DIR.fetch_add(1, Ordering::Relaxed)
            ));
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("scratch directory: {error}"),
            }
        }
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn bundle() -> Bundle {
    Bundle {
        schema_version: 1,
        batches: vec![BatchRecord {
            batch_id: "batch-1".into(),
            rows: include_str!("fixtures/vbpl/history-v1.jsonl")
                .lines()
                .take(7)
                .map(str::to_owned)
                .collect(),
        }],
        events: vec![],
    }
}

fn event(id: &str, version: &str, start: &str, end: Option<&str>, known: &str) -> Event {
    Event {
        event_id: id.into(),
        target_doc: DOC.into(),
        target_scope: Some("d1".into()),
        action: Action::ConfirmActive,
        start_on: Some(start.into()),
        end_exclusive: end.map(str::to_owned),
        basis_doc: DOC.into(),
        basis_scope: Some("d1".into()),
        evidence_url: format!("https://example.invalid/{id}"),
        known_at: known.into(),
        verified: true,
        checked_through: Some("2026-06-30".into()),
        version_id: Some(version.into()),
    }
}

fn dated_bundle() -> Bundle {
    let mut input = bundle();
    input.events = vec![
        event(
            "first",
            V1,
            "2026-02-01",
            Some("2026-04-01"),
            "2026-01-03T00:30:00Z",
        ),
        event(
            "second",
            V2,
            "2026-04-01",
            Some("2026-06-01"),
            "2026-01-03T02:30:00Z",
        ),
        event("third", V3, "2026-06-01", None, "2026-01-03T03:30:00Z"),
    ];
    input
}

#[test]
fn deterministic_replay_and_immutable_snapshot_file() {
    let scratch = Scratch::new();
    let mut input = dated_bundle();
    input.batches.push(input.batches[0].clone());
    let first = save(&scratch.0, "first", &input).unwrap();
    let second = save(&scratch.0, "second", &input).unwrap();
    let exact = fs::read(&first).unwrap();
    assert_eq!(exact, fs::read(&second).unwrap());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&first).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    assert_eq!(load(&scratch.0, "first").unwrap(), input);

    let snapshot = Snapshot::build(&load(&scratch.0, "second").unwrap()).unwrap();
    assert_eq!(snapshot.versions().count(), 4);
    assert_eq!(snapshot.quarantined(), 1);
    assert_eq!(
        snapshot.effects("batch-1").unwrap(),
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
    assert!(save(&scratch.0, "first", &input).is_err());
    let mut changed = input.clone();
    changed.batches[1].rows.reverse();
    assert!(Snapshot::build(&changed).is_err());
    assert!(save(&scratch.0, "first", &bundle()).is_err());
    assert_eq!(fs::read(&first).unwrap(), exact);
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 2);
}

#[test]
fn invalid_envelopes_never_load_or_modify_valid_snapshot() {
    let scratch = Scratch::new();
    let good_path = save(&scratch.0, "good", &dated_bundle()).unwrap();
    let good = fs::read(&good_path).unwrap();
    let good_text = String::from_utf8(good.clone()).unwrap();
    let variants = [
        ("malformed", b"not-json".to_vec()),
        ("truncated", good[..good.len() - 1].to_vec()),
        (
            "tampered",
            good_text.replace("batch-1", "batch-2").into_bytes(),
        ),
        (
            "duplicate",
            good_text
                .replacen(
                    "\"schema_version\":1",
                    "\"schema_version\":1,\"schema_version\":1",
                    1,
                )
                .into_bytes(),
        ),
        ("noncanonical", format!("{good_text}\n").into_bytes()),
    ];
    for (name, bytes) in variants {
        use std::io::Write as _;
        let path = scratch.0.join(format!("{name}.json"));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(&path).unwrap().write_all(&bytes).unwrap();
        assert!(load(&scratch.0, name).is_err(), "accepted {name}");
    }
    assert_eq!(fs::read(good_path).unwrap(), good);
}

#[test]
fn distinct_historical_versions_and_known_at_cutoff() {
    let input = dated_bundle();
    let snapshot = Snapshot::build(&input).unwrap();
    let versions: Vec<_> = snapshot.versions().filter(|v| v.doc_key == DOC).collect();
    assert_eq!(versions.len(), 3);
    assert_eq!(
        versions
            .iter()
            .map(|v| v.version_id.as_str())
            .collect::<Vec<_>>(),
        [V1, V2, V3]
    );
    assert_eq!(versions[0].fingerprint, versions[2].fingerprint);
    assert_eq!(
        snapshot.version(V1).unwrap().payload()["provisions"],
        snapshot.version(V3).unwrap().payload()["provisions"]
    );
    assert_ne!(
        snapshot.version(V1).unwrap().payload()["provisions"],
        snapshot.version(V2).unwrap().payload()["provisions"]
    );
    assert!(snapshot.version("demo:unknown").is_none());
    assert_ne!(versions[0].fingerprint, versions[1].fingerprint);
    assert!(versions[0].observed_at < versions[1].observed_at);
    assert!(versions[1].observed_at < versions[2].observed_at);

    for (date, version) in [("2026-03-31", V1), ("2026-04-01", V2), ("2026-06-01", V3)] {
        let decision = snapshot.resolve(DOC, date, FINAL_KNOWN);
        assert_eq!(
            decision.status,
            Status::Active,
            "{date}: {}",
            decision.reason
        );
        assert_eq!(decision.version_id.as_deref(), Some(version));
        assert_eq!(decision.parts[0].version_id.as_deref(), Some(version));
        assert!(!decision.evidence.is_empty());
    }
    let early = snapshot.resolve(DOC, "2026-03-01", "2026-01-03T01:30:00Z");
    assert_eq!(early.status, Status::Active);
    assert_eq!(early.version_id.as_deref(), Some(V1));
    assert!(!early.evidence.iter().any(|url| {
        url == "https://example.invalid/second" || url == "https://example.invalid/third"
    }));
    let later = snapshot.resolve(DOC, "2026-04-01", "2026-01-03T01:30:00Z");
    assert_eq!(later.status, Status::Unknown);
    assert_eq!(later.version_id, None);
}

#[test]
fn missing_and_incompatible_evidence_links_fail_closed() {
    let input = dated_bundle();
    let original = input.events[0].clone();
    let mut mutations = Vec::new();

    let mut bad = original.clone();
    bad.version_id = None;
    mutations.push(bad);
    let mut bad = original.clone();
    bad.version_id = Some("demo:001-v999999".into());
    mutations.push(bad);
    let mut bad = original.clone();
    bad.version_id = Some("demo:002-v000001".into());
    mutations.push(bad);
    let mut bad = original.clone();
    bad.version_id = Some(V2.into()); // not yet observed at event known_at
    mutations.push(bad);
    let mut bad = original.clone();
    bad.target_scope = Some("d2".into());
    mutations.push(bad);
    let mut bad = original.clone();
    bad.basis_doc = "demo:missing".into();
    mutations.push(bad);
    let mut bad = original.clone();
    bad.basis_doc = "demo:002".into(); // basis not yet observed at event known_at
    mutations.push(bad);
    let mut bad = original;
    bad.basis_scope = Some("missing".into());
    mutations.push(bad);

    for bad in mutations {
        let mut test = input.clone();
        test.events = vec![bad];
        let snapshot = Snapshot::build(&test).unwrap();
        let decision = snapshot.resolve(DOC, "2026-03-01", FINAL_KNOWN);
        assert_eq!(decision.status, Status::Unknown);
        assert_eq!(decision.version_id, None);
        assert!(
            decision
                .evidence
                .iter()
                .any(|url| url == "https://example.invalid/first")
        );
    }
}

#[test]
fn reject_non_demo_inputs_duplicate_keys_and_public_dist_paths() {
    let scratch = Scratch::new();
    let input = dated_bundle();
    let mut real_source = input.clone();
    real_source.batches[0].rows[0] =
        real_source.batches[0].rows[0].replace("\"source_id\":\"demo\"", "\"source_id\":\"real\"");
    assert!(Snapshot::build(&real_source).is_err());
    assert!(save(&scratch.0, "real-source", &real_source).is_err());

    let mut duplicate = input.clone();
    duplicate.batches[0].rows[0] = duplicate.batches[0].rows[0].replacen(
        "\"schema_version\":1",
        "\"schema_version\":1,\"schema_version\":1",
        1,
    );
    assert!(Snapshot::build(&duplicate).is_err());
    assert!(save(&scratch.0, "duplicate-key", &duplicate).is_err());

    let mut bad_url = input.clone();
    bad_url.events[0].evidence_url = "https://vbpl.vn/".into();
    assert!(Snapshot::build(&bad_url).is_err());
    assert!(save(&scratch.0, "real-evidence", &bad_url).is_err());

    assert!(save(&scratch.0, "../escape", &input).is_err());
    let public_dir = scratch.0.join("dist").join("vietlaw-synthetic-not-private");
    fs::create_dir_all(&public_dir).unwrap();
    assert!(save(&public_dir, "public", &input).is_err());
    assert_eq!(fs::read_dir(&public_dir).unwrap().count(), 0);
}

#[test]
fn overlapping_same_observation_conflict_cannot_borrow_verification() {
    let mut input = dated_bundle();
    let mut row: serde_json::Value = serde_json::from_str(&input.batches[0].rows[0]).unwrap();
    row["title"] = "Mâu thuẫn tổng hợp".into();
    input.batches[0].rows.push(row.to_string());
    let snapshot = Snapshot::build(&input).unwrap();
    assert_eq!(
        snapshot.effects("batch-1").unwrap().last(),
        Some(&Effect::Conflict)
    );
    let result = snapshot.resolve(DOC, "2026-03-01", FINAL_KNOWN);
    assert_eq!(result.status, Status::Unknown);
    assert_eq!(result.version_id, None);
}

#[test]
fn closed_historical_scope_does_not_poison_new_shape() {
    let mut input = bundle();
    let mut earlier: serde_json::Value = serde_json::from_str(&input.batches[0].rows[0]).unwrap();
    earlier["provisions"].as_array_mut().unwrap().push(serde_json::json!({
        "scope_id":"d2","parent_scope":null,"label_raw":"Điều 2","text":"Điều mẫu bị thay","source_anchor":"d2"}));
    input.batches[0].rows = vec![earlier.to_string(), input.batches[0].rows[3].clone()];
    let mut old = event(
        "old-scope",
        V1,
        "2026-02-01",
        Some("2026-04-01"),
        "2026-01-03T01:00:00Z",
    );
    old.target_scope = Some("d2".into());
    input.events = vec![
        old,
        event("new-shape", V2, "2026-04-01", None, "2026-01-03T02:30:00Z"),
    ];
    let snap = Snapshot::build(&input).unwrap();
    let result = snap.resolve(DOC, "2026-05-01", FINAL_KNOWN);
    assert_eq!(result.status, Status::Active, "{}", result.reason);
    assert_eq!(result.version_id.as_deref(), Some(V2));
    assert_eq!(result.parts.len(), 1);
    assert_eq!(result.parts[0].scope_id.as_deref(), Some("d1"));
}

#[cfg(unix)]
#[test]
fn refuse_public_modes_and_symlink_files() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let scratch = Scratch::new();
    let input = dated_bundle();
    let good = save(&scratch.0, "good", &input).unwrap();
    symlink(&good, scratch.0.join("alias.json")).unwrap();
    assert!(load(&scratch.0, "alias").is_err());
    fs::set_permissions(&scratch.0, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(load(&scratch.0, "good").is_err());
    assert!(save(&scratch.0, "bad", &input).is_err());
    fs::set_permissions(&scratch.0, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(load(&scratch.0, "good").unwrap(), input);
}

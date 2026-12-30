use serde_json::Value;
use vietlawopen::{
    history::{Effect, History},
    vbpl::parse_synthetic,
};

#[test]
fn independent_fixture_oracle_matches_each_observation() {
    let input = include_str!("fixtures/vbpl/history-v1.jsonl");
    let oracle: Value =
        serde_json::from_str(include_str!("fixtures/vbpl/history-v1.expected.json")).unwrap();
    assert_eq!(oracle["production_allowed"], false);
    let expected = oracle["expect"].as_array().unwrap();
    assert_eq!(input.lines().count(), expected.len());
    let mut h = History::default();
    for (line, row) in input.lines().zip(expected) {
        let (key, effect) = match parse_synthetic(line) {
            Ok(c) => {
                let key = c.doc_key().to_owned();
                let effect = match h.ingest(c) {
                    Effect::Appended => "append",
                    Effect::Unchanged => "unchanged",
                    Effect::QuarantineLate => "quarantine_late",
                    Effect::Conflict => "conflict",
                };
                (Some(key), effect)
            }
            Err(_) => {
                let v: Value = serde_json::from_str(line).unwrap();
                assert!(v.get("external_id").is_none());
                (None, "reject_missing_external_id")
            }
        };
        assert_eq!(key.as_deref(), row[1].as_str());
        assert_eq!(effect, row[2].as_str().unwrap());
        assert_eq!(
            h.versions("demo:001").len() as u64,
            row[3].as_u64().unwrap()
        );
        assert_eq!(
            h.versions("demo:002").len() as u64,
            row[4].as_u64().unwrap()
        );
    }
    assert_eq!(h.quarantined(), 1);
}

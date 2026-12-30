//! Private, offline metadata queue. No fetch, mutation, status, or admission.
//! Usage: cargo run --locked --offline --example source_queue -- input.json
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::File,
    io::{Read, Write},
    process::ExitCode,
};
use vietlawopen::{
    corpus::CorpusDocument,
    real_reader::load_registry,
    source_queue::{Provider, QueueEntry, Receipt, compare},
};

const MAX_BYTES: u64 = 1024 * 1024;
const MAX_RECEIPTS: usize = 256;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    schema_version: u32,
    observed: Vec<Receipt>,
    #[serde(default)]
    reviewed_baseline: Vec<Receipt>,
}

#[derive(Serialize)]
struct Report {
    schema_version: u32,
    purpose: &'static str,
    metadata_baseline_basis: &'static str,
    registry_source_count: usize,
    compared: Vec<QueueEntry>,
    deferred: Vec<Deferred>,
    unsupported_registry: Vec<UnsupportedSource>,
}
#[derive(Serialize)]
struct Deferred {
    source_key: String,
    observed_on: String,
    reason: &'static str,
}
#[derive(Serialize)]
struct UnsupportedSource {
    source_key: String,
    reason: &'static str,
}

fn key(r: &Receipt) -> String {
    let namespace = match r.provider {
        Provider::GovernmentPortal => "chinhphu",
        Provider::KhanhHoaGazette => "congbaokhanhhoa",
        Provider::HuePortal => "huegov",
    };
    format!("{namespace}:{}", r.source_id)
}

fn parse(reader: impl Read) -> Result<Input, &'static str> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "input read failed")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("input exceeds 1 MiB");
    }
    let input: Input = serde_json::from_slice(&bytes).map_err(|_| "invalid receipt JSON")?;
    if input.schema_version != 1
        || input.observed.len() > MAX_RECEIPTS
        || input.reviewed_baseline.len() > MAX_RECEIPTS
    {
        return Err("invalid schema or receipt count exceeds 256 per list");
    }
    Ok(input)
}

fn plan(input: Input, docs: &[&CorpusDocument]) -> Result<Report, &'static str> {
    let mut registry = BTreeMap::new();
    let mut unsupported_registry = Vec::new();
    for doc in docs {
        let id = &doc.text().doc_key;
        if !doc.requires_source_review() || registry.insert(id.clone(), *doc).is_some() {
            return Err("invalid reviewed registry identity");
        }
        if doc.source_bundle().is_some() {
            unsupported_registry.push(UnsupportedSource {
                source_key: id.clone(),
                reason: "deferred_multi_component_receipt_schema_v1",
            });
        } else if doc.source_proof().is_none() {
            return Err("reviewed registry missing source proof");
        }
    }
    unsupported_registry.sort_by(|a, b| a.source_key.cmp(&b.source_key));
    let mut baseline_keys = BTreeSet::new();
    for r in &input.reviewed_baseline {
        let id = key(r);
        let doc = registry
            .get(&id)
            .ok_or("baseline is not an admitted reviewed registry source")?;
        let proof = doc
            .source_proof()
            .ok_or("multi-component source is deferred; schema v1 is unsupported")?;
        // Source identity/bytes only. Portal title/dates/jurisdiction/observation
        // timestamp belong to the separately reviewed caller receipt, not a
        // reconstructed claim from reader display text or source review date.
        if r.observed_portal_url != proof.portal_url
            || r.pdf_url.as_deref() != Some(&proof.signed_pdf_url)
            || r.pdf_sha256.as_deref() != Some(&proof.pdf_sha256)
            || !baseline_keys.insert(id)
        {
            return Err("baseline does not match reviewed source identity and PDF proof");
        }
    }
    for r in &input.observed {
        if registry
            .get(&key(r))
            .is_some_and(|d| d.source_bundle().is_some())
        {
            return Err(
                "multi-component source is deferred; schema v1 observations are unsupported",
            );
        }
    }
    // This validates ALL supported receipts and duplicate/stale conflicts
    // before reporting anything, even observations destined for deferral.
    let queue = compare(&input.observed, &input.reviewed_baseline).map_err(|e| e.0)?;
    let mut compared = Vec::new();
    let mut deferred = Vec::new();
    for entry in queue {
        if registry.contains_key(&entry.source_key) && !baseline_keys.contains(&entry.source_key) {
            deferred.push(Deferred {
                source_key: entry.source_key,
                observed_on: entry.receipt.observed_on,
                reason: "deferred_reviewed_baseline_missing",
            });
        } else {
            compared.push(entry);
        }
    }
    Ok(Report {
        schema_version: 1,
        purpose: "private metadata review queue; not source admission, legal status, or publication",
        metadata_baseline_basis: "caller-asserted independently reviewed metadata receipts; registry confirms only source identity and original PDF proof",
        registry_source_count: registry.len(),
        compared,
        deferred,
        unsupported_registry,
    })
}

fn run() -> Result<(), &'static str> {
    let mut args = env::args_os().skip(1);
    let path = args
        .next()
        .ok_or("usage: source_queue <private-receipts.json>")?;
    if args.next().is_some() {
        return Err("usage: source_queue <private-receipts.json>");
    }
    if !std::fs::symlink_metadata(&path)
        .map_err(|_| "input metadata unavailable")?
        .is_file()
    {
        return Err("input must be a regular file (not a symlink)");
    }
    let file = File::open(path).map_err(|_| "private input file unavailable")?;
    if !file
        .metadata()
        .map_err(|_| "input metadata unavailable")?
        .is_file()
    {
        return Err("input must be a regular file");
    }
    let input = parse(file)?;
    let registry = load_registry().map_err(|_| "reviewed corpus registry cannot be verified")?;
    let docs: Vec<_> = registry.iter().map(|d| d.corpus_document()).collect();
    let report = plan(input, &docs)?;
    // Serialize completely before any stdout write: invalid input emits no
    // classification. No output file or corpus mutation.
    let mut output =
        serde_json::to_vec_pretty(&report).map_err(|_| "report serialization failed")?;
    output.push(b'\n');
    std::io::stdout()
        .lock()
        .write_all(&output)
        .map_err(|_| "report output failed")
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("source_queue: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(id: &str) -> Receipt {
        Receipt {
            schema_version: 1,
            provider: Provider::GovernmentPortal,
            source_id: id.into(),
            portal_url: format!("https://vanban.chinhphu.vn/?docid={id}&pageid=27160"),
            observed_portal_url: format!("https://vanban.chinhphu.vn/?docid={id}&pageid=27160"),
            title: "Test-only metadata".into(),
            number: "TEST".into(),
            issuer: "Test".into(),
            jurisdiction: "Toàn quốc".into(),
            issued_on: None,
            stated_effective_on: None,
            observed_on: "2026-12-30".into(),
            pdf_url: Some("https://datafiles.chinhphu.vn/test-only.pdf".into()),
            pdf_sha256: Some("a".repeat(64)),
        }
    }
    fn input(observed: Vec<Receipt>, reviewed_baseline: Vec<Receipt>) -> Input {
        Input {
            schema_version: 1,
            observed,
            reviewed_baseline,
        }
    }
    #[test]
    fn bounded_shape_and_empty_output() {
        assert!(parse(&b"{\"schema_version\":1,\"observed\":[],\"unexpected\":1}"[..]).is_err());
        assert!(parse(&vec![b' '; MAX_BYTES as usize + 1][..]).is_err());
        assert!(parse(&b"{\"schema_version\":1,\"observed\":[]}"[..]).is_ok());
        let oversized = serde_json::to_vec(&serde_json::json!({
            "schema_version":1,
            "observed":vec![fixture("99999999");MAX_RECEIPTS+1]
        }))
        .unwrap();
        assert!(parse(&oversized[..]).is_err());
        let registry = load_registry().unwrap();
        let docs: Vec<_> = registry.iter().map(|d| d.corpus_document()).collect();
        let report = plan(input(vec![], vec![]), &docs).unwrap();
        assert_eq!(report.registry_source_count, docs.len());
        assert_eq!(report.unsupported_registry.len(), 1);
        assert_eq!(report.unsupported_registry[0].source_key, "chinhphu:219043");
    }
    #[test]
    fn registry_proof_only_metadata_dates_are_not_fabricated() {
        let registry = load_registry().unwrap();
        let docs: Vec<_> = registry.iter().map(|d| d.corpus_document()).collect();
        let doc = docs
            .iter()
            .find(|d| d.text().doc_key == "chinhphu:215244")
            .unwrap();
        let pr = doc.source_proof().unwrap();
        let mut baseline = fixture("215244");
        baseline.observed_portal_url = pr.portal_url.clone();
        baseline.pdf_url = Some(pr.signed_pdf_url.clone());
        baseline.pdf_sha256 = Some(pr.pdf_sha256.clone());
        let mut r = baseline.clone();
        r.observed_on = "2026-12-31".into();
        let report = plan(input(vec![r.clone()], vec![]), &docs).unwrap();
        assert!(report.compared.is_empty());
        assert_eq!(
            report.deferred[0].reason,
            "deferred_reviewed_baseline_missing"
        );
        let report = plan(input(vec![r.clone()], vec![baseline.clone()]), &docs).unwrap();
        assert_eq!(
            report.compared[0].disposition,
            vietlawopen::source_queue::Disposition::UnchangedObservation
        );
        assert!(report.compared[0].receipt.stated_effective_on.is_none());
        r.title = "changed test metadata".into();
        let report = plan(input(vec![r], vec![baseline.clone()]), &docs).unwrap();
        assert_eq!(
            report.compared[0].disposition,
            vietlawopen::source_queue::Disposition::ChangedReviewRequired
        );
        baseline.pdf_sha256 = Some("f".repeat(64));
        assert!(plan(input(vec![], vec![baseline]), &docs).is_err());
        assert!(plan(input(vec![fixture("219043")], vec![]), &docs).is_err());
        assert!(plan(input(vec![], vec![fixture("99999999")]), &docs).is_err());
        let unknown = fixture("99999999");
        assert_eq!(
            plan(input(vec![unknown], vec![]), &docs).unwrap().compared[0].disposition,
            vietlawopen::source_queue::Disposition::NewReviewRequired
        );
    }
}

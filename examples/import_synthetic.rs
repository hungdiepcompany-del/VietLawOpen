//! Print a local audit report; never write to dist or contact a source.
use serde_json::json;
use std::{collections::BTreeSet, env, fs::File, io::Read, process::ExitCode};
use vietlawopen::{
    history::{Effect, History},
    vbpl::parse_synthetic,
};

fn run() -> Result<ExitCode, &'static str> {
    let mut args = env::args_os().skip(1);
    let path = args
        .next()
        .ok_or("usage: import_synthetic <fixture.jsonl>")?;
    if args.next().is_some() {
        return Err("expected exactly one local file");
    }
    let file = File::open(path).map_err(|_| "cannot open fixture")?;
    if !file
        .metadata()
        .map_err(|_| "cannot read fixture metadata")?
        .is_file()
    {
        return Err("expected regular file");
    }
    const MAX_BYTES: usize = 8 * 1024 * 1024;
    let mut input = Vec::new();
    file.take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut input)
        .map_err(|_| "cannot read fixture")?;
    if input.len() > MAX_BYTES {
        return Err("fixture exceeds 8 MiB");
    }
    let input = std::str::from_utf8(&input).map_err(|_| "fixture must be UTF-8")?;
    if input.is_empty() {
        return Err("empty fixture");
    }
    let mut history = History::default();
    let mut keys = BTreeSet::new();
    let mut rejected = 0;
    for (index, line) in input.lines().enumerate() {
        let (key, effect) = match parse_synthetic(line) {
            Ok(candidate) => {
                let key = candidate.doc_key().to_owned();
                keys.insert(key.clone());
                let effect = match history.ingest(candidate) {
                    Effect::Appended => "append",
                    Effect::Unchanged => "unchanged",
                    Effect::QuarantineLate => "quarantine_late",
                    Effect::Conflict => "conflict",
                };
                (Some(key), effect)
            }
            Err(_) => {
                rejected += 1;
                (None, "invalid_input")
            }
        };
        println!("{}", json!({"line":index+1,"doc_key":key,"effect":effect}));
    }
    let versions: usize = keys.iter().map(|k| history.versions(k).len()).sum();
    println!(
        "{}",
        json!({"documents":keys.len(),"versions":versions,"quarantined":history.quarantined(),
        "rejected":rejected,"published":0,"synthetic_only":true})
    );
    Ok(if rejected > 0 || history.quarantined() > 0 {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    })
}

fn main() -> ExitCode {
    run().unwrap_or_else(|e| {
        eprintln!("{e}");
        ExitCode::FAILURE
    })
}

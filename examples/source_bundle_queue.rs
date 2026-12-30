//! Compare private offline observations with the reviewed NĐ301 bundle only.
//! Usage: cargo run --locked --offline --example source_bundle_queue -- receipt.json
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
    process::ExitCode,
};
use vietlawopen::{
    real_reader::load_registry,
    source_bundle_queue::{Input, compare},
};

const MAX_BYTES: u64 = 1024 * 1024;
const REVIEWED_KEY: &str = "chinhphu:219043";

fn parse(reader: impl Read) -> Result<Input, &'static str> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "input read failed")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("input exceeds 1 MiB");
    }
    serde_json::from_slice(&bytes).map_err(|_| "invalid v2 bundle receipt JSON")
}

fn read_receipt(path: &Path) -> Result<Input, &'static str> {
    let metadata = fs::symlink_metadata(path).map_err(|_| "cannot inspect input")?;
    if !metadata.is_file() {
        return Err("input must be a regular, non-symlink file");
    }
    if metadata.len() > MAX_BYTES {
        return Err("input exceeds 1 MiB");
    }
    let file = File::open(path).map_err(|_| "cannot open input")?;
    let opened = file.metadata().map_err(|_| "cannot inspect opened input")?;
    if !opened.is_file() {
        return Err("opened input must be a regular file");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (metadata.dev(), metadata.ino()) != (opened.dev(), opened.ino()) {
            return Err("input changed while opening");
        }
    }
    parse(file)
}

fn run() -> Result<(), &'static str> {
    let mut args = env::args_os().skip(1);
    let path = args.next().ok_or("expected one receipt file")?;
    if args.next().is_some() {
        return Err("expected one receipt file");
    }
    let input = read_receipt(Path::new(&path))?;
    let registry = load_registry().map_err(|_| "cannot validate reviewed registry")?;
    let mut matches = registry
        .iter()
        .map(|record| record.corpus_document())
        .filter(|doc| doc.text().doc_key == REVIEWED_KEY);
    let doc = matches.next().ok_or("reviewed bundle not found")?;
    if matches.next().is_some() || doc.source_bundle().is_none() {
        return Err("invalid reviewed bundle registry");
    }
    let report = compare(&input, doc).map_err(|_| "invalid bundle comparison evidence")?;
    let mut bytes = serde_json::to_vec_pretty(&report).map_err(|_| "cannot encode report")?;
    bytes.push(b'\n');
    io::stdout()
        .lock()
        .write_all(&bytes)
        .map_err(|_| "cannot write report")
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("source_bundle_queue: {reason}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bound_checked_before_json_and_never_reads_unbounded_stream() {
        assert_eq!(parse(io::repeat(b' ')).err(), Some("input exceeds 1 MiB"));
        assert_eq!(
            parse(io::repeat(b' ').take(MAX_BYTES)).err(),
            Some("invalid v2 bundle receipt JSON")
        );
    }
}

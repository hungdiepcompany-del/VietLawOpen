//! Private CLI for the source-only reviewed OCR evidence adapter.
//! Operator supplies exact independently managed pins and ACL-restricted local
//! evidence filenames. No fetching, OCR, PDF read, authority or raw output.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};
use vietlawopen::ocr_evidence::{ReviewPins, review_scanned_clause};

#[derive(Deserialize)]
struct Candidate {
    schema: u8,
    status: String,
    source_key: String,
    pdf_sha256: String,
    physical_page: u32,
    label: String,
    text: String,
    body_utf8_bytes: usize,
    body_sha256: String,
    canonical_section_sha256: String,
    ocr_observation_sha256: String,
    source_admission: bool,
    ai_processing_authorized: bool,
}
fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn ordinary(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    true
}
fn safe_private_root() -> Result<PathBuf, &'static str> {
    let root = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("private root")?)
        .join("VietLawOpen-Ocr-Private");
    let md = fs::symlink_metadata(&root).map_err(|_| "private root")?;
    if !ordinary(&md) || !md.is_dir() {
        return Err("private root");
    }
    for parent in root.ancestors().skip(1) {
        let md = fs::symlink_metadata(parent).map_err(|_| "private parent")?;
        if !ordinary(&md) || !md.is_dir() {
            return Err("private parent");
        }
    }
    Ok(root)
}
fn read_private(root: &Path, name: &str, limit: usize) -> Result<Vec<u8>, &'static str> {
    if name.len() > 180
        || !name.ends_with(".json")
        || name.contains("..")
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err("private filename");
    }
    let p = root.join(name);
    let m = fs::symlink_metadata(&p).map_err(|_| "private file")?;
    if !ordinary(&m) || !m.is_file() || m.len() as usize > limit {
        return Err("private file");
    }
    let mut buf = Vec::new();
    File::open(p)
        .map_err(|_| "private file")?
        .take((limit + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|_| "private file")?;
    if buf.is_empty() || buf.len() > limit {
        return Err("private size");
    }
    Ok(buf)
}
fn run() -> Result<(), &'static str> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [
        obs_name,
        review_name,
        cand_name,
        key,
        pdf,
        crop,
        obs_pin,
        review_pin,
        cand_pin,
    ] = args.as_slice()
    else {
        return Err("arguments");
    };
    let root = safe_private_root()?;
    let ob = read_private(&root, obs_name, 8192)?;
    let rb = read_private(&root, review_name, 8192)?;
    let cb = read_private(&root, cand_name, 16384)?;
    if sha(&cb) != *cand_pin {
        return Err("candidate pin");
    }
    let c: Candidate = serde_json::from_slice(&cb).map_err(|_| "candidate JSON")?;
    if c.schema != 1
        || c.status != "private_visual_candidate_independent_review_pending"
        || c.source_key != *key
        || c.pdf_sha256 != *pdf
        || c.ocr_observation_sha256 != *obs_pin
        || c.body_utf8_bytes != c.text.len()
        || c.body_sha256 != sha(c.text.as_bytes())
        || c.source_admission
        || c.ai_processing_authorized
    {
        return Err("candidate scope");
    }
    let pins = ReviewPins {
        source_key: key,
        pdf_sha256: pdf,
        crop_sha256: crop,
        observation_sha256: obs_pin,
        review_sha256: review_pin,
    };
    let out =
        review_scanned_clause(&ob, &rb, &pins, &c.label, &c.text).map_err(|_| "review hold")?;
    if out.anchor_candidate.pages != [c.physical_page]
        || out.anchor_candidate.section_sha256 != c.canonical_section_sha256
    {
        return Err("candidate cross-check");
    }
    let result = serde_json::json!({
      "status":"ProposedPrivateAnchorOnly","source_key":out.source_key,"pdf_sha256":out.pdf_sha256,"crop_sha256":out.crop_sha256,
      "observation_sha256":out.observation_sha256,"review_sha256":out.review_sha256,"candidate_sha256":cand_pin,
      "diagnostic_confidence_bp":out.diagnostic_confidence_bp,"anchor_candidate":out.anchor_candidate,
      "source_admission":false,"ai_processing_authorized":false});
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, &result).map_err(|_| "output")?;
    out.write_all(b"\n").map_err(|_| "output")
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("HOLD: {reason}");
            ExitCode::FAILURE
        }
    }
}

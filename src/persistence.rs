//! Private, immutable synthetic ledger files. No cloud storage or publication.
use crate::snapshot::Snapshot;
use crate::snapshot_model::{Bundle, MAX_BUNDLE_BYTES, SnapshotError, safe_id};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fmt::Write as _,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    schema_version: u32,
    digest: String,
    bundle: Bundle,
}
fn digest(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(64);
    for b in Sha256::digest(bytes) {
        write!(&mut s, "{b:02x}").expect("String formatting");
    }
    s
}
fn path(dir: &Path, name: &str) -> Result<PathBuf, SnapshotError> {
    // Caller creates a dedicated private scratch directory. Never create a directory,
    // overwrite an existing file, or allow a destination under a public dist tree.
    if !dir.is_absolute()
        || !dir
            .file_name()
            .and_then(|x| x.to_str())
            .is_some_and(|s| s.starts_with("vietlaw-synthetic-"))
        || !safe_id(name)
        || dir
            .components()
            .any(|c| c.as_os_str().eq_ignore_ascii_case("dist"))
    {
        return Err(SnapshotError(
            "invalid private synthetic directory or filename",
        ));
    }
    if fs::canonicalize(dir).map_err(|_| SnapshotError("private directory not found"))? != dir
        || !fs::symlink_metadata(dir)
            .map_err(|_| SnapshotError("private directory unavailable"))?
            .file_type()
            .is_dir()
    {
        return Err(SnapshotError("private directory must not be a symlink"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if fs::metadata(dir)
            .map_err(|_| SnapshotError("private directory unavailable"))?
            .permissions()
            .mode()
            & 0o077
            != 0
        {
            return Err(SnapshotError("private directory must be owner-only"));
        }
    }
    Ok(dir.join(format!("{name}.json")))
}
fn make_bytes(bundle: &Bundle) -> Result<Vec<u8>, SnapshotError> {
    Snapshot::build(bundle)?;
    let canonical =
        serde_json::to_vec(bundle).map_err(|_| SnapshotError("bundle serialization failed"))?;
    let envelope = Envelope {
        schema_version: 1,
        digest: digest(&canonical),
        bundle: bundle.clone(),
    };
    let result = serde_json::to_vec(&envelope)
        .map_err(|_| SnapshotError("snapshot serialization failed"))?;
    if result.len() > MAX_BUNDLE_BYTES {
        return Err(SnapshotError("snapshot too large"));
    }
    Ok(result)
}
pub fn save(dir: &Path, name: &str, bundle: &Bundle) -> Result<PathBuf, SnapshotError> {
    let destination = path(dir, name)?;
    let result = make_bytes(bundle)?;
    // A same-directory hard link publishes a fully written immutable file without
    // overwrite (unlike rename on Unix). No partial final file is ever made visible.
    let temp = dir.join(format!(
        ".pending-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&temp)
        .map_err(|_| SnapshotError("cannot create staged snapshot"))?;
    let written = file.write_all(&result).and_then(|_| file.sync_all());
    drop(file);
    let committed = written.and_then(|_| fs::hard_link(&temp, &destination));
    // Clean only the temporary file created by this operation; never unlink a final snapshot.
    let _ = fs::remove_file(&temp);
    committed
        .map_err(|_| SnapshotError("snapshot write failed or immutable name already exists"))?;
    // Directory fsync is available on Unix; unsupported platforms still have the
    // immutable complete-file link, but this isn't a power-loss durability promise.
    #[cfg(unix)]
    File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|_| SnapshotError("snapshot linked but directory sync not confirmed"))?;
    Ok(destination)
}
pub fn load(dir: &Path, name: &str) -> Result<Bundle, SnapshotError> {
    let file_path = path(dir, name)?;
    let meta = fs::symlink_metadata(&file_path).map_err(|_| SnapshotError("snapshot not found"))?;
    if !meta.file_type().is_file() || meta.len() > MAX_BUNDLE_BYTES as u64 {
        return Err(SnapshotError("invalid snapshot file"));
    }
    let mut bytes = Vec::new();
    File::open(file_path)
        .map_err(|_| SnapshotError("cannot open snapshot"))?
        .take((MAX_BUNDLE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| SnapshotError("snapshot read failed"))?;
    if bytes.len() > MAX_BUNDLE_BYTES {
        return Err(SnapshotError("snapshot exceeds size bound"));
    }
    // Struct deserialization rejects duplicate declared fields and unknown fields.
    // The typed ledger stores observation strings, so parse_synthetic independently
    // rejects duplicate JSON fields inside each row when rebuilding the snapshot.
    let envelope: Envelope =
        serde_json::from_slice(&bytes).map_err(|_| SnapshotError("invalid snapshot structure"))?;
    if envelope.schema_version != 1 {
        return Err(SnapshotError("unsupported snapshot envelope"));
    }
    let canonical = serde_json::to_vec(&envelope.bundle)
        .map_err(|_| SnapshotError("bundle serialization failed"))?;
    if digest(&canonical) != envelope.digest {
        return Err(SnapshotError("snapshot integrity mismatch"));
    }
    // Require canonical encoding, including all nullable fields and exact key
    // order; this prevents silent conversion of missing optional fields to null.
    if serde_json::to_vec(&envelope).map_err(|_| SnapshotError("snapshot serialization failed"))?
        != bytes
    {
        return Err(SnapshotError("snapshot noncanonical"));
    }
    Snapshot::build(&envelope.bundle)?;
    Ok(envelope.bundle)
}

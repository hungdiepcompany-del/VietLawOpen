use std::{fs, io, path::Path};

const PAGE: &str = include_str!("index.html");
fn main() -> io::Result<()> {
    build_site(Path::new("dist"))
}

// The current release contains exactly one known page. Reject stale fixture
// dumps, unknown files and symlinks instead of deleting user data or publishing them.
fn build_site(dist: &Path) -> io::Result<()> {
    match fs::symlink_metadata(dist) {
        Ok(m) if !m.file_type().is_dir() => {
            return Err(io::Error::other("dist must be a real directory"));
        }
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => fs::create_dir(dist)?,
        Err(e) => return Err(e),
    }
    for entry in fs::read_dir(dist)? {
        let entry = entry?;
        if entry.file_name() != "index.html" || !entry.file_type()?.is_file() {
            return Err(io::Error::other(
                "unexpected content in dist; build in a clean directory",
            ));
        }
    }
    fs::write(dist.join("index.html"), PAGE)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn build_rejects_unexpected_outputs_without_removing_them() {
        let dir =
            std::env::temp_dir().join(format!("vietlawopen-fixture-guard-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("demo.jsonl"), b"synthetic").unwrap();
        assert!(build_site(&dir).is_err());
        assert_eq!(fs::read(dir.join("demo.jsonl")).unwrap(), b"synthetic");
        assert!(!dir.join("index.html").exists());
        fs::remove_file(dir.join("demo.jsonl")).unwrap();
        build_site(&dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join("index.html")).unwrap(), PAGE);
        fs::remove_file(dir.join("index.html")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn lightweight() {
        assert!(PAGE.len() <= 20 * 1024);
        for asset in ["<script", "@import", "<iframe", "<img"] {
            assert!(!PAGE.contains(asset));
        }
    }
    #[test]
    fn public_sources() {
        assert!(PAGE.contains("lang=\"vi\""));
        for host in ["vbpl.vn", "vanban.chinhphu.vn", "congbao.chinhphu.vn"] {
            assert!(PAGE.contains(&format!("href=\"https://{host}/\"")));
        }
    }
}

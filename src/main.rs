use std::{fs, io};

const PAGE: &str = include_str!("index.html");
fn main() -> io::Result<()> {
    fs::create_dir_all("dist")?;
    fs::write("dist/index.html", PAGE)
}
#[cfg(test)]
mod tests {
    use super::*;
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

//! Explicit preview-only application entry point using one reviewed official source.
use std::{env, io, path::PathBuf};
fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let out = args
        .next()
        .ok_or_else(|| io::Error::other("usage: build_reader <new-output-directory>"))?;
    if args.next().is_some() {
        return Err(io::Error::other("exactly one output directory"));
    }
    let files = vietlawopen::real_reader::build_reader(&PathBuf::from(out))?;
    for page in files {
        println!("{}\t{}\t{}", page.sha256, page.size, page.relative_path);
    }
    Ok(())
}

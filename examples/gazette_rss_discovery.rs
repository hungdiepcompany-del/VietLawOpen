//! Offline source-only adapter. No transport, credentials, or persistence.
//! Usage: gazette_rss_discovery SOURCE MODE EXACT_URL BODY_SHA256 MAX_ITEMS MAX_RESPONSE_BYTES < supplied.xml
use std::{
    env,
    io::{self, Read, Write},
    process::ExitCode,
};
use vietlawopen::gazette_rss_discovery::{MAX_BODY, observe_for_discovery};

fn run() -> Result<(), &'static str> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [source, mode, url, digest, count, limit] = args.as_slice() else {
        return Err("scope");
    };
    let count = count.parse::<usize>().map_err(|_| "item bound")?;
    let limit = limit.parse::<usize>().map_err(|_| "body bound")?;
    if !(1..=MAX_BODY).contains(&limit) {
        return Err("body bound");
    }
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "input")?;
    let output = observe_for_discovery(source, mode, url, &bytes, digest, count, limit)
        .map_err(|_| "hold")?;
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, &output).map_err(|_| "output")?;
    stdout.write_all(b"\n").map_err(|_| "output")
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

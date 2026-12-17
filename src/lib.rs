//! Strip DNSSEC and deterministically anonymise BIND-style zonefiles.

pub mod anonymise;
pub mod cli;
pub mod error;
pub mod name;
pub mod progress;
pub mod rr;
pub mod zonefile;

pub use anonymise::{anonymise_records, write_records, Anonymiser};
pub use error::{Error, Result};
pub use zonefile::{parse_file, parse_str, Record};

use crate::progress::{Progress, ProgressMode};
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

/// Run the full pipeline for library / binary callers.
pub fn run_pipeline(
    input: Option<&Path>,
    output: Option<&Path>,
    apex: &str,
    output_apex: Option<&str>,
    seed: &[u8],
    progress_mode: ProgressMode,
) -> Result<()> {
    let (text, total_bytes) = match input {
        Some(path) => {
            let data = fs::read(path)?;
            let len = data.len() as u64;
            (
                String::from_utf8(data).map_err(|e| Error::msg(format!("input not UTF-8: {e}")))?,
                len,
            )
        }
        None => {
            let mut buf = String::new();
            io::stdin().read_to_string(&mut buf)?;
            let len = buf.len() as u64;
            (buf, len)
        }
    };

    let progress = Progress::new(progress_mode, total_bytes.max(1));
    progress.set_position(0);

    let records = parse_str(&text, apex)?;
    progress.set_position(total_bytes / 3);

    let anon = anonymise_records(&records, seed, apex, output_apex)?;
    progress.set_position((total_bytes * 2) / 3);

    match output {
        Some(path) => {
            let mut f = fs::File::create(path)?;
            write_records(&anon, &mut f)?;
            f.flush()?;
        }
        None => {
            let stdout = io::stdout();
            let mut w = stdout.lock();
            write_records(&anon, &mut w)?;
            w.flush()?;
        }
    }

    progress.set_position(total_bytes.max(1));
    progress.finish();
    Ok(())
}

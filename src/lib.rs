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
pub use rr::strip_ds_records;
pub use zonefile::{parse_file, parse_str, ParsedZone, Record};

use crate::progress::{Progress, ProgressMode};
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

/// Options for [`run_pipeline`].
#[derive(Debug, Clone)]
pub struct PipelineOptions<'a> {
    pub input: Option<&'a Path>,
    pub output: Option<&'a Path>,
    pub apex: &'a str,
    pub output_apex: Option<&'a str>,
    pub seed: &'a [u8],
    pub progress_mode: ProgressMode,
    /// When true (default), drop DS records and report the count on stderr.
    pub strip_ds: bool,
}

/// Run the full pipeline for library / binary callers.
pub fn run_pipeline(opts: PipelineOptions<'_>) -> Result<()> {
    let (text, total_bytes) = match opts.input {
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

    let progress = Progress::new(opts.progress_mode, total_bytes.max(1));
    progress.set_position(0);

    let parsed = parse_str(&text, opts.apex)?;
    if parsed.dnssec_stripped > 0 {
        // One notice for any RRSIG/NSEC/DNSKEY/… dropped at parse time.
        writeln!(io::stderr(), "anon-zonefile: stripped DNSSEC material")?;
    }
    let mut records = parsed.records;
    if opts.strip_ds {
        let (kept, stripped) = strip_ds_records(records);
        if stripped > 0 {
            let noun = if stripped == 1 {
                "DS record"
            } else {
                "DS records"
            };
            writeln!(io::stderr(), "anon-zonefile: stripped {stripped} {noun}")?;
        }
        records = kept;
    }
    progress.set_position(total_bytes / 3);

    let anon = anonymise_records(&records, opts.seed, opts.apex, opts.output_apex)?;
    progress.set_position((total_bytes * 2) / 3);

    match opts.output {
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

use anon_zonefile::cli::Cli;
use anon_zonefile::progress::ProgressMode;
use anon_zonefile::{run_pipeline, PipelineOptions};
use anyhow::{Context, Result};
use clap::Parser;
use rand::RngCore;
use std::io::{self, Write};

fn main() -> Result<()> {
    let cli = Cli::parse();
    let force_off = cli.no_progress || cli.quiet;
    let mode = ProgressMode::resolve(cli.progress, force_off);

    let seed_bytes = match &cli.seed {
        Some(s) => parse_seed(s)?,
        None => {
            let mut buf = [0u8; 32];
            rand::rng().fill_bytes(&mut buf);
            let hex = hex::encode(buf);
            writeln!(io::stderr(), "anon-zonefile: generated seed {hex}")
                .context("write seed to stderr")?;
            buf.to_vec()
        }
    };

    run_pipeline(PipelineOptions {
        input: cli.input.as_deref(),
        output: cli.output.as_deref(),
        apex: &cli.apex,
        output_apex: cli.output_apex.as_deref(),
        seed: &seed_bytes,
        progress_mode: mode,
        strip_ds: cli.strip_ds,
    })
    .map_err(anyhow::Error::from)?;
    Ok(())
}

fn parse_seed(s: &str) -> Result<Vec<u8>> {
    let t = s.trim();
    if t.len() >= 2 && t.len().is_multiple_of(2) && t.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(hex::decode(t).context("decode hex seed")?)
    } else {
        Ok(t.as_bytes().to_vec())
    }
}

//! Clap CLI definition (library-visible for man pages / completions).

use clap::Parser;
use std::path::PathBuf;

pub const VERSION: &str = env!("ANON_ZONEFILE_VERSION");

#[derive(Debug, Parser)]
#[command(
    name = "anon-zonefile",
    version = VERSION,
    about = "Strip DNSSEC and deterministically anonymise BIND-style zonefiles",
    long_about = "Reads an RFC1035 / BIND master file ($ORIGIN, $TTL, $INCLUDE, \
$GENERATE), drops DNSSEC meta records (and DS by default), and rewrites domain \
names and addresses with a seeded deterministic map so shared names stay shared. \
Intended to produce TLD-shaped test zones for dwg-dnssec-signer without real \
registrant names."
)]
pub struct Cli {
    /// Input zonefile (default: stdin)
    #[arg(short, long, value_name = "PATH")]
    pub input: Option<PathBuf>,

    /// Output zonefile (default: stdout)
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<PathBuf>,

    /// Seed for reproducible anonymisation (hex or arbitrary string).
    /// If omitted, a random seed is generated and printed to stderr.
    #[arg(long, value_name = "SEED")]
    pub seed: Option<String>,

    /// Zone apex / default $ORIGIN (required for relative names)
    #[arg(long, value_name = "FQDN")]
    pub apex: String,

    /// Remap the input apex to this FQDN in the output (optional)
    #[arg(long, value_name = "FQDN")]
    pub output_apex: Option<String>,

    /// Strip DS records (default: true). Use --strip-ds=false to keep them.
    #[arg(long, default_value_t = true, action = clap::ArgAction::Set, value_name = "BOOL")]
    pub strip_ds: bool,

    /// Force progress bar on (even if stderr is not a TTY)
    #[arg(long, conflicts_with_all = ["no_progress", "quiet"])]
    pub progress: bool,

    /// Force progress bar off
    #[arg(long, conflicts_with_all = ["progress", "quiet"])]
    pub no_progress: bool,

    /// Alias for --no-progress
    #[arg(short, long, conflicts_with_all = ["progress", "no_progress"])]
    pub quiet: bool,
}

//! RFC1035 / BIND master-file reader ($ORIGIN, $TTL, $INCLUDE, $GENERATE).

mod parse;

pub use parse::{parse_file, parse_str, ParsedZone, Record};

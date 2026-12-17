//! Stateful master-file parser. Keeps presentation RDATA as text tokens.

use crate::error::{Error, Result};
use crate::name::{absolute_name, normalise_absolute};
use crate::rr::{self, is_dnssec_strip};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

const MAX_INCLUDE_DEPTH: usize = 16;
const MAX_TEXT: usize = 512 * 1024;

/// One RR after directive expansion; owner is absolute and lowercased.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub owner: String,
    pub ttl: u32,
    pub rtype: u16,
    pub rtype_name: String,
    /// Presentation-format RDATA (single logical line, whitespace-normalised).
    pub rdata: String,
}

/// Parsed zone plus how many DNSSEC meta RRs were dropped at parse time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedZone {
    pub records: Vec<Record>,
    /// RRSIG / NSEC / NSEC3 / NSEC3PARAM / DNSKEY / CDS / CDNSKEY count.
    pub dnssec_stripped: usize,
}

#[derive(Debug, Clone)]
struct ParseState {
    origin: String,
    dollar_ttl: Option<u32>,
    last_owner: Option<String>,
    last_ttl: Option<u32>,
    include_base: PathBuf,
}

impl ParseState {
    fn new(origin: &str, include_base: PathBuf) -> Self {
        Self {
            origin: normalise_absolute(origin),
            dollar_ttl: None,
            last_owner: None,
            last_ttl: None,
            include_base,
        }
    }
}

/// Parse a zonefile path. `default_origin` is used until the first `$ORIGIN`
/// (typically the zone apex, e.g. `example.com.`).
pub fn parse_file(path: &Path, default_origin: &str) -> Result<ParsedZone> {
    let file = File::open(path).map_err(|e| Error::parse(path, format!("open failed: {e}")))?;
    let mut reader = BufReader::new(file);
    let mut state = ParseState::new(
        default_origin,
        path.parent().unwrap_or(Path::new(".")).into(),
    );
    let mut out = Vec::new();
    let mut dnssec_stripped = 0usize;
    parse_stream(
        &mut reader,
        path,
        &mut state,
        &mut out,
        &mut dnssec_stripped,
        0,
    )?;
    Ok(ParsedZone {
        records: out,
        dnssec_stripped,
    })
}

/// Parse an in-memory zone string (for tests).
pub fn parse_str(text: &str, default_origin: &str) -> Result<ParsedZone> {
    let mut reader = BufReader::new(text.as_bytes());
    let mut state = ParseState::new(default_origin, PathBuf::from("."));
    let mut out = Vec::new();
    let mut dnssec_stripped = 0usize;
    parse_stream(
        &mut reader,
        Path::new("<memory>"),
        &mut state,
        &mut out,
        &mut dnssec_stripped,
        0,
    )?;
    Ok(ParsedZone {
        records: out,
        dnssec_stripped,
    })
}

fn parse_stream<R: Read>(
    reader: &mut BufReader<R>,
    path: &Path,
    state: &mut ParseState,
    out: &mut Vec<Record>,
    dnssec_stripped: &mut usize,
    depth: usize,
) -> Result<()> {
    let mut logical = LogicalLine::default();
    let mut buf = String::new();
    loop {
        buf.clear();
        let n = reader.read_line(&mut buf).map_err(Error::from)?;
        if n == 0 {
            if !logical.text.is_empty() {
                if logical.parens > 0 {
                    return Err(Error::parse(path, "unclosed parenthesis at EOF"));
                }
                handle_logical(path, state, &logical.text, out, dnssec_stripped, depth)?;
            }
            break;
        }
        // Strip trailing newline for append; LogicalLine handles comments.
        let line = buf.trim_end_matches(['\r', '\n']);
        logical.append(line.as_bytes())?;
        if logical.parens == 0 && !logical.text.is_empty() {
            let text = std::mem::take(&mut logical.text);
            logical = LogicalLine::default();
            handle_logical(path, state, &text, out, dnssec_stripped, depth)?;
        } else if logical.parens == 0 {
            logical = LogicalLine::default();
        }
    }
    Ok(())
}

#[derive(Default)]
struct LogicalLine {
    text: Vec<u8>,
    parens: usize,
    quoted: bool,
    escaped: bool,
    comment: bool,
}

impl LogicalLine {
    fn append(&mut self, fragment: &[u8]) -> Result<()> {
        if self.comment {
            // New physical line resets comment-only state when not in parens.
            if self.parens == 0 {
                self.comment = false;
            } else {
                return Ok(());
            }
        }
        for &b in fragment {
            let b = match b {
                _ if self.escaped => {
                    self.escaped = false;
                    b
                }
                b'\\' => {
                    self.escaped = true;
                    b
                }
                b'"' if !self.comment => {
                    self.quoted = !self.quoted;
                    b
                }
                b';' if !self.quoted && !self.comment => {
                    self.comment = true;
                    continue;
                }
                b'(' if !self.quoted && !self.comment => {
                    self.parens += 1;
                    b' '
                }
                b')' if !self.quoted && !self.comment => {
                    if self.parens == 0 {
                        return Err(Error::msg("unmatched ')'"));
                    }
                    self.parens -= 1;
                    b' '
                }
                _ if self.comment => continue,
                other => other,
            };
            self.text.push(b);
            if self.text.len() > MAX_TEXT {
                return Err(Error::msg("logical record exceeds size limit"));
            }
        }
        if self.parens > 0 && !self.comment {
            self.text.push(b' ');
        }
        // Physical newline ends a ; comment outside quotes.
        self.comment = false;
        Ok(())
    }
}

fn handle_logical(
    path: &Path,
    state: &mut ParseState,
    text: &[u8],
    out: &mut Vec<Record>,
    dnssec_stripped: &mut usize,
    depth: usize,
) -> Result<()> {
    let line =
        std::str::from_utf8(text).map_err(|_| Error::parse(path, "zonefile is not valid UTF-8"))?;
    let line = line.trim();
    if line.is_empty() {
        return Ok(());
    }
    if line.starts_with('$') {
        return directive(path, state, line, out, dnssec_stripped, depth);
    }
    parse_rr(path, state, line, out, dnssec_stripped)
}

fn directive(
    path: &Path,
    state: &mut ParseState,
    line: &str,
    out: &mut Vec<Record>,
    dnssec_stripped: &mut usize,
    depth: usize,
) -> Result<()> {
    let parts = split_ws(line);
    let dir = parts
        .first()
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_default();
    match dir.as_str() {
        "$ORIGIN" => {
            let name = parts
                .get(1)
                .ok_or_else(|| Error::parse(path, "$ORIGIN needs a name"))?;
            state.origin = absolute_name(name, &state.origin)?;
            Ok(())
        }
        "$TTL" => {
            let ttl = parts
                .get(1)
                .ok_or_else(|| Error::parse(path, "$TTL needs a value"))?;
            state.dollar_ttl = Some(parse_ttl(ttl).map_err(|e| Error::parse(path, e))?);
            Ok(())
        }
        "$INCLUDE" => {
            if depth >= MAX_INCLUDE_DEPTH {
                return Err(Error::parse(path, "$INCLUDE nesting too deep"));
            }
            let file = parts
                .get(1)
                .ok_or_else(|| Error::parse(path, "$INCLUDE needs a file"))?;
            let saved_origin = state.origin.clone();
            if let Some(org) = parts.get(2) {
                state.origin = absolute_name(org, &state.origin)?;
            }
            let include_path = if Path::new(file).is_absolute() {
                PathBuf::from(file)
            } else {
                state.include_base.join(file)
            };
            let f = File::open(&include_path)
                .map_err(|e| Error::parse(&include_path, format!("$INCLUDE open failed: {e}")))?;
            let mut reader = BufReader::new(f);
            let prev_base = state.include_base.clone();
            state.include_base = include_path
                .parent()
                .unwrap_or(Path::new("."))
                .to_path_buf();
            parse_stream(
                &mut reader,
                &include_path,
                state,
                out,
                dnssec_stripped,
                depth + 1,
            )?;
            state.include_base = prev_base;
            state.origin = saved_origin;
            Ok(())
        }
        "$GENERATE" => expand_generate(path, state, &parts[1..], out, dnssec_stripped),
        _ => Err(Error::parse(path, format!("unknown directive {dir}"))),
    }
}

fn expand_generate(
    path: &Path,
    state: &mut ParseState,
    parts: &[&str],
    out: &mut Vec<Record>,
    dnssec_stripped: &mut usize,
) -> Result<()> {
    // $GENERATE start-stop[/step] lhs [ttl] [class] type rhs
    if parts.len() < 3 {
        return Err(Error::parse(path, "$GENERATE needs range and template"));
    }
    let (start, stop, step) = parse_generate_range(parts[0]).map_err(|e| Error::parse(path, e))?;
    let template = parts[1..].join(" ");
    let mut i = start;
    while i <= stop {
        let expanded = expand_generate_template(&template, i);
        parse_rr(path, state, &expanded, out, dnssec_stripped)?;
        i = i.saturating_add(step);
        if step == 0 {
            break;
        }
    }
    Ok(())
}

fn parse_generate_range(s: &str) -> std::result::Result<(u32, u32, u32), String> {
    let (range, step) = match s.split_once('/') {
        Some((r, st)) => (r, st.parse::<u32>().map_err(|_| "bad $GENERATE step")?),
        None => (s, 1u32),
    };
    let (a, b) = range
        .split_once('-')
        .ok_or_else(|| "bad $GENERATE range".to_string())?;
    let start: u32 = a.parse().map_err(|_| "bad $GENERATE start")?;
    let stop: u32 = b.parse().map_err(|_| "bad $GENERATE stop")?;
    if stop < start {
        return Err("$GENERATE stop < start".into());
    }
    Ok((start, stop, step.max(1)))
}

fn expand_generate_template(template: &str, n: u32) -> String {
    let mut out = String::with_capacity(template.len());
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'$' {
                out.push('$');
                i += 2;
                continue;
            }
            if i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
                out.push('$');
                i += 2;
                continue;
            }
            if i + 1 < bytes.len() && bytes[i + 1] == b'{' {
                // ${offset,width,radix}
                if let Some(end) = template[i + 2..].find('}') {
                    let spec = &template[i + 2..i + 2 + end];
                    out.push_str(&format_generate_value(n, spec));
                    i += 3 + end;
                    continue;
                }
            }
            out.push_str(&n.to_string());
            i += 1;
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

fn format_generate_value(n: u32, spec: &str) -> String {
    let mut offset: i64 = 0;
    let mut width: usize = 0;
    let mut radix = 'd';
    let parts: Vec<&str> = spec.split(',').collect();
    if let Some(p0) = parts.first() {
        if !p0.is_empty() {
            offset = p0.parse().unwrap_or(0);
        }
    }
    if let Some(p1) = parts.get(1) {
        if !p1.is_empty() {
            width = p1.parse().unwrap_or(0);
        }
    }
    if let Some(p2) = parts.get(2) {
        if let Some(c) = p2.chars().next() {
            radix = c;
        }
    }
    let v = n as i64 + offset;
    let raw = match radix {
        'x' => format!("{v:x}"),
        'X' => format!("{v:X}"),
        'o' => format!("{v:o}"),
        _ => format!("{v}"),
    };
    if width > raw.len() {
        format!("{:0>width$}", raw, width = width)
    } else {
        raw
    }
}

fn parse_rr(
    path: &Path,
    state: &mut ParseState,
    line: &str,
    out: &mut Vec<Record>,
    dnssec_stripped: &mut usize,
) -> Result<()> {
    let tokens = split_ws(line);
    if tokens.is_empty() {
        return Ok(());
    }

    let mut idx = 0;
    let owner = if line.starts_with(|c: char| c.is_whitespace()) {
        state
            .last_owner
            .clone()
            .ok_or_else(|| Error::parse(path, "blank owner with no previous owner"))?
    } else {
        let name = tokens[idx];
        idx += 1;
        absolute_name(name, &state.origin)?
    };
    state.last_owner = Some(owner.clone());

    let mut ttl: Option<u32> = None;
    let mut class_seen = false;

    // Optional TTL and/or class before type.
    while idx < tokens.len() {
        let t = tokens[idx];
        let upper = t.to_ascii_uppercase();
        if upper == "IN" || upper == "CH" || upper == "HS" {
            if upper != "IN" {
                return Err(Error::parse(path, format!("unsupported class {upper}")));
            }
            class_seen = true;
            idx += 1;
            continue;
        }
        if ttl.is_none() {
            if let Ok(v) = parse_ttl(t) {
                ttl = Some(v);
                idx += 1;
                continue;
            }
        }
        break;
    }

    if idx >= tokens.len() {
        return Err(Error::parse(path, "missing RR type"));
    }
    let rtype_name = tokens[idx].to_ascii_uppercase();
    idx += 1;
    let rtype = rr::rr_type_from_str(&rtype_name)
        .ok_or_else(|| Error::parse(path, format!("unknown RR type {rtype_name}")))?;

    // Optional class after TTL (already handled) — also allow class after type? BIND allows TTL/class either order before type only.

    let ttl = ttl.or(state.dollar_ttl).or(state.last_ttl).unwrap_or(3600);
    state.last_ttl = Some(ttl);

    if is_dnssec_strip(rtype) {
        *dnssec_stripped += 1;
        return Ok(());
    }

    if idx >= tokens.len() && rtype != rr::TYPE_TXT {
        // Some types can have empty rdata? Not for our supported set.
        return Err(Error::parse(
            path,
            format!("missing RDATA for {rtype_name}"),
        ));
    }
    let rdata = tokens[idx..].join(" ");
    let _ = class_seen;

    out.push(Record {
        owner,
        ttl,
        rtype,
        rtype_name,
        rdata,
    });
    Ok(())
}

fn split_ws(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut quoted = false;
    let mut escaped = false;
    let bytes = line.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        match b {
            b'\\' => {
                escaped = true;
                if start.is_none() {
                    start = Some(i);
                }
            }
            b'"' => {
                quoted = !quoted;
                if start.is_none() {
                    start = Some(i);
                }
            }
            b if !quoted && b.is_ascii_whitespace() => {
                if let Some(s) = start.take() {
                    out.push(&line[s..i]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
    }
    if let Some(s) = start {
        out.push(&line[s..]);
    }
    out
}

fn parse_ttl(s: &str) -> std::result::Result<u32, String> {
    if s.chars().all(|c| c.is_ascii_digit()) {
        return s.parse().map_err(|_| format!("TTL out of range: {s}"));
    }
    let mut total: u64 = 0;
    let mut num: u64 = 0;
    let mut saw_digit = false;
    for c in s.chars() {
        if c.is_ascii_digit() {
            saw_digit = true;
            num = num
                .checked_mul(10)
                .and_then(|n| n.checked_add(c.to_digit(10).unwrap() as u64))
                .ok_or_else(|| format!("TTL overflow: {s}"))?;
        } else {
            if !saw_digit {
                return Err(format!("bad TTL: {s}"));
            }
            let mult = match c.to_ascii_lowercase() {
                'w' => 604_800u64,
                'd' => 86_400,
                'h' => 3_600,
                'm' => 60,
                's' => 1,
                _ => return Err(format!("bad TTL unit in {s}")),
            };
            total = total
                .checked_add(
                    num.checked_mul(mult)
                        .ok_or_else(|| format!("TTL overflow: {s}"))?,
                )
                .ok_or_else(|| format!("TTL overflow: {s}"))?;
            num = 0;
            saw_digit = false;
        }
    }
    if saw_digit {
        total = total
            .checked_add(num)
            .ok_or_else(|| format!("TTL overflow: {s}"))?;
    }
    u32::try_from(total).map_err(|_| format!("TTL out of range: {s}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_basic_origin() {
        let z = r#"
$ORIGIN example.com.
$TTL 3600
@   IN SOA ns1.example.com. hostmaster.example.com. 1 7200 3600 1209600 3600
    IN NS  ns1.example.com.
www IN A   192.0.2.1
"#;
        let parsed = parse_str(z, "example.com.").unwrap();
        assert_eq!(parsed.dnssec_stripped, 0);
        assert_eq!(parsed.records.len(), 3);
        assert_eq!(parsed.records[0].owner, "example.com.");
        assert_eq!(parsed.records[0].rtype_name, "SOA");
        assert_eq!(parsed.records[1].rtype_name, "NS");
        assert_eq!(parsed.records[2].owner, "www.example.com.");
    }

    #[test]
    fn strips_dnssec_on_parse() {
        let z = r#"
$ORIGIN example.com.
@ 3600 IN SOA ns1.example.com. hostmaster.example.com. 1 2 3 4 5
@ 3600 IN DNSKEY 256 3 13 abc
@ 3600 IN RRSIG A 13 2 3600 20200101000000 20190101000000 12345 example.com. sig=
www 3600 IN A 192.0.2.1
"#;
        let parsed = parse_str(z, "example.com.").unwrap();
        assert_eq!(parsed.dnssec_stripped, 2);
        assert_eq!(parsed.records.len(), 2);
        assert!(parsed
            .records
            .iter()
            .all(|r| r.rtype_name == "SOA" || r.rtype_name == "A"));
    }
}

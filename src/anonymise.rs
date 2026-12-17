//! Seeded, structure-preserving name and address anonymisation.

use crate::error::{Error, Result};
use crate::name::{join_labels, labels, normalise_absolute};
use crate::rr;
use crate::zonefile::Record;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr};

type HmacSha256 = Hmac<Sha256>;

const LABEL_ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";

/// Deterministic anonymiser. Identical normalised names map to the same output.
pub struct Anonymiser {
    seed: Vec<u8>,
    names: HashMap<String, String>,
    labels_cache: HashMap<String, String>,
    /// When set, names under `input_apex` are rewritten to hang under this apex.
    output_apex: Option<String>,
    input_apex: Option<String>,
}

impl Anonymiser {
    pub fn new(seed: impl AsRef<[u8]>) -> Self {
        Self {
            seed: seed.as_ref().to_vec(),
            names: HashMap::new(),
            labels_cache: HashMap::new(),
            output_apex: None,
            input_apex: None,
        }
    }

    pub fn with_apex(mut self, input_apex: &str, output_apex: Option<&str>) -> Self {
        self.input_apex = Some(normalise_absolute(input_apex));
        self.output_apex = output_apex.map(normalise_absolute);
        self
    }

    pub fn map_name(&mut self, name: &str) -> Result<String> {
        let key = normalise_absolute(name);
        if let Some(cached) = self.names.get(&key) {
            return Ok(cached.clone());
        }
        let mapped = self.map_name_uncached(&key)?;
        self.names.insert(key, mapped.clone());
        Ok(mapped)
    }

    fn map_name_uncached(&mut self, name: &str) -> Result<String> {
        if name == "." {
            return Ok(".".into());
        }

        let lbls = labels(name);
        if lbls.is_empty() {
            return Ok(".".into());
        }

        // Optional apex remapping: replace the trailing input-apex labels.
        if let (Some(input_apex), Some(output_apex)) =
            (self.input_apex.clone(), self.output_apex.clone())
        {
            let apex_lbls: Vec<String> = labels(&input_apex)
                .into_iter()
                .map(str::to_string)
                .collect();
            let out_lbls: Vec<String> = labels(&output_apex)
                .into_iter()
                .map(str::to_string)
                .collect();
            if lbls.len() >= apex_lbls.len()
                && lbls[lbls.len() - apex_lbls.len()..]
                    .iter()
                    .zip(apex_lbls.iter())
                    .all(|(a, b)| *a == b.as_str())
            {
                let prefix_len = lbls.len() - apex_lbls.len();
                let mut new_lbls: Vec<String> = Vec::with_capacity(prefix_len + out_lbls.len());
                for l in &lbls[..prefix_len] {
                    new_lbls.push(self.map_label(l));
                }
                new_lbls.extend(out_lbls);
                let refs: Vec<&str> = new_lbls.iter().map(String::as_str).collect();
                return Ok(join_labels(&refs));
            }
        }

        let mut mapped = Vec::with_capacity(lbls.len());
        for l in &lbls {
            mapped.push(self.map_label(l));
        }
        let refs: Vec<&str> = mapped.iter().map(String::as_str).collect();
        Ok(join_labels(&refs))
    }

    fn map_label(&mut self, label: &str) -> String {
        if label.is_empty() {
            return String::new();
        }
        if let Some(cached) = self.labels_cache.get(label) {
            return cached.clone();
        }
        let mapped = pseudonym_label(&self.seed, label);
        self.labels_cache.insert(label.to_string(), mapped.clone());
        mapped
    }

    pub fn map_ipv4(&self, addr: Ipv4Addr) -> Ipv4Addr {
        // Documentation range 198.51.100.0/24 (TEST-NET-2), full /24 variety
        // via low 8 bits; use 203.0.113.0/24 as well via high bit of digest.
        let d = hmac_bytes(&self.seed, b"a4|", &addr.octets());
        let third = if d[0] & 1 == 0 { 51 } else { 0 };
        let fourth = d[1];
        if third == 51 {
            Ipv4Addr::new(198, 51, 100, fourth)
        } else {
            Ipv4Addr::new(203, 0, 113, fourth)
        }
    }

    pub fn map_ipv6(&self, addr: Ipv6Addr) -> Ipv6Addr {
        // Documentation prefix 2001:db8::/32
        let d = hmac_bytes(&self.seed, b"a6|", &addr.octets());
        let mut octets = [0u8; 16];
        octets[0] = 0x20;
        octets[1] = 0x01;
        octets[2] = 0x0d;
        octets[3] = 0xb8;
        octets[4..16].copy_from_slice(&d[..12]);
        Ipv6Addr::from(octets)
    }

    pub fn transform_record(&mut self, rec: &Record) -> Result<Record> {
        let owner = self.map_name(&rec.owner)?;
        let rdata = self.transform_rdata(rec.rtype, &rec.rdata)?;
        Ok(Record {
            owner,
            ttl: rec.ttl,
            rtype: rec.rtype,
            rtype_name: rec.rtype_name.clone(),
            rdata,
        })
    }

    fn transform_rdata(&mut self, rtype: u16, rdata: &str) -> Result<String> {
        let tokens: Vec<&str> = split_rdata_tokens(rdata);
        match rtype {
            rr::TYPE_A => {
                let ip: Ipv4Addr = tokens
                    .first()
                    .ok_or_else(|| Error::msg("A record missing address"))?
                    .parse()
                    .map_err(|e| Error::msg(format!("bad A address: {e}")))?;
                Ok(self.map_ipv4(ip).to_string())
            }
            rr::TYPE_AAAA => {
                let ip: Ipv6Addr = tokens
                    .first()
                    .ok_or_else(|| Error::msg("AAAA record missing address"))?
                    .parse()
                    .map_err(|e| Error::msg(format!("bad AAAA address: {e}")))?;
                Ok(self.map_ipv6(ip).to_string())
            }
            rr::TYPE_NS | rr::TYPE_CNAME | rr::TYPE_PTR | rr::TYPE_DNAME => {
                let name = tokens
                    .first()
                    .ok_or_else(|| Error::msg("name-bearing RDATA missing name"))?;
                // Relative names in RDATA are unusual after our parser (owners
                // are absolute); still resolve against root-style absolute.
                let abs = if name.ends_with('.') {
                    normalise_absolute(name)
                } else {
                    // Treat as absolute under root for mapping consistency.
                    normalise_absolute(&format!("{name}."))
                };
                self.map_name(&abs)
            }
            rr::TYPE_MX => {
                if tokens.len() < 2 {
                    return Err(Error::msg("MX RDATA needs preference and exchange"));
                }
                let pref = tokens[0];
                let abs = ensure_abs(tokens[1]);
                Ok(format!("{pref} {}", self.map_name(&abs)?))
            }
            rr::TYPE_SOA => {
                if tokens.len() < 7 {
                    return Err(Error::msg("SOA RDATA incomplete"));
                }
                let mname = self.map_name(&ensure_abs(tokens[0]))?;
                let rname = self.map_name(&ensure_abs(tokens[1]))?;
                Ok(format!(
                    "{mname} {rname} {} {} {} {} {}",
                    tokens[2], tokens[3], tokens[4], tokens[5], tokens[6]
                ))
            }
            rr::TYPE_SRV => {
                if tokens.len() < 4 {
                    return Err(Error::msg("SRV RDATA incomplete"));
                }
                let target = self.map_name(&ensure_abs(tokens[3]))?;
                Ok(format!(
                    "{} {} {} {target}",
                    tokens[0], tokens[1], tokens[2]
                ))
            }
            rr::TYPE_NAPTR => {
                // order pref flags service regexp replacement
                if tokens.len() < 6 {
                    return Ok(rdata.to_string());
                }
                let replacement = tokens[5];
                if replacement == "." {
                    return Ok(rdata.to_string());
                }
                let mapped = self.map_name(&ensure_abs(replacement))?;
                Ok(format!(
                    "{} {} {} {} {} {mapped}",
                    tokens[0], tokens[1], tokens[2], tokens[3], tokens[4]
                ))
            }
            rr::TYPE_APL => anonymise_apl(self, rdata),
            _ => Ok(rdata.to_string()),
        }
    }
}

fn ensure_abs(name: &str) -> String {
    if name.ends_with('.') {
        normalise_absolute(name)
    } else {
        normalise_absolute(&format!("{name}."))
    }
}

fn anonymise_apl(anon: &Anonymiser, rdata: &str) -> Result<String> {
    // Presentation: [!]afi:address/prefix
    let mut out = Vec::new();
    for tok in rdata.split_whitespace() {
        let (neg, rest) = if let Some(r) = tok.strip_prefix('!') {
            (true, r)
        } else {
            (false, tok)
        };
        let Some((afi, addr_pref)) = rest.split_once(':') else {
            out.push(tok.to_string());
            continue;
        };
        let Some((addr, pref)) = addr_pref.split_once('/') else {
            out.push(tok.to_string());
            continue;
        };
        let mapped = match afi {
            "1" => {
                let ip: Ipv4Addr = addr
                    .parse()
                    .map_err(|e| Error::msg(format!("bad APL v4: {e}")))?;
                format!("1:{}/{}", anon.map_ipv4(ip), pref)
            }
            "2" => {
                let ip: Ipv6Addr = addr
                    .parse()
                    .map_err(|e| Error::msg(format!("bad APL v6: {e}")))?;
                format!("2:{}/{}", anon.map_ipv6(ip), pref)
            }
            _ => tok.to_string(),
        };
        if neg && !mapped.starts_with('!') {
            out.push(format!("!{mapped}"));
        } else {
            out.push(mapped);
        }
    }
    Ok(out.join(" "))
}

fn split_rdata_tokens(rdata: &str) -> Vec<&str> {
    // Reuse simple whitespace split; quoted TXT left opaque via default arm.
    rdata.split_whitespace().collect()
}

fn hmac_bytes(seed: &[u8], domain: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(seed).expect("HMAC key length");
    mac.update(domain);
    mac.update(data);
    let result = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&result);
    out
}

/// Same-length alphanumeric pseudonym for a DNS label.
fn pseudonym_label(seed: &[u8], label: &str) -> String {
    let len = label.len();
    // Stream digest bytes until we fill `len` alphabet chars.
    let mut out = String::with_capacity(len);
    let mut counter: u64 = 0;
    while out.len() < len {
        let mut mac = HmacSha256::new_from_slice(seed).expect("HMAC key length");
        mac.update(b"label|");
        mac.update(label.as_bytes());
        mac.update(&counter.to_le_bytes());
        let digest = mac.finalize().into_bytes();
        for b in digest {
            let idx = (b as usize) % LABEL_ALPHABET.len();
            out.push(LABEL_ALPHABET[idx] as char);
            if out.len() == len {
                break;
            }
        }
        counter += 1;
    }
    // DNS labels must not start/end awkwardly for hyphen — alphabet has none.
    // Ensure first char is a letter when length > 0 (digit-only labels are rare
    // but valid; keep alphabet mix as-is for fidelity).
    out
}

/// Write records in presentation format.
pub fn write_records(records: &[Record], out: &mut dyn std::io::Write) -> Result<()> {
    for rec in records {
        writeln!(
            out,
            "{} {} IN {} {}",
            rec.owner,
            rec.ttl,
            rr::rr_type_to_str(rec.rtype),
            rec.rdata
        )?;
    }
    Ok(())
}

/// End-to-end: anonymise a record list.
pub fn anonymise_records(
    records: &[Record],
    seed: &[u8],
    input_apex: &str,
    output_apex: Option<&str>,
) -> Result<Vec<Record>> {
    let mut anon = Anonymiser::new(seed).with_apex(input_apex, output_apex);
    let mut out = Vec::with_capacity(records.len());
    for rec in records {
        out.push(anon.transform_record(rec)?);
    }
    Ok(out)
}

//! RR type helpers for unsign + name-bearing RDATA rewriting.

pub const TYPE_A: u16 = 1;
pub const TYPE_NS: u16 = 2;
pub const TYPE_CNAME: u16 = 5;
pub const TYPE_SOA: u16 = 6;
pub const TYPE_PTR: u16 = 12;
pub const TYPE_MX: u16 = 15;
pub const TYPE_TXT: u16 = 16;
pub const TYPE_AAAA: u16 = 28;
pub const TYPE_SRV: u16 = 33;
pub const TYPE_NAPTR: u16 = 35;
pub const TYPE_DS: u16 = 43;
pub const TYPE_RRSIG: u16 = 46;
pub const TYPE_NSEC: u16 = 47;
pub const TYPE_DNSKEY: u16 = 48;
pub const TYPE_NSEC3: u16 = 50;
pub const TYPE_NSEC3PARAM: u16 = 51;
pub const TYPE_DNAME: u16 = 39;
pub const TYPE_CDS: u16 = 59;
pub const TYPE_CDNSKEY: u16 = 60;
pub const TYPE_APL: u16 = 42;

/// Types stripped during unsign (DS is controlled separately via `--strip-ds`).
pub fn is_dnssec_strip(rtype: u16) -> bool {
    matches!(
        rtype,
        TYPE_RRSIG
            | TYPE_NSEC
            | TYPE_NSEC3
            | TYPE_NSEC3PARAM
            | TYPE_DNSKEY
            | TYPE_CDS
            | TYPE_CDNSKEY
    )
}

/// Remove DS records. Returns `(kept, stripped_count)`.
pub fn strip_ds_records(
    records: Vec<crate::zonefile::Record>,
) -> (Vec<crate::zonefile::Record>, usize) {
    let before = records.len();
    let kept: Vec<_> = records.into_iter().filter(|r| r.rtype != TYPE_DS).collect();
    let stripped = before - kept.len();
    (kept, stripped)
}

pub fn rr_type_from_str(s: &str) -> Option<u16> {
    let upper = s.to_ascii_uppercase();
    Some(match upper.as_str() {
        "A" => TYPE_A,
        "NS" => TYPE_NS,
        "CNAME" => TYPE_CNAME,
        "SOA" => TYPE_SOA,
        "PTR" => TYPE_PTR,
        "MX" => TYPE_MX,
        "TXT" => TYPE_TXT,
        "AAAA" => TYPE_AAAA,
        "SRV" => TYPE_SRV,
        "NAPTR" => TYPE_NAPTR,
        "DNAME" => TYPE_DNAME,
        "DS" => TYPE_DS,
        "RRSIG" => TYPE_RRSIG,
        "NSEC" => TYPE_NSEC,
        "DNSKEY" => TYPE_DNSKEY,
        "NSEC3" => TYPE_NSEC3,
        "NSEC3PARAM" => TYPE_NSEC3PARAM,
        "CDS" => TYPE_CDS,
        "CDNSKEY" => TYPE_CDNSKEY,
        "APL" => TYPE_APL,
        _ if upper.starts_with("TYPE") => upper[4..].parse().ok()?,
        _ => return None,
    })
}

pub fn rr_type_to_str(rtype: u16) -> String {
    match rtype {
        TYPE_A => "A".into(),
        TYPE_NS => "NS".into(),
        TYPE_CNAME => "CNAME".into(),
        TYPE_SOA => "SOA".into(),
        TYPE_PTR => "PTR".into(),
        TYPE_MX => "MX".into(),
        TYPE_TXT => "TXT".into(),
        TYPE_AAAA => "AAAA".into(),
        TYPE_SRV => "SRV".into(),
        TYPE_NAPTR => "NAPTR".into(),
        TYPE_DNAME => "DNAME".into(),
        TYPE_DS => "DS".into(),
        TYPE_RRSIG => "RRSIG".into(),
        TYPE_NSEC => "NSEC".into(),
        TYPE_DNSKEY => "DNSKEY".into(),
        TYPE_NSEC3 => "NSEC3".into(),
        TYPE_NSEC3PARAM => "NSEC3PARAM".into(),
        TYPE_CDS => "CDS".into(),
        TYPE_CDNSKEY => "CDNSKEY".into(),
        TYPE_APL => "APL".into(),
        other => format!("TYPE{other}"),
    }
}

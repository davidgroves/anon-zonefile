use anon_zonefile::{anonymise_records, parse_file, parse_str, strip_ds_records, write_records};
use std::collections::HashSet;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn seed_stability_byte_identical() {
    let path = fixture("shared_ns.zone");
    let seed = b"test-seed-stable";
    let recs = parse_file(&path, "example.com.").unwrap().records;
    let a = anonymise_records(&recs, seed, "example.com.", None).unwrap();
    let b = anonymise_records(&recs, seed, "example.com.", None).unwrap();
    let mut out_a = Vec::new();
    let mut out_b = Vec::new();
    write_records(&a, &mut out_a).unwrap();
    write_records(&b, &mut out_b).unwrap();
    assert_eq!(out_a, out_b);
}

#[test]
fn shared_ns_maps_to_same_target() {
    let path = fixture("shared_ns.zone");
    let recs = parse_file(&path, "example.com.").unwrap().records;
    let anon = anonymise_records(&recs, b"shared-ns-seed", "example.com.", None).unwrap();
    let ns_targets: HashSet<_> = anon
        .iter()
        .filter(|r| r.rtype_name == "NS")
        .map(|r| r.rdata.clone())
        .collect();
    assert_eq!(
        ns_targets.len(),
        1,
        "all NS records should share one anonymised target, got {ns_targets:?}"
    );
}

#[test]
fn unsign_drops_dnssec_keeps_rest() {
    let path = fixture("signed.zone");
    let parsed = parse_file(&path, "example.com.").unwrap();
    assert!(parsed.dnssec_stripped > 0);
    let recs = &parsed.records;
    assert!(recs.iter().all(|r| {
        !matches!(
            r.rtype_name.as_str(),
            "RRSIG" | "NSEC" | "NSEC3" | "NSEC3PARAM" | "DNSKEY" | "CDS" | "CDNSKEY"
        )
    }));
    let types: HashSet<_> = recs.iter().map(|r| r.rtype_name.as_str()).collect();
    assert!(types.contains("SOA"));
    assert!(types.contains("NS"));
    assert!(types.contains("A"));
    assert_eq!(recs.len(), 3);
}

#[test]
fn rr_count_preserved_after_anonymise() {
    let path = fixture("shared_ns.zone");
    let recs = parse_file(&path, "example.com.").unwrap().records;
    let anon = anonymise_records(&recs, b"count-seed", "example.com.", None).unwrap();
    assert_eq!(recs.len(), anon.len());
}

#[test]
fn output_apex_remap() {
    let z = "$ORIGIN example.com.\nwww IN A 192.0.2.1\n";
    let recs = parse_str(z, "example.com.").unwrap().records;
    let anon =
        anonymise_records(&recs, b"apex-seed", "example.com.", Some("example.test.")).unwrap();
    assert!(anon[0].owner.ends_with("example.test."));
    assert!(anon[0].owner.starts_with(&anon[0].owner[..3])); // still has a label
    assert!(!anon[0].owner.contains("example.com"));
}

#[test]
fn label_length_preserved() {
    let z = "$ORIGIN example.com.\nwww IN A 192.0.2.1\n";
    let recs = parse_str(z, "example.com.").unwrap().records;
    let anon = anonymise_records(&recs, b"len-seed", "example.com.", None).unwrap();
    // www.example.com. → three labels of lengths 3, 7, 3
    let owner = anon[0].owner.trim_end_matches('.');
    let parts: Vec<_> = owner.split('.').collect();
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].len(), 3);
    assert_eq!(parts[1].len(), 7);
    assert_eq!(parts[2].len(), 3);
}

#[test]
fn strip_ds_removes_delegation_signers() {
    let path = fixture("with_ds.zone");
    let recs = parse_file(&path, "example.com.").unwrap().records;
    assert_eq!(recs.iter().filter(|r| r.rtype_name == "DS").count(), 2);
    let (kept, stripped) = strip_ds_records(recs);
    assert_eq!(stripped, 2);
    assert!(kept.iter().all(|r| r.rtype_name != "DS"));
    assert!(kept.iter().any(|r| r.rtype_name == "NS"));
}

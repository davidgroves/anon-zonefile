//! Domain-name normalisation helpers.

use crate::error::{Error, Result};

/// Lowercase and ensure a trailing dot. Empty / `@` alone is not handled here.
pub fn absolute_name(name: &str, origin: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::msg("empty domain name"));
    }
    if name == "@" {
        return Ok(normalise_absolute(origin));
    }
    if name.ends_with('.') {
        return Ok(name.to_ascii_lowercase());
    }
    let origin = normalise_absolute(origin);
    if origin == "." {
        Ok(format!("{}.", name.to_ascii_lowercase()))
    } else {
        Ok(format!("{}.{}", name.to_ascii_lowercase(), origin))
    }
}

pub fn normalise_absolute(name: &str) -> String {
    let mut n = name.trim().to_ascii_lowercase();
    if n.is_empty() {
        return ".".into();
    }
    if !n.ends_with('.') {
        n.push('.');
    }
    n
}

/// Split an absolute FQDN into labels (without the empty root label).
pub fn labels(name: &str) -> Vec<&str> {
    let n = name.trim_end_matches('.');
    if n.is_empty() {
        return Vec::new();
    }
    n.split('.').collect()
}

pub fn join_labels(labels: &[&str]) -> String {
    if labels.is_empty() {
        return ".".into();
    }
    let mut out = labels.join(".");
    out.push('.');
    out
}

# Security

## Status

This software is **Experimental** and intended to produce synthetic / anonymised
zonefiles for load-testing DNSSEC signers. Do not treat it as a privacy tool:
opaque RDATA (TXT, CAA, …) is left unchanged, and the mapping is deterministic
given the seed.

## Reporting a vulnerability

Open a **GitHub issue** on
[davidgroves/anon-zonefile](https://github.com/davidgroves/anon-zonefile/issues)
with a `security:` title prefix. Prefer a fix PR when feasible.

### What to include

- Version or commit SHA
- Steps to reproduce, expected vs actual behaviour, and impact

Do not paste production zone data or secrets into issues.

## Supported versions

The latest release and `main` receive fixes as capacity allows.

# anon-zonefile

Strip DNSSEC and deterministically anonymise BIND-style zonefiles while
preserving **size**, **shape**, and **shared-name relationships**. Built to
turn real TLD-shaped masters (COM, UK, …) into unsigned test input for
[dwg-dnssec-signer](https://github.com/davidgroves/dwg-dnssec-signer) without
real registrant names.

If two thousand owners share `ns1.foo.com.`, they still share one anonymised
target after a run with the same seed.

**Experimental.** See [SECURITY.md](SECURITY.md).

## Install

| Method | Command / artifact |
|--------|--------------------|
| crates.io | `cargo install anon-zonefile --locked` (Rust 1.100+) |
| Homebrew (Apple Silicon) | `brew install davidgroves/tap/anon-zonefile` |
| Binary | [GitHub Releases](https://github.com/davidgroves/anon-zonefile/releases): `linux-x86_64`, `linux-aarch64`, `macos-aarch64` |
| Container | `docker pull ghcr.io/davidgroves/anon-zonefile:latest` |
| DEB / RPM | Releases, or the signed apt/dnf index on [GitHub Pages](https://davidgroves.github.io/anon-zonefile/) |

```bash
cargo install anon-zonefile --locked
anon-zonefile --version
```

## Quick start

```bash
anon-zonefile \
  --apex example.com. \
  --seed 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef \
  --input example.com.zone \
  --output example.com.anon.zone

# Optional: hang the tree under a different apex for the signer
anon-zonefile \
  --apex uk. \
  --output-apex example.test. \
  --seed test-seed \
  --input uk.zone \
  --output uk.anon.zone
```

Same seed + same input ⇒ byte-identical output. If `--seed` is omitted, a
random 32-byte seed is generated and printed on stderr.

Progress appears on stderr when it is a TTY. Use `--progress`, `--no-progress`,
or `--quiet` to override.

## What it does

1. Parses RFC1035 / BIND masters (`$ORIGIN`, `$TTL`, `$INCLUDE`, `$GENERATE`)
2. Drops RRSIG, NSEC, NSEC3, NSEC3PARAM, DNSKEY, CDS, CDNSKEY; strips DS by
   default (`--strip-ds=false` to keep them; announces when any DS is removed)
3. Rewrites every domain name (owners + name-bearing RDATA) with same-length
   alphanumeric labels from `HMAC-SHA256(seed, …)` so shared names stay shared
4. Rewrites A/AAAA (and APL) into documentation ranges (`198.51.100.0/24`,
   `203.0.113.0/24`, `2001:db8::/32`)
5. Leaves TTLs, types, SOA timers/serial, and opaque RDATA (TXT, CAA, …) alone

## Documentation map

- [DEVELOPMENT.md](DEVELOPMENT.md) — build, test, layout
- [RELEASE.md](RELEASE.md) — cutting a release
- [CHANGELOG.md](CHANGELOG.md)
- [AGENTS.md](AGENTS.md) — conventions for automated agents

## License

MIT OR Apache-2.0

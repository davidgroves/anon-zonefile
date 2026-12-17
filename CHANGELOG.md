# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2026-12-17

### Added

- Homebrew tap support (`davidgroves/tap/anon-zonefile`) via `homebrew-tap.yml`
- `--strip-ds` (default true); announces how many DS records were removed
- One-line stderr notice when other DNSSEC material (RRSIG/NSEC/DNSKEY/…) is stripped

### Fixed

- Release workflow now dispatches `pages-repo.yml` and `homebrew-tap.yml` after
  `gh release create` (`GITHUB_TOKEN` does not cascade `release` events)

## [0.1.0] - 2026-12-17

### Added

- Initial CLI: parse BIND-style masters, strip DNSSEC, seeded anonymisation
- Release artifacts: crates.io, GHCR, binary tarballs, DEB/RPM, Pages apt/dnf index

[Unreleased]: https://github.com/davidgroves/anon-zonefile/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/davidgroves/anon-zonefile/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/davidgroves/anon-zonefile/releases/tag/v0.1.0

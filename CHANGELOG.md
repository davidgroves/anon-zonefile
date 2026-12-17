# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Homebrew tap support (`davidgroves/tap/anon-zonefile`) via `homebrew-tap.yml`

### Fixed

- Release workflow now dispatches `pages-repo.yml` after `gh release create`
  (`GITHUB_TOKEN` does not cascade `release` events to other workflows)

[Unreleased]: https://github.com/davidgroves/anon-zonefile/compare/v0.1.0...HEAD

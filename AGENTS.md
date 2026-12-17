# Agent notes

## Defaults

- Only commit when the user asks.
- No force-push; do not skip hooks.
- Keep diffs focused; no unsolicited markdown docs.
- Pre-1.0: do not cut `v1.0.0` unless asked.

## How to cut a release

1. Version bump in `Cargo.toml` + `CHANGELOG.md` in one commit.
2. Tree clean; `Cargo.toml` version matches intended tag without `v`.
3. `git tag vX.Y.Z && git push origin vX.Y.Z`.
4. Watch `Release` workflow; Pages package repo refreshes on `release: published`.

## Where to change what

| Concern | Location |
|---------|----------|
| CLI flags | `src/cli.rs` |
| Parse / directives | `src/zonefile/parse.rs` |
| Anonymisation | `src/anonymise.rs` |
| DNSSEC strip list | `src/rr.rs` (`is_dnssec_strip`) |
| Progress | `src/progress.rs` |
| Deb/RPM assets | `Cargo.toml` `[package.metadata.*]`, `scripts/build_packages.sh` |
| Release CI | `.github/workflows/release.yml` |
| Homebrew tap (macOS aarch64) | `davidgroves/homebrew-tap`; bump via `scripts/update_homebrew_formula.sh` / `.github/workflows/homebrew-tap.yml`; setup `scripts/setup_homebrew_tap.sh` |

## Out of scope

- mdBook / operator book
- systemd units
- Depending on `dwg-dnssec-signer` as a library

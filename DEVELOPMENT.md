# Development

## Build

```bash
cargo build --locked
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo fmt --all -- --check
```

Pre-commit (optional): `pre-commit install` (see `.pre-commit-config.yaml`).

`--version` comes from `build.rs` (`ANON_ZONEFILE_VERSION` env, else git tag /
short SHA).

## Layout

| Path | Role |
|------|------|
| `src/zonefile/` | Master-file parser |
| `src/anonymise.rs` | Seeded name/IP map + writer |
| `src/cli.rs` | Clap definition (shared with man/completions) |
| `src/progress.rs` | TTY / flag progress mode |
| `examples/generate_pkg_assets.rs` | Man pages + shell completions |
| `scripts/` | Package build, smoke install, Pages apt/dnf index |
| `.github/workflows/` | CI, release, Pages package repo |

## Local package smoke

```bash
./scripts/build_packages.sh deb trixie   # inside a Debian container
./scripts/smoke_package_install.sh deb debian:trixie dist/*.deb v0.1.0
```

## Homebrew tap

```bash
./scripts/setup_homebrew_tap.sh              # create/seed tap + HOMEBREW_TAP_TOKEN
./scripts/setup_homebrew_tap.sh --force-secret  # rotate token
./scripts/update_homebrew_formula.sh v0.1.0  # dry-run → tmp/homebrew-formula/
gh workflow run homebrew-tap.yml -f tag=v0.1.0
```

Shares [`davidgroves/homebrew-tap`](https://github.com/davidgroves/homebrew-tap)
with `dwg-dnssec-signer`. Release CI dispatches the bump after each tag.

## Cutting a release

See [RELEASE.md](RELEASE.md).

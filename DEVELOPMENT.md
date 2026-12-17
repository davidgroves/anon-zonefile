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

## Cutting a release

See [RELEASE.md](RELEASE.md).

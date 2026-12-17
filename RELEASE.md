# Release

## Track A (CI)

Every push / PR runs `.github/workflows/ci.yml` (fmt, clippy, tests).

## Track B (tagged release)

1. Bump `version` in `Cargo.toml` and update `CHANGELOG.md`.
2. Commit on `main`.
3. Tag and push: `git tag v0.1.0 && git push origin v0.1.0`.
4. `.github/workflows/release.yml` publishes:
   - crates.io (Trusted Publishing OIDC)
   - Linux/macOS binary tarballs
   - GHCR multi-arch image
   - DEB (trixie/sid) and RPM (el9/el10) for amd64/arm64
   - GitHub Release assets
5. The release job dispatches `.github/workflows/pages-repo.yml` (apt/dnf
   indexes) and `.github/workflows/homebrew-tap.yml` (macOS formula bump).
   (`on: release` alone is not enough: Releases created with `GITHUB_TOKEN` do
   not trigger other workflows.)

`Cargo.toml` version must equal the tag without the leading `v`.

## One-time setup

1. **crates.io:** publish `0.1.0` once (manual token or first Trusted Publishing
   after the crate exists), then run workflow `Setup Trusted Publishing` with
   secret `CARGO_REGISTRY_TOKEN` (scope `trusted-publishing`).
2. **Package repo GPG:** `./scripts/setup_pkg_repo_gpg.sh` (needs `gh` auth).
   Stores `PKG_REPO_GPG_PRIVATE_KEY` and enables Pages (`build_type: workflow`).
3. Repo **Settings → Pages → Source = GitHub Actions**.
4. **Homebrew tap:** `./scripts/setup_homebrew_tap.sh` (needs `gh` auth).
   Seeds `Formula/anon-zonefile.rb` on [`davidgroves/homebrew-tap`](https://github.com/davidgroves/homebrew-tap)
   and sets `HOMEBREW_TAP_TOKEN` (PAT with `contents: write` on the tap).

#!/usr/bin/env bash
# Build .deb or .rpm for the current host OS (run inside the target distro
# container). Outputs into dist/.
#
# Usage:
#   ./scripts/build_packages.sh deb trixie|sid
#   ./scripts/build_packages.sh rpm el9|el10
#
# Env:
#   ANON_ZONEFILE_VERSION  — e.g. v0.1.0 (default: from Cargo.toml / git)
#   CARGO_HOME / RUSTUP_HOME   — optional cache mounts
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

KIND="${1:?usage: $0 deb|rpm <distro-tag>}"
DISTRO="${2:?usage: $0 deb|rpm <distro-tag>}"

version_from_cargo() {
  sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1
}

if [[ -z "${ANON_ZONEFILE_VERSION:-}" ]]; then
  ver="$(version_from_cargo)"
  export ANON_ZONEFILE_VERSION="v${ver}"
fi
PKG_VER="${ANON_ZONEFILE_VERSION#v}"

install_build_deps_deb() {
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -qq
  apt-get install -y --no-install-recommends \
    build-essential ca-certificates curl cmake pkg-config git \
    xz-utils
}

install_build_deps_rpm() {
  dnf -y install \
    gcc gcc-c++ make cmake pkgconfig git ca-certificates \
    rpm-build
  if ! command -v curl >/dev/null 2>&1; then
    dnf -y install curl --allowerasing
  fi
}

ensure_rust() {
  if ! command -v rustc >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --default-toolchain 1.100 --profile minimal
  fi
  # shellcheck disable=SC1091
  source "${CARGO_HOME:-$HOME/.cargo}/env"
  rustup default 1.100
  rustc --version
}

install_packagers() {
  case "$KIND" in
    deb)
      cargo install cargo-deb --locked
      ;;
    rpm)
      cargo install cargo-generate-rpm --locked
      ;;
  esac
}

mkdir -p dist

case "$KIND" in
  deb)
    if [[ -f /etc/debian_version ]]; then
      install_build_deps_deb
    fi
    ;;
  rpm)
    if [[ -f /etc/redhat-release ]] || [[ -f /etc/almalinux-release ]]; then
      install_build_deps_rpm
    fi
    ;;
  *)
    echo "unknown kind: $KIND" >&2
    exit 1
    ;;
esac

ensure_rust
install_packagers

if [[ -z "${CARGO_TARGET_DIR:-}" ]]; then
  if [[ -d /cache ]] && [[ -w /cache ]]; then
    CARGO_TARGET_DIR=/cache/cargo-target
  else
    CARGO_TARGET_DIR="$ROOT/target"
  fi
fi
export CARGO_TARGET_DIR
mkdir -p "$CARGO_TARGET_DIR"

cargo build --release --locked --bin anon-zonefile

cargo run --locked --example generate_pkg_assets -- target/pkg-assets

mkdir -p target/pkg-staging
cp -f "$CARGO_TARGET_DIR/release/anon-zonefile" target/pkg-staging/anon-zonefile
chmod 755 target/pkg-staging/anon-zonefile

case "$KIND" in
  deb)
    case "$DISTRO" in
      trixie|sid) ;;
      *)
        echo "deb distro must be trixie or sid, got $DISTRO" >&2
        exit 1
        ;;
    esac
    mkdir -p target/debian
    cat > target/debian/changelog <<EOF
anon-zonefile (${PKG_VER}-1~${DISTRO}) ${DISTRO}; urgency=medium

  * Release ${ANON_ZONEFILE_VERSION}

 -- dwg <noreply@users.noreply.github.com>  $(date -Ru)
EOF
    cargo deb --locked --no-build --deb-revision "1~${DISTRO}" \
      --output "dist/"
    ls -la dist/*.deb
    ;;
  rpm)
    case "$DISTRO" in
      el9|el10) ;;
      *)
        echo "rpm distro must be el9 or el10, got $DISTRO" >&2
        exit 1
        ;;
    esac
    cargo generate-rpm \
      --set-metadata "release = \"1.${DISTRO}\"" \
      --output dist/
    ls -la dist/*.rpm
    ;;
esac

echo "OK: packages in dist/ for ${KIND}/${DISTRO} (${ANON_ZONEFILE_VERSION})"

#!/usr/bin/env bash
# Rewrite Formula/anon-zonefile.rb for a release tag (macOS aarch64 tarball).
#
# Usage:
#   ./scripts/update_homebrew_formula.sh [v]X.Y.Z
#   ./scripts/update_homebrew_formula.sh [v]X.Y.Z --push
#
# Env:
#   GITHUB_REPOSITORY     — product owner/repo (default: davidgroves/anon-zonefile)
#   HOMEBREW_TAP_REPO     — tap owner/repo (default: <owner>/homebrew-tap)
#   HOMEBREW_TAP_DIR      — existing tap checkout (skip clone)
#   HOMEBREW_TAP_TOKEN    — required with --push (contents:write on the tap)
#   GH_TOKEN / GITHUB_TOKEN — used to download the release asset when set
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PUSH=0
TAG_RAW=""

usage() {
  sed -n '2,14p' "$0"
  exit 2
}

for arg in "$@"; do
  case "$arg" in
    --push) PUSH=1 ;;
    -h|--help) usage ;;
    -*)
      echo "unknown arg: $arg" >&2
      usage
      ;;
    *)
      if [[ -n "$TAG_RAW" ]]; then
        echo "unexpected arg: $arg" >&2
        usage
      fi
      TAG_RAW="$arg"
      ;;
  esac
done

need() { command -v "$1" >/dev/null 2>&1 || { echo "missing tool: $1" >&2; exit 1; }; }
need curl
need sha256sum
need git
need python3

PRODUCT_REPO="${GITHUB_REPOSITORY:-davidgroves/anon-zonefile}"
OWNER="${PRODUCT_REPO%%/*}"
TAP_REPO="${HOMEBREW_TAP_REPO:-${OWNER}/homebrew-tap}"
ASSET="anon-zonefile-macos-aarch64.tar.gz"

if [[ -z "$TAG_RAW" ]]; then
  if command -v gh >/dev/null 2>&1; then
    TAG_RAW="$(gh release view --repo "$PRODUCT_REPO" --json tagName -q .tagName)"
  else
    echo "tag required when gh is unavailable" >&2
    exit 1
  fi
fi

TAG="$TAG_RAW"
[[ "$TAG" == v* ]] || TAG="v${TAG}"
VER="${TAG#v}"
URL="https://github.com/${PRODUCT_REPO}/releases/download/${TAG}/${ASSET}"

WORKDIR="$(mktemp -d)"
cleanup() { rm -rf "$WORKDIR"; }
trap cleanup EXIT

TARBALL="${WORKDIR}/${ASSET}"
echo "Downloading ${URL}"
auth_header=()
TOKEN="${HOMEBREW_TAP_TOKEN:-${GH_TOKEN:-${GITHUB_TOKEN:-}}}"
if [[ -n "${TOKEN}" ]]; then
  auth_header=(-H "Authorization: Bearer ${TOKEN}" -H "Accept: application/octet-stream")
fi
HTTP_CODE="$(curl -fsSL "${auth_header[@]}" -w '%{http_code}' -o "$TARBALL" "$URL" || true)"
if [[ ! -s "$TARBALL" ]]; then
  echo "::error::failed to download ${URL} (http=${HTTP_CODE:-?}) — is the macOS aarch64 asset on the Release?" >&2
  exit 1
fi

SHA256="$(sha256sum "$TARBALL" | awk '{print $1}')"
[[ ${#SHA256} -eq 64 ]] || { echo "bad sha256: ${SHA256}" >&2; exit 1; }
echo "sha256: ${SHA256}"

if [[ -n "${HOMEBREW_TAP_DIR:-}" ]]; then
  TAP_DIR="$(cd "$HOMEBREW_TAP_DIR" && pwd)"
elif [[ "$PUSH" -eq 1 ]]; then
  if [[ -z "${HOMEBREW_TAP_TOKEN:-}" ]]; then
    echo "::error::HOMEBREW_TAP_TOKEN is required with --push (contents:write on ${TAP_REPO})" >&2
    exit 1
  fi
  TAP_DIR="${WORKDIR}/tap"
  CLONE_URL="https://x-access-token:${HOMEBREW_TAP_TOKEN}@github.com/${TAP_REPO}.git"
  echo "Cloning ${TAP_REPO}"
  if ! git clone --depth 1 "$CLONE_URL" "$TAP_DIR" 2>"${WORKDIR}/clone.err"; then
    cat "${WORKDIR}/clone.err" >&2
    echo "::error::could not clone ${TAP_REPO} — create the public tap repo and seed Formula/ first" >&2
    exit 1
  fi
else
  TAP_DIR="${ROOT}/tmp/homebrew-formula"
fi

FORMULA_DIR="${TAP_DIR}/Formula"
FORMULA="${FORMULA_DIR}/anon-zonefile.rb"
mkdir -p "$FORMULA_DIR"

# Always regenerate so CI and local bumps stay identical.
# license any_of: — brew audit rejects "MIT OR Apache-2.0" as a single string.
# Omit explicit `version` — brew audit flags it as redundant with the /vX.Y.Z/
# path segment in GitHub Release URLs.
python3 - "$FORMULA" "$URL" "$SHA256" <<'PY'
import pathlib, sys
path, url, sha256 = sys.argv[1:4]
text = f'''class AnonZonefile < Formula
  desc "Strip DNSSEC and deterministically anonymise BIND-style zonefiles"
  homepage "https://github.com/davidgroves/anon-zonefile"
  url "{url}"
  sha256 "{sha256}"
  license any_of: ["MIT", "Apache-2.0"]

  depends_on arch: :arm64

  def install
    bin.install "anon-zonefile"
  end

  test do
    assert_match version.to_s, shell_output("#{{bin}}/anon-zonefile --version")
  end
end
'''
pathlib.Path(path).write_text(text, encoding="utf-8")
print(f"wrote {path}")
PY

if [[ "$PUSH" -ne 1 ]]; then
  echo "Dry run complete (no --push). Formula at ${FORMULA}"
  exit 0
fi

git -C "$TAP_DIR" config user.name "anon-zonefile-release"
git -C "$TAP_DIR" config user.email "41898282+github-actions[bot]@users.noreply.github.com"
git -C "$TAP_DIR" add Formula/anon-zonefile.rb
if git -C "$TAP_DIR" diff --cached --quiet; then
  echo "Formula already at ${VER}; nothing to commit"
  exit 0
fi
git -C "$TAP_DIR" commit -m "anon-zonefile ${VER}"
git -C "$TAP_DIR" push origin HEAD:main
echo "Pushed ${TAP_REPO} @ anon-zonefile ${VER}"

#!/usr/bin/env bash
# One-time Homebrew tap bootstrap for anon-zonefile.
#
# Usage:
#   ./scripts/setup_homebrew_tap.sh
#   ./scripts/setup_homebrew_tap.sh --force-secret   # overwrite HOMEBREW_TAP_TOKEN
#
# Uses (or creates) <owner>/homebrew-tap, seeds Formula/anon-zonefile.rb via
# update_homebrew_formula.sh, and sets HOMEBREW_TAP_TOKEN on the product repo
# from the current `gh` auth token (prefer a fine-grained PAT scoped to the
# tap when rotating). Shares the tap with dwg-dnssec-signer when both exist.
#
# Requires: gh (authenticated), git, curl, sha256sum, python3
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FORCE_SECRET=0
for arg in "$@"; do
  case "$arg" in
    --force-secret) FORCE_SECRET=1 ;;
    -h|--help)
      sed -n '2,16p' "$0"
      exit 0
      ;;
    *)
      echo "unknown arg: $arg" >&2
      exit 2
      ;;
  esac
done

need() { command -v "$1" >/dev/null 2>&1 || { echo "missing: $1" >&2; exit 1; }; }
need gh
need git

PRODUCT_REPO="$(gh repo view --json nameWithOwner -q .nameWithOwner)"
OWNER="${PRODUCT_REPO%%/*}"
TAP_REPO="${OWNER}/homebrew-tap"

echo "Product: ${PRODUCT_REPO}"
echo "Tap:     ${TAP_REPO}"

if gh repo view "$TAP_REPO" >/dev/null 2>&1; then
  echo "Tap repo already exists."
else
  echo "Creating public ${TAP_REPO}…"
  gh repo create "$TAP_REPO" --public \
    --description "Homebrew tap for davidgroves CLI tools (formulas bumped by release CI)" \
    --clone=false
fi

WORKDIR="$(mktemp -d)"
cleanup() { rm -rf "$WORKDIR"; }
trap cleanup EXIT

CLONE_URL="https://github.com/${TAP_REPO}.git"
gh auth setup-git >/dev/null 2>&1 || true
git clone --depth 1 "$CLONE_URL" "${WORKDIR}/tap" 2>/dev/null \
  || {
    mkdir -p "${WORKDIR}/tap"
    git -C "${WORKDIR}/tap" init -b main
    git -C "${WORKDIR}/tap" remote add origin "$CLONE_URL"
  }

mkdir -p "${WORKDIR}/tap/Formula"
README="${WORKDIR}/tap/README.md"
if [[ ! -f "$README" ]]; then
  cat >"$README" <<EOF
# homebrew-tap

Homebrew tap for [\`anon-zonefile\`](https://github.com/${PRODUCT_REPO})
(and other \`davidgroves\` CLIs).

## Install (Apple Silicon)

\`\`\`bash
brew install ${OWNER}/tap/anon-zonefile
\`\`\`

The formula is rewritten automatically on each product Release by
[\`homebrew-tap.yml\`](https://github.com/${PRODUCT_REPO}/blob/main/.github/workflows/homebrew-tap.yml)
in the product repository. Do not hand-edit \`sha256\` / \`version\` here unless
CI is broken — re-run that workflow instead.
EOF
elif ! grep -q 'anon-zonefile' "$README"; then
  cat >>"$README" <<EOF

## anon-zonefile

\`\`\`bash
brew install ${OWNER}/tap/anon-zonefile
\`\`\`

Formula bumped by [\`anon-zonefile\` \`homebrew-tap.yml\`](https://github.com/${PRODUCT_REPO}/blob/main/.github/workflows/homebrew-tap.yml).
EOF
fi

export HOMEBREW_TAP_DIR="${WORKDIR}/tap"
export GITHUB_REPOSITORY="$PRODUCT_REPO"
chmod +x "${ROOT}/scripts/update_homebrew_formula.sh"
"${ROOT}/scripts/update_homebrew_formula.sh"

git -C "${WORKDIR}/tap" add Formula/anon-zonefile.rb README.md
if git -C "${WORKDIR}/tap" diff --cached --quiet 2>/dev/null \
  && git -C "${WORKDIR}/tap" rev-parse HEAD >/dev/null 2>&1; then
  echo "Tap already seeded; no commit."
else
  git -C "${WORKDIR}/tap" config user.name "anon-zonefile-release"
  git -C "${WORKDIR}/tap" config user.email "41898282+github-actions[bot]@users.noreply.github.com"
  git -C "${WORKDIR}/tap" add -A
  if ! git -C "${WORKDIR}/tap" diff --cached --quiet; then
    git -C "${WORKDIR}/tap" commit -m "Seed anon-zonefile formula"
  fi
  git -C "${WORKDIR}/tap" push -u origin HEAD:main
  echo "Pushed seed to ${TAP_REPO}"
fi

SECRET_EXISTS=0
if gh secret list --repo "$PRODUCT_REPO" | awk '{print $1}' | grep -qx 'HOMEBREW_TAP_TOKEN'; then
  SECRET_EXISTS=1
fi

if [[ "$SECRET_EXISTS" -eq 1 && "$FORCE_SECRET" -ne 1 ]]; then
  echo "Secret HOMEBREW_TAP_TOKEN already exists on ${PRODUCT_REPO}."
  echo "Re-run with --force-secret to overwrite from the current gh token."
else
  echo "Setting HOMEBREW_TAP_TOKEN on ${PRODUCT_REPO} from \`gh auth token\`…"
  echo "Prefer a fine-grained PAT with contents:write only on ${TAP_REPO} when rotating."
  gh auth token | gh secret set HOMEBREW_TAP_TOKEN --repo "$PRODUCT_REPO"
  echo "HOMEBREW_TAP_TOKEN set."
fi

echo
echo "Done. Optional smoke:"
echo "  gh workflow run homebrew-tap.yml --repo ${PRODUCT_REPO}"
echo "  brew install ${OWNER}/tap/anon-zonefile"

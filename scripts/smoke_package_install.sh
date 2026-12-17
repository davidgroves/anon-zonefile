#!/usr/bin/env bash
# Install a built .deb or .rpm in a fresh container and sanity-check contents.
#
# Usage:
#   ./scripts/smoke_package_install.sh deb <image> <path-to.deb> <version-tag>
#   ./scripts/smoke_package_install.sh rpm <image> <path-to.rpm> <version-tag>
set -euo pipefail

KIND="${1:?}"
IMAGE="${2:?}"
PKG="${3:?}"
TAG="${4:?}"
PKG_ABS="$(cd "$(dirname "$PKG")" && pwd)/$(basename "$PKG")"
if [[ "$KIND" == "deb" ]]; then
  MOUNT_DEST=/tmp/pkg.deb
else
  MOUNT_DEST=/tmp/pkg.rpm
fi

docker run --rm \
  -v "$PKG_ABS:${MOUNT_DEST}:ro" \
  -e "EXPECT_TAG=$TAG" \
  -e "KIND=$KIND" \
  -e "MOUNT_DEST=$MOUNT_DEST" \
  "$IMAGE" \
  bash -lc '
set -euo pipefail
if [[ "$KIND" == "deb" ]]; then
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -qq
  apt-get install -y --no-install-recommends ca-certificates
  apt-get install -y "$MOUNT_DEST"
else
  dnf -y install "$MOUNT_DEST"
fi

command -v anon-zonefile
out="$(anon-zonefile --version)"
echo "$out"
grep -F "$EXPECT_TAG" <<<"$out"

man_ok() {
  local n="$1"
  [[ -f "/usr/share/man/man1/${n}.1" || -f "/usr/share/man/man1/${n}.1.gz" ]]
}
man_ok anon-zonefile
echo "smoke OK"
'

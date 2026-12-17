# Multi-arch Linux image for release CI: copy a prebuilt glibc binary into
# distroless/cc (Debian 13 / trixie). Expect artifacts/{amd64,arm64}/anon-zonefile
# next to this file (see .github/workflows/release.yml).
#
# Local from-source builds: use Dockerfile.source instead.
#
# Debian 13 is required: GitHub Actions ubuntu-latest/24.04 builds need
# glibc ≥ 2.38/2.39, which debian12 distroless does not provide.

FROM gcr.io/distroless/cc-debian13:nonroot

ARG TARGETARCH
COPY --chown=nonroot:nonroot \
  artifacts/${TARGETARCH}/anon-zonefile \
  /usr/local/bin/

USER nonroot:nonroot
ENTRYPOINT ["/usr/local/bin/anon-zonefile"]

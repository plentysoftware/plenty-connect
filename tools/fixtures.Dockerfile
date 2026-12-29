# syntax=docker/dockerfile:1
# The family apps' test server (0.36.0): the Rust server built with its black-box fixtures (`plenty-connect
# test-server`, /__test/...), the same code as the release it is built from. Only the family apps' Household and
# Restore checks use it (test/blackbox/start-node.mjs copies /app/plenty-connect out of it and runs it on the
# runner). It is never a household's image: the release image (Dockerfile.rust) is built without the fixtures, and this
# one has nothing else in it (no web page, no Node, no health check), and the test switch refuses to run in a
# container anyway. release.yml pushes it as :fixtures and :fixtures-<version>, from a version tag only
# (tools/fixtures-tag-guard.sh).
# the same Rust image and pin as Dockerfile.rust (pins.yml says when there's newer)
ARG RUST_IMAGE=rust:1.100.1-alpine@sha256:68c96a48cf7f805dc474b7f73379b03b79753d9894bf35d2fbdfa5c59b06e8b0

FROM ${RUST_IMAGE} AS build
RUN apk add --no-cache build-base perl
WORKDIR /src/server
COPY server/Cargo.toml server/Cargo.lock ./
COPY server/src ./src
COPY server/tests ./tests
# default features: test-fixtures on
RUN cargo build --release --locked && strip target/release/plenty-connect

FROM scratch
LABEL org.opencontainers.image.title="Plenty Connect test server (the family apps' checks only, never a household's)" \
      org.opencontainers.image.licenses="GPL-3.0-or-later" \
      org.opencontainers.image.source="https://github.com/plentysoftware/plenty-connect"
COPY --from=build /src/server/target/release/plenty-connect /app/plenty-connect
CMD ["/app/plenty-connect", "test-server"]

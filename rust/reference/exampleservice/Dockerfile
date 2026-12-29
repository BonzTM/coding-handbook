# Multi-stage build. Contract: rust/operations/deployment.md
#
# Plain layers work with every builder. If local rebuilds are too slow and you
# use BuildKit, add cache mounts for /usr/local/cargo/registry and /src/target.

FROM rust:1.101.0-slim-trixie@sha256:80ef3a39857119e38e07dec5b547e64e0834a0454a94786fd3b4addf82d18f97 AS build
WORKDIR /src
COPY . .
ARG COMMIT=unknown
ENV BUILD_COMMIT=${COMMIT}
RUN cargo build --locked --release --package exampleservice

# glibc and CA certificates, with no shell or package manager.
FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
ARG VERSION=dev
ARG COMMIT=unknown
LABEL org.opencontainers.image.source="https://github.com/example/exampleservice" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${COMMIT}"
COPY --from=build /src/target/release/exampleservice /exampleservice
# Numeric, because Kubernetes cannot verify a name against runAsNonRoot.
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/exampleservice"]

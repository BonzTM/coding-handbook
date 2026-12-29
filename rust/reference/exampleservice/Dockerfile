# Multi-stage build. Contract: rust/operations/deployment.md
#
# Plain layers work with every builder. If local rebuilds are too slow and you
# use BuildKit, add cache mounts for /usr/local/cargo/registry and /src/target.

FROM rust:1.101.0-slim-trixie AS build
WORKDIR /src
COPY . .
ARG COMMIT=unknown
ENV BUILD_COMMIT=${COMMIT}
RUN cargo build --locked --release --package exampleservice

# glibc and CA certificates, with no shell or package manager.
FROM gcr.io/distroless/cc-debian13:nonroot
ARG VERSION=dev
ARG COMMIT=unknown
LABEL org.opencontainers.image.source="https://github.com/org/repo" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${COMMIT}"
COPY --from=build /src/target/release/exampleservice /exampleservice
# Numeric, because Kubernetes cannot verify a name against runAsNonRoot.
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/exampleservice"]

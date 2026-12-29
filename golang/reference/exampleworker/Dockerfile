# Multi-stage build for a handbook Go worker. Contract: golang/operations/deployment.md
# Destination: Dockerfile (repo root).

# ---- build stage ----------------------------------------------------------
# Keep the tag equal to the `go` line in go.mod. Dependabot moves the tag and digest.
FROM golang:1.27.5@sha256:3e9fdd830830e9c6005d172aefd8a14aa1fd193c9975c6cb244b7810173f6d1a AS build

WORKDIR /src

# Cache dependency layers independently of source changes.
COPY go.mod go.sum ./
RUN go mod download

# Now the source.
COPY . .

# Version metadata stamped into internal/buildinfo. Override at build time:
#   docker build --build-arg VERSION=v1.2.3 --build-arg COMMIT=$(git rev-parse HEAD) ...
ARG VERSION=dev
ARG COMMIT=unknown
ARG APP=exampleworker

# Static binary (CGO_ENABLED=0) so the runtime image can be distroless static.
# -trimpath strips local paths (release builds only); -s -w drop the symbol table.
RUN CGO_ENABLED=0 GOOS=linux go build \
      -trimpath \
      -ldflags="-s -w \
        -X github.com/example/exampleworker/internal/buildinfo.Name=${APP} \
        -X github.com/example/exampleworker/internal/buildinfo.Version=${VERSION} \
        -X github.com/example/exampleworker/internal/buildinfo.Commit=${COMMIT}" \
      -o /out/app ./cmd/${APP}

# ---- runtime stage --------------------------------------------------------
# Distroless static + nonroot: CA certs, tzdata, and a nonroot user; no shell, no libc.
# Alternative is scratch (see deployment.md) — distroless is the default.
FROM gcr.io/distroless/static-debian13:nonroot@sha256:8ce6dd87e9823c5b48dcfb2c8604714ccb351ce59607327bcc4957448da279b5

# OCI labels tie the image back to source and the release tag. Override via --build-arg.
#   --build-arg CREATED=$(date -u +%Y-%m-%dT%H:%M:%SZ)
ARG VERSION=dev
ARG COMMIT=unknown
ARG CREATED=
LABEL org.opencontainers.image.source="https://github.com/example/exampleworker" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${COMMIT}" \
      org.opencontainers.image.created="${CREATED}"

# Copy only the binary.
COPY --from=build /out/app /app

# nonroot user (UID 65532) is provided by the base image.
USER nonroot:nonroot

# Documentation only; does not publish the port. The worker exposes a small HTTP
# sidecar (/livez, /readyz, /metrics) for probes and scraping.
EXPOSE 8080

# Binary is PID 1 and handles SIGTERM itself (graceful drain). Exec form — no shell.
ENTRYPOINT ["/app"]

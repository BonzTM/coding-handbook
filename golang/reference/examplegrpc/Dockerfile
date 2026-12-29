# Production image. This file is identical in every project.
# Contract: <HANDBOOK_URL>/operations/deployment.md

# Keep this tag equal to the `go` line in go.mod. Dependabot moves tag and digest.
FROM golang:1.27.5@sha256:3e9fdd830830e9c6005d172aefd8a14aa1fd193c9975c6cb244b7810173f6d1a AS build
WORKDIR /src

# A change in the source does not invalidate the module layer.
COPY go.mod go.sum ./
RUN go mod download
COPY . .

# APP is necessary only when cmd/ holds more than one command.
ARG APP=
ARG VERSION=dev
ARG COMMIT=unknown
RUN CGO_ENABLED=0 go build -trimpath \
      -ldflags="-s -w -X main.version=${VERSION} -X main.commit=${COMMIT}" \
      -o /out/app "./cmd/${APP:-$(ls cmd)}"

# Static binary, CA certificates and time zones. No shell and no package manager.
FROM gcr.io/distroless/static-debian13:nonroot@sha256:8ce6dd87e9823c5b48dcfb2c8604714ccb351ce59607327bcc4957448da279b5

ARG VERSION=dev
ARG COMMIT=unknown
ARG SOURCE=
LABEL org.opencontainers.image.source="${SOURCE}" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${COMMIT}"

COPY --from=build /out/app /app
USER 65532:65532
ENTRYPOINT ["/app"]

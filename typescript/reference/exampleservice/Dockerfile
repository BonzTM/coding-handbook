# syntax=docker/dockerfile:1
# Run the gate before the build. The gate contacts the advisory service, so an
# image build that repeats it could fail for an old commit during a rollback.
FROM node:26.15.1-trixie-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e AS base
WORKDIR /app
COPY package.json package-lock.json .npmrc ./

FROM base AS build
RUN npm ci
COPY . .
RUN npm run build

FROM base AS production-dependencies
RUN npm ci --omit=dev

FROM node:26.15.1-trixie-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e AS runtime
ARG VERSION=0.0.0-dev
ARG COMMIT=unknown
ARG CREATED
LABEL org.opencontainers.image.source="https://github.com/BonzTM/coding-handbook" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${COMMIT}" \
      org.opencontainers.image.created="${CREATED}"
ENV NODE_ENV=production \
    APP_VERSION=${VERSION} \
    HTTP_HOST=0.0.0.0 \
    HTTP_PORT=8080
# The service never runs npm. The scan would report the defects of its packages.
RUN rm -rf /usr/local/lib/node_modules /usr/local/bin/npm /usr/local/bin/npx
WORKDIR /app
COPY --from=production-dependencies /app/node_modules ./node_modules
COPY --from=build /app/dist ./dist
COPY migrations ./migrations
COPY package.json migrate.mjs ./
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["node", "dist/main.js"]

# Builds and runs the service. Contract: csharp/operations/deployment.md

FROM mcr.microsoft.com/dotnet/sdk:11.0.101-resolute@sha256:d50f6bd1a60bcc7a16eb0ea542e5663a7ddba5308a35f106c53e5c4465873831 AS build
WORKDIR /src

# Restore first, so that a source change does not repeat it. .editorconfig holds
# the analyzer severities, and the build fails without it.
COPY *.slnx global.json nuget.config Directory.Build.props Directory.Packages.props .editorconfig ./
COPY src/Orders.Grpc.Api/Orders.Grpc.Api.csproj src/Orders.Grpc.Api/packages.lock.json src/Orders.Grpc.Api/
COPY src/Orders.Grpc.Core/Orders.Grpc.Core.csproj src/Orders.Grpc.Core/packages.lock.json src/Orders.Grpc.Core/
RUN dotnet restore src/Orders.Grpc.Api/Orders.Grpc.Api.csproj --locked-mode

COPY api/ api/
COPY src/ src/

# VERSION has no "v", because an assembly version cannot have one.
ARG VERSION=0.0.0-dev
ARG COMMIT=unknown
RUN dotnet publish src/Orders.Grpc.Api/Orders.Grpc.Api.csproj \
      --configuration Release \
      --no-restore \
      --output /app/publish \
      -p:Version="${VERSION}" \
      -p:SourceRevisionId="${COMMIT}"

# The chiseled image has no shell and no package manager, and it runs as the
# non-root user 1654. The -extra variant has ICU and time zones.
FROM mcr.microsoft.com/dotnet/aspnet:11.0.1-resolute-chiseled-extra@sha256:62902a8f21a98ade71a906ba685357939da9c385528ca7b36a3708f04e676e7f
ARG VERSION=0.0.0-dev
ARG COMMIT=unknown
ARG SOURCE=
LABEL org.opencontainers.image.source="${SOURCE}" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${COMMIT}"
WORKDIR /app
COPY --from=build /app/publish .
# gRPC, then the probes. The host reads both ports from its configuration.
EXPOSE 9090 8080
ENTRYPOINT ["dotnet", "Orders.Grpc.Api.dll"]

# Builds and runs the service. Contract: csharp/operations/deployment.md

FROM mcr.microsoft.com/dotnet/sdk:11.0.101-resolute@sha256:d50f6bd1a60bcc7a16eb0ea542e5663a7ddba5308a35f106c53e5c4465873831 AS build
WORKDIR /src

# Restore first, so that a source change does not repeat it. .editorconfig holds
# the analyzer severities, and the build fails without it.
COPY *.slnx global.json nuget.config Directory.Build.props Directory.Packages.props .editorconfig ./
COPY src/Orders.Worker/Orders.Worker.csproj src/Orders.Worker/packages.lock.json src/Orders.Worker/
COPY src/Orders.Worker.Core/Orders.Worker.Core.csproj src/Orders.Worker.Core/packages.lock.json src/Orders.Worker.Core/
COPY src/Orders.Worker.Infrastructure/Orders.Worker.Infrastructure.csproj src/Orders.Worker.Infrastructure/packages.lock.json src/Orders.Worker.Infrastructure/
RUN dotnet restore src/Orders.Worker/Orders.Worker.csproj --locked-mode

COPY src/ src/

# VERSION has no "v", because an assembly version cannot have one.
ARG VERSION=0.0.0-dev
ARG COMMIT=unknown
RUN dotnet publish src/Orders.Worker/Orders.Worker.csproj \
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
EXPOSE 8080
ENTRYPOINT ["dotnet", "Orders.Worker.dll"]

# syntax=docker/dockerfile:1
# Build context: app/amd64 and app/arm64, each with the content of the driver archive for that
# architecture. See build.sh and README.md.
#
# Nothing runs in the target platform, so an image for another architecture needs no emulation.

# Only an empty directory is taken from this stage.
FROM --platform=$BUILDPLATFORM debian:bookworm-slim@sha256:88200866dfff7ea7f5cbcb6ec7c8a701889efe6fe859fe64d6990e4b07ea4171 AS files
RUN mkdir /config

# Debian 12 without a shell and a package manager: the C library the driver is built with, and the
# certificate authorities. Raise it together with the image of the build (ADR 0004).
FROM gcr.io/distroless/cc-debian12@sha256:e5d81ddde149641e2a9ba55be4545bc125c67de07508b03ba4c22e6eb0ded5aa
ARG TARGETARCH

EXPOSE 8000
EXPOSE 9443

ENV UC_CONFIG_HOME=/config

# A new volume at /config takes the owner of this directory.
COPY --from=files --chown=10000:0 /config /config

# for static configuration without driver setup flow:
#ENV UC_HASS_URL=ws://hassio.local:8123/api/websocket
#ENV UC_HASS_TOKEN=OVERRIDE_WITH_YOUR_LONG_LIVED_ACCESS_TOKEN

WORKDIR /app

COPY ./app/$TARGETARCH /app

USER 10000

VOLUME /config

CMD ["/app/uc-intg-hass"]

# Labels, see: https://github.com/opencontainers/image-spec/blob/master/annotations.md
ARG BUILD_DATE
ARG VERSION
ARG REVISION
LABEL org.opencontainers.image.created=$BUILD_DATE
LABEL org.opencontainers.image.authors="markus.z@unfoldedcircle.com"
LABEL org.opencontainers.image.url="https://hub.docker.com/r/unfoldedcircle/integration-hass"
LABEL org.opencontainers.image.version=$VERSION
LABEL org.opencontainers.image.revision=$REVISION
LABEL org.opencontainers.image.vendor="Unfolded Circle"
LABEL org.opencontainers.image.title="Unfolded Circle Home Assistant integration"
LABEL org.opencontainers.image.description="Remote Two integration for Home Assistant written in Rust"

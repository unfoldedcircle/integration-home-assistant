# Container Image for Home-Assistant Integration

The provided [Dockerfile](Dockerfile) creates a Linux container for the Home Assistant integration, for amd64 and arm64.

The information on this page are for building a container image yourself on a Linux host.  
To get the latest image from us, you can simply pull it from Dockerhub:

```bash
docker pull docker.io/unfoldedcircle/integration-hass
```

## Build

Just run the provided `build.sh` script. It needs Docker, and no Rust toolchain: the driver is built in the Debian 12
image of the Rust toolchain, for the architecture of your computer. Then the container image is created.

The image holds the content of the driver archive in `/app`. Its base has the C library of Debian 12 and the certificate
authorities, but no shell: `docker exec` cannot be used to look into a container. Use `docker logs` and `docker cp`.

## Run

To run the Home Assistant integration you need the Home Assistant server API URL and a long-lived access token.

They can either be provided by the user in the driver setup flow, or set with the environment variables `UC_HASS_URL` and `UC_HASS_TOKEN`.

By default, the integration tries to connect to <ws://homeassistant.local:8123/api/websocket>.

Provide configuration with the driver setup flow and store user configuration in a volume:
```bash
docker run --rm --name uc-intg-hass \
  -p 8000:8000 \
  integration-hass:latest
```

The configuration will be saved in the `$UC_CONFIG_HOME` directory, which is by default a volume. This can also be
bind-mounted to the host (directory needs to be writeable for user_id 10000):
```bash
docker run --rm --name uc-intg-hass \
  -p 8000:8000 \
  -v $YOUR_HOST_CONFIG_DIRECTORY:/config \
  integration-hass:latest
```

The Home Assistant server configuration can also be set with environment variables:
```bash
docker run --rm --name uc-intg-hass \
  -e UC_HASS_URL=$YOUR_HOME_ASSISTANT_URL \
  -e UC_HASS_TOKEN=$YOUR_LONG_LIVED_ACCESS_TOKEN \
  -p 8000:8000 \
  integration-hass:latest
```

See [environment variables](../README.md#configuration) for all settings.

The integration is advertised with mDNS. This doesn't reach the local network from a container with its own network: use
`--network host`, or add the integration to the Remote with the address `ws://$YOUR_HOST:8000`.

## FAQ

- Where do I get the long-lived access token from?
  - A long-lived access token must be created in the Home Assistant user profile (your name, bottom left).
- Why is this in a subdirectory?
  - To reduce the build context. After building debug & release versions the full project can easily reach multiple
    gigabytes instead of just a few megabytes for the release binary.

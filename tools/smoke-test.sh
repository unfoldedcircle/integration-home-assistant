#!/bin/sh
# Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
# SPDX-License-Identifier: MPL-2.0
#
# Starts a container image of the driver as it is run, and checks that it runs as user 10000, accepts
# a connection, can write to a new volume at /config, has no shell, and ends on SIGTERM.
#
# Usage: tools/smoke-test.sh <image> <version of the driver>
set -eu

image=${1:?image}
version=${2:?version}
name=uc-intg-hass-smoke-$$

fail() {
    echo "$1" >&2
    docker logs "$name" >&2 || true
    exit 1
}
trap 'docker rm -f -v "$name" >/dev/null 2>&1 || true' EXIT

docker run -d --name "$name" -p 127.0.0.1::8000 "$image" /app/uc-intg-hass -c configuration.yaml >/dev/null
address=$(docker port "$name" 8000/tcp | head -n 1)
status=
for _ in 1 2 3 4 5 6 7 8 9 10; do
    sleep 1
    # 101: the driver accepts a WebSocket connection.
    status=$(curl -s -o /dev/null --max-time 1 -w '%{http_code}' -H 'Connection: Upgrade' \
        -H 'Upgrade: websocket' -H 'Sec-WebSocket-Version: 13' \
        -H 'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==' "http://$address/ws" || true)
    [ "$status" != 101 ] || break
done
[ "$status" = 101 ] || fail "the driver does not accept a connection: $status"

docker logs "$name" 2>&1 | sed 's/\x1b\[[0-9;]*m//g' | grep "Home Assistant driver started" |
    grep "driver_id=\"hass\"" | grep -q "version=\"$version\"" || fail "no start line for hass $version"
docker logs "$name" 2>&1 | grep -q "the option -c has no effect" || fail "no warning about the option -c"
[ "$(docker inspect -f '{{.Config.User}}' "$name")" = 10000 ] || fail "not run as user 10000"
# The owner of the volume, read without a shell in the image.
owner=$(docker cp "$name":/config - | tar -tvn | head -n 1 | awk '{print $2}')
[ "${owner%%/*}" = 10000 ] || fail "/config belongs to $owner"
if docker exec "$name" sh -c true 2>/dev/null; then fail "the image has a shell"; fi

docker stop -t 10 "$name" >/dev/null
code=$(docker inspect -f '{{.State.ExitCode}}' "$name")
[ "$code" = 0 ] || fail "exit code $code after SIGTERM"
echo "$image: ok"

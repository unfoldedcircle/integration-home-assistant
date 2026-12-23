#!/bin/bash
# Builds the container image for the architecture of this computer.

set -o errexit
set -o pipefail

if [ "$(uname)" == "Darwin" ]; then
  echo "This build script is only for Linux"
  exit 1
fi

cd "$(dirname "$0")/.."

case "$(uname -m)" in
  x86_64) arch=amd64 target=Linux-x64 ;;
  aarch64) arch=arm64 target=Linux-arm64 ;;
  *) echo "Unsupported architecture: $(uname -m)"; exit 1 ;;
esac

exe=$(tools/build-release.sh)
archive=$(tools/package.sh "$exe" "$target" dist)
rm -rf docker/app
mkdir -p "docker/app/$arch"
tar -xzf "$archive" -C "docker/app/$arch"

docker build \
  --build-arg BUILD_DATE="$(date -u +"%Y-%m-%dT%H:%M:%SZ")" \
  --build-arg VERSION="$(sed -n 's/^VERSION=//p' "docker/app/$arch/version.txt")" \
  --build-arg REVISION="$(git log -1 --format="%H")" \
  -t integration-hass docker

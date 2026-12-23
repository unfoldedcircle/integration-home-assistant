#!/bin/sh
# Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
# SPDX-License-Identifier: MPL-2.0
#
# Packs the archive of the driver for one target. Name and content are those of the releases before
# the move to the Rust integration SDK, because other builds rely on them:
#   uc-intg-hass-<version>-<target>.tar.gz with uc-intg-hass, configuration.yaml and version.txt
#
# Usage: tools/package.sh <executable> <target> [output directory]   (default: dist)
#   <target>: UCR2 for the Remote, Linux-x64, or Linux-arm64 for the container image only
# The version is the one of `git describe`, with its `v`.
set -eu

exe=${1:?executable of the driver}
target=${2:?name of the target}
out=${3:-dist}

case "$target" in
    UCR2) toolchain=aarch64-unknown-linux-gnu ;;
    Linux-x64 | Linux-arm64) toolchain= ;;
    *)
        echo "unknown target: $target" >&2
        exit 1
        ;;
esac

version=$(git describe --match "v[0-9]*" --tags HEAD --always)
archive="uc-intg-hass-$version-$target.tar.gz"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
chmod 755 "$stage"

install -m 755 "$exe" "$stage/uc-intg-hass"
# The driver does not read it; it stays in the archive until the cutover.
install -m 644 crates/legacy/configuration.yaml "$stage/configuration.yaml"
{
    echo "VERSION=$version"
    echo "TIMESTAMP=$(date -u +"%Y%m%d_%H%M%S")"
    [ -z "$toolchain" ] || echo "TOOLCHAIN=$toolchain"
} > "$stage/version.txt"
chmod 644 "$stage/version.txt"

mkdir -p "$out"
tar -czf "$out/$archive" -C "$stage" .

# Read the archive back: what counts is what is in it.
content=$(tar -tzf "$out/$archive" | sort | tr '\n' ' ')
if [ "$content" != "./ ./configuration.yaml ./uc-intg-hass ./version.txt " ]; then
    echo "unexpected content of $archive: $content" >&2
    exit 1
fi
echo "$out/$archive"

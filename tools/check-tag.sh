#!/bin/sh
# Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
# SPDX-License-Identifier: MPL-2.0
#
# Checks the tag of a release: it is `v` and the version in the manifest of the driver, and until the
# cutover a pre-release.
#
# Usage: tools/check-tag.sh <tag>
set -eu

tag=${1:?tag}
manifest=crates/intg-hass/Cargo.toml
version=$(sed -n '/^\[package\]/,/^\[dep/s/^version = "\(.*\)"$/\1/p' "$manifest")

if [ -z "$version" ] || [ "$tag" != "v$version" ]; then
    echo "The tag $tag is not the version of $manifest: v$version" >&2
    exit 1
fi
if ! printf '%s\n' "$tag" | grep -Eqx 'v[0-9]+\.[0-9]+\.[0-9]+-(alpha|beta|rc)\.[0-9]+'; then
    echo "The tag $tag is not a pre-release (-alpha.N, -beta.N, -rc.N)" >&2
    exit 1
fi

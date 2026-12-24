#!/bin/sh
# Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
# SPDX-License-Identifier: MPL-2.0
#
# Builds the release executable of the driver for the architecture of this computer in the Debian 12
# image of the pinned Rust toolchain (ADR 0004), and checks it. Needs Docker.
#
# Usage: tools/build-release.sh [target-cpu]   (cortex-a55 for the Remote; default: none)
# The executable is target/release-<target-cpu or generic>/release/intg-hass, printed to stdout.
set -eu

cpu=${1:-}
# Every executable advertises itself on the network, but not the one for the Remote.
features=--features=mdns
[ "$cpu" != cortex-a55 ] || features=
# Debian 12; must have the version of rust-toolchain.toml.
image=rust:1.98.1-bookworm@sha256:93ce27a88655056a51dbdd8f5f2d7ddc071c7b0070fb288a37b5a285fc83971e
# The C library of Debian 12 is newer, but nothing of it may be needed: raise this only with the
# C library of the Remote in mind.
max_glibc=2.34

channel=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)
case "$image" in
    "rust:$channel-bookworm@"*) ;;
    *)
        echo "$image does not have the toolchain $channel of rust-toolchain.toml" >&2
        exit 1
        ;;
esac

dir=target/release-${cpu:-generic}
mkdir -p "$dir"
# Cleaned first: cargo does not see that a new commit changes the version of an earlier build.
# As the user of this directory: git refuses the repository of another user, and the version would
# silently be the one of a build without git.
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD":/src -w /src \
    -e CARGO_HOME="/src/$dir/cargo" -e CARGO_TARGET_DIR="/src/$dir" -e CARGO_TERM_COLOR \
    -e RUSTUP_TOOLCHAIN="$channel" -e RUSTFLAGS="${cpu:+-C target-cpu=$cpu}" \
    -e FEATURES="$features" \
    "$image" sh -c 'cargo clean --release -p intg-hass && cargo build --locked --release -p intg-hass $FEATURES' >&2
exe=$dir/release/intg-hass

glibc=$(objdump -T "$exe" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -n 1)
newest=$(printf '%s\nGLIBC_%s\n' "$glibc" "$max_glibc" | sort -V | tail -n 1)
if [ -z "$glibc" ] || [ "$newest" != "GLIBC_$max_glibc" ]; then
    echo "$exe needs ${glibc:-an unknown C library}, more than $max_glibc" >&2
    exit 1
fi

# The version of the archive has a `v`, the one of the executable has not.
expected=$(git describe --match "v[0-9]*" --tags HEAD --always | sed 's/^v//')
[ -z "$(git diff-index --name-only HEAD --)" ] || expected="$expected-dirty"
version=$("$exe" --version)
if [ "$version" != "uc-intg-hass $expected" ]; then
    echo "the version of $exe is '$version', expected $expected" >&2
    exit 1
fi
echo "$version, needs $glibc" >&2
echo "$exe"

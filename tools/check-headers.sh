#!/bin/sh
# Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
# SPDX-License-Identifier: MPL-2.0
#
# Checks that every Rust source file under crates/ carries the MPL-2.0 header that CONTRIBUTING.md
# prescribes. Prints each file without it and fails if there is one. crates/legacy is left out: it is
# the driver of today, moved as it is.
#
# Usage: tools/check-headers.sh [directory ...]   (default: crates)
set -eu

if [ "$#" -eq 0 ]; then
    set -- crates
fi
missing=0
# Assigned first, so that an error of find ends the script.
files=$(find "$@" -path crates/legacy -prune -o -name '*.rs' -type f -print)
for file in $files; do
    if ! head -n 5 "$file" | grep -q '^// SPDX-License-Identifier: MPL-2.0$' ||
        ! head -n 5 "$file" | grep -q '^// Copyright '; then
        echo "missing MPL-2.0 header: $file"
        missing=1
    fi
done
if [ "$missing" -ne 0 ]; then
    echo "Add the header from CONTRIBUTING.md to the files above." >&2
    exit 1
fi

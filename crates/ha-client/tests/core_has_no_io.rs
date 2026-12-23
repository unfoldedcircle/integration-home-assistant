// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The core does no input or output and reads no clock (ADR 0005): the time is given to it, by the
//! one place in the Tokio layer that reads it.
//!
//! The check covers a source file up to its first `#[cfg(test)]`. Tests may read the clock to get
//! a time to start from: keep them after that line, or in a file with the name `tests.rs`.

use std::fs;
use std::path::Path;

/// What reads a clock.
const CLOCK: [&str; 6] = [
    "Instant::now",
    "elapsed(",
    "SystemTime",
    "UNIX_EPOCH",
    "now_utc",
    "now_local",
];

/// What else the core must not use.
const OUTSIDE: [&str; 9] = [
    "rand::",
    "tokio",
    "ucr_ws_client",
    "std::net",
    "std::fs",
    "std::io",
    "std::thread",
    "std::process",
    "std::env",
];

/// The lines of code in a source file that are neither a comment nor for tests.
fn code(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let numbered = (1..).zip(text.lines().map(str::trim_start));
    numbered
        .take_while(|(_, line)| !line.starts_with("#[cfg(test)]"))
        .filter(|(_, line)| !line.starts_with("//"))
}

fn offences(dir: &Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("the directory exists") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            offences(&path, found);
        } else if path.file_name().is_some_and(|name| name != "tests.rs") {
            let text = fs::read_to_string(&path).expect("readable");
            for (number, line) in code(&text) {
                let words = CLOCK.iter().chain(&OUTSIDE);
                for word in words.filter(|word| line.contains(**word)) {
                    found.push(format!("{}:{number}: {word}", path.display()));
                }
            }
        }
    }
}

#[test]
fn the_core_uses_no_input_or_output_and_no_clock() {
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/core");
    let mut found = Vec::new();
    offences(&core, &mut found);
    assert!(found.is_empty(), "in the core:\n{}", found.join("\n"));
}

#[test]
fn the_layer_reads_the_clock_at_one_place() {
    let layer = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/client.rs");
    let text = fs::read_to_string(layer).expect("readable");
    let reads = code(&text).filter(|(_, line)| CLOCK.iter().any(|word| line.contains(word)));
    assert_eq!(reads.count(), 1);
}

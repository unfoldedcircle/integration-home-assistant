// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The documents with the texts of the driver in `locales/`. The build script uses this file as well, and
//! writes the list of them into the build: a language is added with a file.

use std::io;
use std::path::{Path, PathBuf};

/// Every document of the directory, sorted by its language: the name of the file, such as `de_CH`.
pub fn documents(directory: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let mut documents = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let path = entry?.path();
        let is_document = path
            .extension()
            .is_some_and(|extension| extension == "json");
        if let Some(language) = path.file_stem().and_then(|name| name.to_str())
            && is_document
        {
            documents.push((language.to_owned(), path));
        }
    }
    documents.sort();
    Ok(documents)
}

/// The list as an expression of Rust: a slice of `(language, content)`.
pub fn table(documents: &[(String, PathBuf)]) -> String {
    let entries = documents.iter().map(|(language, path)| {
        let path = path.display().to_string();
        format!("    ({language:?}, include_str!({path:?})),\n")
    });
    format!("&[\n{}]\n", entries.collect::<String>())
}

// Copyright (c) 2026 Unfolded Circle ApS, Markus Zehnder <markus.z@unfoldedcircle.com>
// SPDX-License-Identifier: MPL-2.0

//! The command line of the driver.

/// What `--help` prints.
pub const HELP: &str = "\
Home Assistant integration for Remote Two

Usage: uc-intg-hass [OPTIONS]

Options:
  -c, --config <FILE>  Accepted for compatibility, the file is not read
  -h, --help           Print help
  -V, --version        Print version";

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Start the driver.
    Run {
        /// The files given with `-c`, which the driver does not read.
        ignored_config: Vec<String>,
    },
    /// Print [`HELP`].
    Help,
    /// Print the version.
    Version,
}

/// Reads the command line, without the name of the program.
///
/// # Errors
///
/// The message for the user, if an argument is unknown or the file of `-c` is missing.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Action, String> {
    let mut args = args.into_iter().peekable();
    let mut ignored_config = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            // Ends the options. The driver takes nothing else, so whatever follows is unknown.
            "--" => match args.next() {
                Some(arg) => return Err(format!("unexpected argument '{arg}' found")),
                None => break,
            },
            "-c" | "--config" => {
                let file = args
                    .next_if(|file| !file.starts_with('-'))
                    .ok_or_else(|| format!("a value is required for '{arg} <FILE>'"))?;
                ignored_config.push(file);
            }
            _ => {
                // `--config=FILE`, `-cFILE` and `-c=FILE`
                let file = arg.strip_prefix("--config=").or_else(|| {
                    let file = arg.strip_prefix("-c")?;
                    Some(file.strip_prefix('=').unwrap_or(file))
                });
                match file {
                    Some(file) => ignored_config.push(file.to_string()),
                    None => return Err(format!("unexpected argument '{arg}' found")),
                }
            }
        }
    }
    Ok(Action::Run { ignored_config })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Result<Action, String> {
        parse(args.iter().map(ToString::to_string))
    }

    fn run(files: &[&str]) -> Result<Action, String> {
        Ok(Action::Run {
            ignored_config: files.iter().map(ToString::to_string).collect(),
        })
    }

    #[test]
    fn no_argument_starts_the_driver() {
        assert_eq!(parsed(&[]), run(&[]));
    }

    #[test]
    fn a_configuration_file_is_accepted_in_every_form() {
        let file = "configuration.yaml";
        for args in [
            vec!["-c", file],
            vec!["--config", file],
            vec!["--config=configuration.yaml"],
            vec!["-cconfiguration.yaml"],
            vec!["-c=configuration.yaml"],
        ] {
            assert_eq!(parsed(&args), run(&[file]), "{args:?}");
        }
        assert_eq!(parsed(&["-c", "a", "-c", "b"]), run(&["a", "b"]));
    }

    #[test]
    fn a_missing_file_is_an_error() {
        assert!(parsed(&["-c"]).is_err());
        assert!(parsed(&["--config", "--version"]).is_err());
    }

    #[test]
    fn help_and_version() {
        assert_eq!(parsed(&["-h"]), Ok(Action::Help));
        assert_eq!(parsed(&["--help"]), Ok(Action::Help));
        assert_eq!(parsed(&["-V"]), Ok(Action::Version));
        assert_eq!(parsed(&["-c", "a", "--version"]), Ok(Action::Version));
    }

    #[test]
    fn two_dashes_end_the_options() {
        assert_eq!(parsed(&["-c", "a", "--"]), run(&["a"]));
        assert!(parsed(&["--", "--version"]).is_err());
    }

    #[test]
    fn an_unknown_argument_is_an_error() {
        for arg in ["-x", "--verbose", "file", "--configuration"] {
            assert!(parsed(&[arg]).is_err(), "{arg}");
        }
    }
}

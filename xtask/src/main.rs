//! The repository's maintenance tasks, which were Python scripts in scripts/:
//!
//! ```text
//! cargo xtask rarity-score [--database] [--min-difference DIFFERENCE] [REGEX ...]
//! cargo xtask format-regex
//! cargo xtask file-signatures
//! cargo xtask tlds
//! cargo xtask bench-corpus [--times N]
//! ```
//!
//! `cargo xtask` is an alias of `cargo run --package xtask --` (.cargo/config.toml). The
//! tasks find the repository from where this crate is, so they run from any directory.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod bench_corpus;
mod file_signatures;
mod format_regex;
mod http;
mod pyjson;
mod rarity;
mod tlds;
mod wikitable;

const USAGE: &str = "\
usage: cargo xtask <TASK> [OPTIONS]

Tasks:
  rarity-score     Estimate the rarity of regexes from the regexes themselves (issue #238)
  format-regex     Rewrite the regex files in pywhat/Data in their format
  file-signatures  Update pywhat/Data/file_signatures.json from Wikipedia's List of file
                   signatures
  tlds             Update the top-level domains of the URL regex from IANA's list
  bench-corpus     Write the benchmark text of docs/rust.md to target/bench.txt

cargo xtask <TASK> --help shows the options of a task.
";

/// The root of the repository.
pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask/ is in the repository")
        .to_path_buf()
}

/// pywhat/Data.
pub(crate) fn data() -> PathBuf {
    root().join("pywhat").join("Data")
}

/// A failure of a task: the message for stderr and the exit code.
#[derive(Debug)]
pub(crate) struct Failure {
    pub(crate) message: String,
    pub(crate) code: u8,
}

impl Failure {
    pub(crate) fn new(message: impl Into<String>) -> Failure {
        Failure {
            message: message.into(),
            code: 1,
        }
    }

    /// A usage error, which argparse reports with exit code 2.
    pub(crate) fn usage(usage: &str, prog: &str, message: impl std::fmt::Display) -> Failure {
        Failure {
            message: format!("{usage}{prog}: error: {message}"),
            code: 2,
        }
    }
}

impl From<std::io::Error> for Failure {
    fn from(error: std::io::Error) -> Failure {
        Failure::new(error.to_string())
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(task) = args.first() else {
        eprint!("{USAGE}");
        return ExitCode::from(2);
    };
    let rest = &args[1..];
    let result = match task.as_str() {
        "rarity-score" => rarity::main(rest),
        "format-regex" => format_regex::main(rest),
        "file-signatures" => file_signatures::main(rest),
        "tlds" => tlds::main(rest),
        "bench-corpus" => bench_corpus::main(rest),
        "-h" | "--help" | "help" => {
            print!("{USAGE}");
            Ok(())
        }
        other => Err(Failure {
            message: format!("{USAGE}\nerror: unknown task '{other}'"),
            code: 2,
        }),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("{}", failure.message);
            ExitCode::from(failure.code)
        }
    }
}

/// `--help` or `-h` among the arguments of a task without options: prints `help`.
pub(crate) fn no_options(args: &[String], help: &str, prog: &str) -> Result<bool, Failure> {
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        print!("{help}");
        return Ok(true);
    }
    if args.is_empty() {
        return Ok(false);
    }
    let usage = format!("usage: {prog} [-h]\n");
    Err(Failure::usage(
        &usage,
        prog,
        format!("unrecognized arguments: {}", args.join(" ")),
    ))
}

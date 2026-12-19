//! `cargo xtask bench-corpus [--times N]`: writes the benchmark text of docs/rust.md to
//! target/bench.txt, the repository's README.md, fixtures/file, pywhat/Data/regex.json
//! and tests/*.rs with Unix line ends, 10 times over (scripts/bench_corpus.py, which took
//! tests/*.py).

use crate::{root, Failure};
use std::path::PathBuf;

const USAGE: &str = "usage: cargo xtask bench-corpus [-h] [--times TIMES]\n";
const PROG: &str = "cargo xtask bench-corpus";
const HELP: &str = "\
usage: cargo xtask bench-corpus [-h] [--times TIMES]

Write the benchmark text of docs/rust.md to target/bench.txt: the repository's README.md,
fixtures/file, pywhat/Data/regex.json and tests/*.rs, with Unix line ends, 10 times over
(about 4 MB).

options:
  -h, --help     show this help message and exit
  --times TIMES
";

/// The files of the text, in their order.
fn files() -> std::io::Result<Vec<PathBuf>> {
    let root = root();
    let mut tests: Vec<PathBuf> = std::fs::read_dir(root.join("tests"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    // Like glob("*.rs"): not the hidden files
    tests.retain(|path| {
        path.is_file()
            && path.extension().is_some_and(|extension| extension == "rs")
            && !path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with('.'))
    });
    tests.sort();
    Ok([
        vec![
            root.join("README.md"),
            root.join("fixtures").join("file"),
            root.join("pywhat").join("Data").join("regex.json"),
        ],
        tests,
    ]
    .concat())
}

/// The text of the files once.
pub(crate) fn corpus() -> std::io::Result<String> {
    let mut text = String::new();
    for path in files()? {
        text.push_str(&std::fs::read_to_string(path)?.replace("\r\n", "\n"));
    }
    Ok(text)
}

/// `--times N`, an int as argparse reads it.
fn parse_times(args: &[String]) -> Result<Option<usize>, Failure> {
    let usage = |message: String| Failure::usage(USAGE, PROG, message);
    let mut times = 10;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let value = match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--times" => args
                .next()
                .ok_or_else(|| usage("argument --times: expected one argument".into()))?,
            _ => match arg.strip_prefix("--times=") {
                Some(value) => value,
                None => return Err(usage(format!("unrecognized arguments: {arg}"))),
            },
        };
        times = value
            .trim()
            .parse()
            .map_err(|_| usage(format!("argument --times: invalid int value: '{value}'")))?;
    }
    Ok(Some(times))
}

pub(crate) fn main(args: &[String]) -> Result<(), Failure> {
    let Some(times) = parse_times(args)? else {
        print!("{HELP}");
        return Ok(());
    };
    let text = corpus()?.repeat(times);
    let out = root().join("target").join("bench.txt");
    std::fs::create_dir_all(root().join("target"))?;
    std::fs::write(&out, &text)?;
    println!(
        "{}: {} bytes, {} lines",
        out.display(),
        text.len(),
        text.matches('\n').count()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corpus_of_the_repository() {
        let text = corpus().unwrap();
        assert!(!text.contains('\r'));
        let files = files().unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|path| {
                let relative = path.strip_prefix(root()).unwrap();
                relative.to_string_lossy().replace('\\', "/")
            })
            .collect();
        assert_eq!(
            names[..3],
            ["README.md", "fixtures/file", "pywhat/Data/regex.json"]
        );
        assert!(names.contains(&"tests/cli.rs".to_string()));
        let tests = &names[3..];
        assert!(tests
            .iter()
            .all(|name| name.starts_with("tests/") && name.ends_with(".rs")));
        assert!(tests.windows(2).all(|pair| pair[0] < pair[1]));
        // The files one after the other
        let mut position = 0;
        for path in files {
            let content = std::fs::read_to_string(&path)
                .unwrap()
                .replace("\r\n", "\n");
            assert!(text[position..].starts_with(&content), "{}", path.display());
            position += content.len();
        }
        assert_eq!(position, text.len());
    }

    #[test]
    fn times() {
        let args = |args: &[&str]| -> Vec<String> { args.iter().map(|a| a.to_string()).collect() };
        assert_eq!(parse_times(&[]).unwrap(), Some(10));
        assert_eq!(parse_times(&args(&["--times", "3"])).unwrap(), Some(3));
        assert_eq!(parse_times(&args(&["--times=2"])).unwrap(), Some(2));
        assert_eq!(parse_times(&args(&["-h"])).unwrap(), None);
        assert_eq!(parse_times(&args(&["--times", "x"])).unwrap_err().code, 2);
        assert_eq!(parse_times(&args(&["--times"])).unwrap_err().code, 2);
    }
}

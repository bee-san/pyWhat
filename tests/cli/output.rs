//! The command line cases of tests/test_literal_output.py, tests/test_magic_numbers.py,
//! tests/test_directory_locations.py, tests/test_unicode.py and tests/test_cli_entry.py:
//! what the output looks like for unusual matches, files and encodings.

use super::click::{run, run_in, run_with, TempDir};
use super::what_with;

fn json(output: &str) -> serde_json::Value {
    serde_json::from_str(output).unwrap()
}

// tests/test_literal_output.py

/// A match with a backslash, longer than a line of 80 columns.
const TWITTER: &str = "twitter\\q_api_secret = \"L8qq9PZyRg6ieKGEKhZolGC0vJWLw8iEJ88DRdyOg\"";

#[test]
fn format_substitutes_matches_literally() {
    // A backslash in a match was read as a group reference: re.error
    assert_eq!(
        run(&["--format", "%m", "thm{a\\1\\g<0>\\n}"]),
        "thm{a\\1\\g<0>\\n}\n"
    );
}

#[test]
fn raw_and_format_output_are_not_wrapped() {
    // test_raw_output_is_not_wrapped and test_format_output_is_not_wrapped
    for args in [&[][..], &["--format", "%m %n %e"]] {
        let output = run_with(&[args, &[TWITTER]].concat(), &[("COLUMNS", "80")]);
        assert!(
            output
                .lines()
                .any(|line| line.contains(TWITTER) && line.chars().count() > 80),
            "{args:?}: {output}"
        );
    }
}

// tests/test_magic_numbers.py

#[test]
fn json_long_file_signature() {
    for (header, extension) in [
        (&b"SIMPLE  =                    T"[..], "fits"),
        (b"<<< Oracle VM VirtualBox Disk Image >>>", "vdi"),
    ] {
        let dir = TempDir::new(&format!("magic-{extension}"));
        std::fs::write(dir.0.join("sample"), [header, b"\n"].concat()).unwrap();
        let identified = json(&run(&["-db", "--json", &dir.path("sample")]));
        assert_eq!(
            identified["File Signatures"]["sample"]["Filename Extension"],
            extension
        );
    }
}

// tests/test_directory_locations.py

#[cfg(unix)]
#[test]
fn json_directory_preserves_colliding_path_components() {
    let dir = TempDir::new("colliding");
    let root = dir.0.join("scan");
    let ordinary = root.join("backup").join("item");
    let root_text = root.to_string_lossy().into_owned();
    let nested = root
        .join("backup")
        .join(root_text.trim_start_matches('/'))
        .join("item");
    std::fs::create_dir_all(ordinary.parent().unwrap()).unwrap();
    std::fs::create_dir_all(nested.parent().unwrap()).unwrap();
    std::fs::write(&ordinary, b"%PDF-1.7\nTHM{ordinary}").unwrap();
    std::fs::write(&nested, b"\x89PNG\r\n\x1a\nTHM{nested}").unwrap();
    let out = json(&run_in(&dir.0, &["-db", "--json", "scan"]));
    let inside = |path: &std::path::Path| {
        format!("/{}", path.strip_prefix(&root).unwrap().to_string_lossy())
    };
    let mut expected = vec![inside(&ordinary), inside(&nested)];
    expected.sort();
    for key in ["File Signatures", "Regexes"] {
        let mut found: Vec<String> = out[key].as_object().unwrap().keys().cloned().collect();
        found.sort();
        assert_eq!(found, expected, "{key}");
    }
}

// tests/test_unicode.py

const FLAG: &str = "THM{\u{fc}n\u{ef}c\u{f6}d\u{e9}}";
const EMAIL: &str = "github@skerritt.blog";
const URL: &str = "https://tryhackme.com/room/unicode";

fn utf16le(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// `what -db` with `stdin`, which must succeed.
fn stdin(data: &[u8]) -> String {
    let (code, stdout, stderr) = what_with(&["-db"], data, &[]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    stdout + &stderr
}

#[test]
fn stdin_utf16() {
    let text = format!("{FLAG}\r\n{EMAIL}\r\n{URL}\r\n");
    let output = stdin(&[&b"\xff\xfe"[..], &utf16le(&text)].concat());
    assert!(output.contains(FLAG));
    assert!(output.contains("TryHackMe Flag Format"));
    assert!(output.contains("Email Address"));
}

#[test]
fn stdin_that_is_not_utf8() {
    // Used to raise UnicodeDecodeError
    assert!(stdin(b"THM{caf\xe9}").contains("TryHackMe Flag Format"));
}

#[test]
fn stdin_is_utf8() {
    // test_stdin_in_the_encoding_of_stdin: Python also decodes stdin in its encoding
    // (cp1252 there); the crate reads UTF-8 and skips the other bytes
    assert!(stdin(b"THM{caf\xe9}").contains("Matched on: THM{caf}\n"));
    assert!(stdin("THM{caf\u{e9}}".as_bytes()).contains("Matched on: THM{caf\u{e9}}\n"));
}

#[test]
fn stdin_utf16_strings() {
    let program = [
        &b"MZ\x90\x00\x03\x00\x00\x00\x04\x00\x00\x00\xff\xff\x00\x00"[..],
        &utf16le(URL),
        b"\x00\x00\x13\x37",
        &utf16le("abc"),
        b"\x00\x00",
        &utf16le(EMAIL),
        b"\x00\x00",
    ]
    .concat();
    let output = stdin(&program);
    assert!(output.contains(URL));
    assert!(output.contains(EMAIL));
}

#[test]
fn output_is_utf8() {
    // test_output_that_the_terminal_cannot_encode and test_output_ascii_terminal: Python
    // escapes what the encoding of stdout can't encode (\u20bf); the crate always writes
    // UTF-8 (docs/cli.md)
    let output = run(&["-db", "1KFHE7w8BhaENAswwryaoccDb6qcT6DbYY"]);
    assert!(output.contains("Name: Bitcoin (\u{20bf}) Wallet Address"));
    let output = run_with(
        &[
            "-db",
            "--format",
            "pretty",
            "1KFHE7w8BhaENAswwryaoccDb6qcT6DbYY",
        ],
        &[("COLUMNS", "200")],
    );
    assert!(output.contains("Possible Identification"));
    assert!(output.contains("Bitcoin (\u{20bf}) Wallet Address"));
    assert!(run(&["-db", FLAG]).contains(FLAG));
}

#[test]
fn json_output_is_ascii() {
    // test_json_output_ascii_terminal
    let output = run(&["-db", "--json", FLAG]);
    assert!(output.is_ascii());
    assert_eq!(json(&output)["Regexes"]["text"][0]["Matched"], FLAG);
}

// tests/test_cli_entry.py

#[cfg(unix)]
#[test]
fn arguments_that_are_not_utf8() {
    // test_cli_main_takes_arguments_that_are_not_utf8: the bytes that aren't UTF-8 are
    // U+FFFD (docs/cli.md)
    use std::os::unix::ffi::OsStrExt;
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_what"))
        .args(["-db", "--format", "%m"])
        .arg(std::ffi::OsStr::from_bytes(b"THM{\xff}"))
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "THM{\u{fffd}}\n");
}

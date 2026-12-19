//! The command line cases of tests/test_click.py. (Cases that tests/cli.rs already checks
//! are left to it: the custom formats, `-pt`, files and texts together, `Nothing found!`,
//! stdin, the table of `--format pretty`, `--stream` with files and signatures.)

use super::{names, squeeze, what, what_with};
use std::collections::{HashMap, HashSet};

/// stdout and stderr of `what args`, which must succeed, as CliRunner's `output` mixes them.
pub(crate) fn run(args: &[&str]) -> String {
    run_with(args, &[])
}

pub(crate) fn run_with(args: &[&str], env: &[(&str, &str)]) -> String {
    let (code, stdout, stderr) = what_with(args, b"", env);
    assert_eq!(code, 0, "{args:?}: {stdout}{stderr}");
    stdout + &stderr
}

/// The output with every run of whitespace as one space (rich wraps long lines).
pub(crate) fn words(output: &str) -> String {
    output.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A pattern of Python's `re`: a regex, or the text itself where the regex crate reads it
/// differently (`thm{"`, where `{` is a literal for Python).
fn pattern(text: &str) -> regex::Regex {
    regex::Regex::new(text).unwrap_or_else(|_| regex::Regex::new(&regex::escape(text)).unwrap())
}

fn found_names(output: &str) -> HashSet<&str> {
    names(output).into_iter().collect()
}

fn json(output: &str) -> serde_json::Value {
    serde_json::from_str(output).unwrap_or_else(|error| panic!("{error}: {output}"))
}

#[test]
fn various_inputs() {
    // Fake keys in parts, so that secret scanners don't take them for leaked ones
    let cases: &[(&[&str], &str)] = &[
    (&["-db", "52.6169586, -1.9779857"], "Latitude"),
    (&["-db", "fixtures/file"], "Litecoin"),
    (&["-db", "fixtures/file"], "live.block"),
    (&["-db", "fixtures/file"], "Bitcoin Cash"),
    (&["-db", "bitcoincash:qzlg6uvceehgzgtz6phmvy8gtdqyt6vf359at4n3lq"], "blockchain"),
    (&["-db", "fixtures/file"], "Ripple"),
    (&["-db", "fixtures/file"], "thm"),
    (&["-db", "fixtures/file"], "Ethereum"),
    (&["-db", "fixtures/file"], "thm{\""),
    (&["-db", "fixtures/file"], "URL"),
    (&["-db", "fixtures/file"], "etherscan"),
    (&["-db", "fixtures/file"], "dogechain"),
    (&["-db", "fixtures/file"], "Dogecoin"),
    (&["-db", "fixtures/file"], "Bitcoin"),
    (&["-db", "fixtures/file"], "Nano"),
    (&["-db", "fixtures/file"], "Visa"),
    (&["-db", "fixtures/file"], "MasterCard"),
    (&["-db", "fixtures/file"], "American Express"),
    (&["-db", "fixtures/file"], "Diners Club Card"),
    (&["-db", "fixtures/file"], "Discover"),
    (&["-db", "fixtures/file"], "Email"),
    (&["fixtures/file"], "Phone Number"),
    (&["-db", "fixtures/file"], "YouTube"),
    (&["-db", "118.103.238.230"], "Address Version 4"),
    (&["-db", "118.103.238.230"], "shodan"),
    (&["-db", "2001:0db8:85a3:0000:0000:8a2e:0370:7334"], "Address Version 6"),
    (&["-db", "2001:0db8:85a3:0000:0000:8a2e:0370:7334"], "shodan"),
    (&["-db", "fixtures/file"], "Social"),
    (&["-db", "fixtures/file"], "xrpscan"),
    (&["-db", "fixtures/file"], "Monero"),
    (&["-db", "fixtures/file"], "DOI"),
    (&["-db", "fixtures/file"], "Mailchimp"),
    (&["-db", "fixtures/file"], "de:ad:be:ef:ca:fe"),
    (&["-db", "fixtures/file"], "DE:AD:BE:EF:CA:FE"),
    (&["-db", "fixtures/file"], "ASIN"),
    (&["-db", "Access-Control-Allow: *"], "Access"),
    (&["-db", concat!("ey", "JhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.e", "yJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c")], "JWT"),
    (&["-db", "http://s3.amazonaws.com/bucket/"], "S3"),
    (&["-db", "s3://bucket/path/key"], "S3"),
    (&["-db", "s3://bucket/path/directory/"], "S3"),
    (&["-db", "arn:partition:service:region:account-id:resource"], "ARN"),
    (&["-db", "arn:partition:service:region:account-id:resourcetype/resource"], "ARN"),
    (&["-db", "arn:partition:service:region:account-id:resourcetype:resource"], "ARN"),
    (&["-db", "arn:aws:s3:::my_corporate_bucket/Development/*"], "ARN"),
    (&["-db", "--rarity", "0:", "key:value"], "Key:Value"),
    (&["-db", "--rarity", "0:", "key : value"], "Key:Value"),
    (&["-db", "--rarity", "0:", "key: value"], "Key:Value"),
    (&["--rarity", "0:", "--boundaryless-rarity", "0:", "a:b:c"], "a:b"),
    (&["--rarity", "0:", "--boundaryless-rarity", "0:", "a : b:c"], "a : b"),
    (&["-db", "fixtures/file"], "SSH RSA"),
    (&["-db", "fixtures/file"], "SSH ECDSA"),
    (&["-db", "fixtures/file"], "SSH ED25519"),
    (&["-db", "fixtures/file"], "PGP Public Key"),
    (&["-db", "fixtures/file"], "PGP Private Key"),
    (&["--rarity", "0:", "fixtures/file"], "Turkish License Plate Number"),
    (&["--rarity", "0:", "fixtures/file"], "Turkish Tax Number"),
    (&["-db", "fixtures/file"], "Date of Birth"),
    (&["-db", "10000000146"], "Turkish Identification Number"),
    (&["-db", "1KFHE7w8BhaENAswwryaoccDb6qcT6DbYY"], "blockchain"),
    (&["http://10.1.1.1"], "Internet Protocol"),
    (&["-db", "firstname+lastname@example.com"], "Email"),
    (&["fixtures/file"], "UUID"),
    (&["--rarity", "0:", "fixtures/file"], "ObjectID"),
    (&["--rarity", "0:", "fixtures/file"], "ULID"),
    (&["fixtures/file"], "Time-Based One-Time Password [(]TOTP[)] URI"),
    (&["fixtures/file"], "SSHPass Clear Password Argument"),
    (&["fixtures/file"], "Slack Webhook"),
    (&["fixtures/file"], "Discord Webhook"),
    (&["fixtures/file"], "Guilded Webhook"),
    (&["-o", "-db", "fixtures/file"], "Nothing found"),
    (&["-be", "identifiers, token", "abc118.103.238.230abc"], "Nothing found"),
    (&["-bi", "media", "abc118.103.238.230abc"], "Nothing found"),
    (&["-db", "abc118.103.238.230abc"], "Nothing found"),
    (&["-db", "--format", " json ", "rBPAQmwMrt7FDDPNyjwFgwSqbWZPf6SLkk"], "\"File Signatures\":"),
    (&["-db", "--format", " pretty ", "rBPAQmwMrt7FDDPNyjwFgwSqbWZPf6SLkk"], "Possible Identification"),
    (&["-db", ""], "Nothing found!"),
    (&["-db", "THM{this is a flag}"], "THM{"),
];
    // The output of each command line once: many cases search fixtures/file
    let mut outputs: HashMap<Vec<&str>, String> = HashMap::new();
    for &(args, expected) in cases {
        let output = outputs.entry(args.to_vec()).or_insert_with(|| run(args));
        assert!(pattern(expected).is_match(output), "{args:?}: {expected:?}");
    }
}

#[test]
fn filtration() {
    let output = run(&[
        "--rarity",
        "0.5:",
        "--include",
        "Identifiers,Media",
        "-db",
        "fixtures/file",
    ]);
    assert!(!output.contains("THM{"));
    assert!(!output.contains("ETH"));
    for expected in ["Email Address", "IP", "URL"] {
        assert!(output.contains(expected), "{expected}");
    }
}

#[test]
fn tag_printing() {
    let output = run(&["--tags"]);
    for tag in pywhat::tags() {
        assert!(output.contains(tag), "{tag}");
    }
}

#[test]
fn names_printing() {
    let output = run(&["--names"]);
    let lines: Vec<&str> = output.lines().collect();
    assert!(lines.contains(&"Ethereum (ETH) Wallet Address: Ethereum Wallet, ETH Wallet"));
    assert!(lines.contains(&"Key:Value Pair"));
    // One line per regex, sorted by name, however long the line is
    let mut regexes: Vec<_> = pywhat::regexes().iter().collect();
    regexes.sort_by_key(|entry| entry.name.to_lowercase());
    let expected: Vec<String> = regexes
        .iter()
        .map(|entry| {
            if entry.alternative_names.is_empty() {
                entry.name.clone()
            } else {
                format!("{}: {}", entry.name, entry.alternative_names.join(", "))
            }
        })
        .collect();
    assert_eq!(lines, expected);
}

#[test]
fn include_names() {
    // Names and alternative names work like tags (issue #184)
    let output = run(&[
        "-db",
        "--include",
        "DOGE Wallet, ethereum (eth) wallet address",
        "fixtures/file",
    ]);
    assert_eq!(
        found_names(&output),
        HashSet::from([
            "Dogecoin (DOGE) Wallet Address",
            "Ethereum (ETH) Wallet Address"
        ])
    );
}

#[test]
fn exclude_names() {
    let output = run(&[
        "-db",
        "--include",
        "Cryptocurrency Wallet",
        "--exclude",
        "XRP Wallet,DOGE Wallet",
        "fixtures/file",
    ]);
    let names = found_names(&output);
    assert!(names.contains("Ethereum (ETH) Wallet Address"));
    assert!(!names.contains("Ripple (XRP) Wallet Address"));
    assert!(!names.contains("Dogecoin (DOGE) Wallet Address"));
}

#[test]
fn names_with_commas() {
    // The commas in parentheses do not separate the tags and names
    let output = run(&[
        "-db",
        "--include",
        "EUI-48 Identifier (Ethernet, WiFi, Bluetooth, etc),UUID",
        "fixtures/file",
    ]);
    assert_eq!(
        found_names(&output),
        HashSet::from(["EUI-48 Identifier (Ethernet, WiFi, Bluetooth, etc)", "UUID"])
    );
}

#[test]
fn boundaryless_names() {
    let output = run(&["-be", "IPv4 Address", "abc118.103.238.230abc"]);
    assert!(output.contains("Nothing found"));
    let output = run(&["-bi", "IPv4 Address", "abc118.103.238.230abc"]);
    assert!(found_names(&output).contains("Internet Protocol (IP) Address Version 4"));
}

#[test]
fn invalid_names() {
    for option in ["--include", "--exclude", "-bi", "-be"] {
        let (code, stdout, stderr) = what(&[option, "ETH Walet", "fixtures/file"]);
        let output = stdout + &stderr;
        assert_eq!(code, 1, "{option}");
        assert!(output.contains("Passed tags are not valid"), "{option}");
        assert!(output.contains("'pywhat --names'"), "{option}");
    }
}

#[test]
fn json_printing() {
    assert!(json(&run(&["-db", "10.0.0.1", "--json"]))["Regexes"].is_object());
    assert!(json(&run(&["-db", "fixtures/file", "--json"]))["Regexes"].is_object());
}

#[test]
fn json_printing_narrow_terminal() {
    // The JSON is one line that can be parsed as it is, e.g. by jq, also when the terminal
    // is narrow like on a phone (issue #264)
    for json_option in [&["--json"][..], &["--format", "json"]] {
        for inputs in [
            &["abc@example.com"][..],
            &["fixtures/file"],
            &["fixtures/test", "fixtures/file", "THM{caf\u{e9} \u{20bf}}"],
        ] {
            let args = [json_option, inputs].concat();
            let (code, stdout, _) = what_with(&args, b"", &[("COLUMNS", "40")]);
            assert_eq!(code, 0);
            assert!(stdout.ends_with('\n'));
            assert_eq!(stdout.matches('\n').count(), 1, "{args:?}");
            // Non-ASCII characters are escaped, whatever the encoding of stdout
            assert!(stdout.is_ascii());
            assert!(json(&stdout)["Regexes"].is_object(), "{args:?}");
        }
    }
}

#[test]
fn json_printing_unchanged() {
    // The matched texts and the regexes as they are, not as rich markup (issue #264)
    let flag = "THM{[bold]flag[/bold] :smile:}";
    let output = run(&["-db", "--json", "abc@example.com", flag]);
    let json = json(&output);
    let matches = json["Regexes"]["text"].as_array().unwrap();
    let matched: HashSet<&str> = matches
        .iter()
        .map(|m| m["Matched"].as_str().unwrap())
        .collect();
    assert!(matched.contains("abc@example.com") && matched.contains(flag));
    for found in matches {
        let pattern = &found["Regex Pattern"];
        let entry = pywhat::regexes()
            .iter()
            .find(|entry| entry.name == pattern["Name"])
            .unwrap();
        assert_eq!(pattern["Regex"], entry.regex.as_str());
        assert_eq!(
            pattern["Boundaryless Regex"],
            entry.boundaryless_regex.as_str()
        );
    }
}

#[test]
fn file_fixture() {
    let output = run(&["-db", "fixtures/file"]);
    for expected in ["thm", "Ethereum", "Dogecoin"] {
        assert!(output.contains(expected), "{expected}");
    }
}

#[test]
fn key_value_min_rarity_0() {
    // test_key_value_min_rarity_0_3, _4 and _5
    for (text, unexpected) in [
        (":a:", "Key:Value"),
        (":::::", "Key:Value"),
        ("a:b:c", "a:b:c"),
    ] {
        let output = run(&["-db", "--rarity", "0:", text]);
        assert!(!output.contains(unexpected), "{text}");
    }
}

#[test]
fn mac_tags() {
    let output = run(&[
        "--include",
        "Identifiers,Networking",
        "-db",
        "fixtures/file",
    ]);
    assert!(output.contains("Ethernet"));
    assert!(output.contains("IP"));
}

#[test]
fn format_with_escapes_and_exploits() {
    // test_format4
    let output = run(&[
        "-db",
        "--include",
        "Bug Bounty",
        "--format",
        r"\\%e %l %z",
        "heroku00000000-0000-0000-0000-000000000000",
    ]);
    let expected = concat!(
        "\\Use the command below to verify that the API key is valid:\n",
        "  $ curl -X POST https://api.heroku.com/apps -H \"Accept: ",
        "application/vnd.heroku+json; version=3\" -H \"Authorization: Bearer her",
        "oku00000000-0000-0000-0000-000000000000\"\n  %z"
    );
    assert_eq!(words(&output), words(expected));
}

#[test]
fn print_tags_pretty() {
    // test_print_tags2
    let output = run(&["-db", "--print-tags", "--format", "pretty", "thm{2}"]);
    assert!(output.contains("Tags: CTF Flag"));
}

// Multiple inputs (issue #171)

#[test]
fn multiple_files() {
    // Used to fail with "Error: Got unexpected extra arguments"
    let output = run(&["-db", "fixtures/file", "fixtures/test/file"]);
    for expected in [
        "File: fixtures/file",
        "Dogecoin",
        "File: fixtures/test/file",
        "https://google.com",
    ] {
        assert!(output.contains(expected), "{expected}");
    }
}

#[test]
fn multiple_texts() {
    let output = run(&[
        "-db",
        "THM{hello}",
        "0x52908400098527886E0F7030069857D2E4169EE7",
    ]);
    assert!(output.contains("TryHackMe Flag Format"));
    assert!(output.contains("Ethereum (ETH) Wallet Address"));
    // Like for a single text, there are no files to show
    assert!(!output.contains("File:"));
}

#[test]
fn multiple_inputs_json() {
    let output = run(&[
        "-db",
        "--json",
        "fixtures/test",
        "fixtures/file",
        "THM{hello}",
    ]);
    let identified = json(&output);
    // One JSON object, with the file of every match
    let locations: HashSet<String> = identified["Regexes"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let test_file = std::path::Path::new("fixtures/test").join("file");
    assert_eq!(
        locations,
        HashSet::from([
            test_file.to_string_lossy().into_owned(),
            "fixtures/file".to_string(),
            "text".to_string()
        ])
    );
    assert_eq!(identified["Regexes"]["text"][0]["Matched"], "THM{hello}");
    assert!(identified["File Signatures"].is_null());
    let nothing = json(&run(&["-db", "--json", "nothing", "here"]));
    assert_eq!(
        nothing,
        serde_json::json!({"File Signatures": null, "Regexes": null})
    );
}

#[test]
fn multiple_inputs_format() {
    let output = run(&[
        "-db",
        "--format",
        "%m - %n",
        "fixtures/test/file",
        "THM{hello}",
    ]);
    assert_eq!(
        output.lines().collect::<Vec<_>>(),
        [
            "https://google.com - Uniform Resource Locator (URL)",
            "THM{hello} - TryHackMe Flag Format"
        ]
    );
}

#[test]
fn multiple_texts_pretty() {
    let output = run_with(
        &[
            "-db",
            "--format",
            "pretty",
            "THM{hello}",
            "github@skerritt.blog",
        ],
        &[("COLUMNS", "200")],
    );
    assert!(output.contains("Possible Identification"));
    assert!(output.contains("github@skerritt.blog"));
    // Like for a single text, there is no file column
    assert!(!output.contains("File"));
}

/// A directory, removed at the end of the test.
pub(crate) struct TempDir(pub(crate) std::path::PathBuf);

impl TempDir {
    pub(crate) fn new(name: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!("pywhat-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }

    pub(crate) fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `what args` in `dir`, which must succeed: its stdout.
pub(crate) fn run_in(dir: &std::path::Path, args: &[&str]) -> String {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_what"))
        .args(args)
        .current_dir(dir)
        .env_remove("COLUMNS")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn multiple_inputs_file_signatures() {
    // Relative paths, so that the output is not wrapped
    let dir = TempDir::new("signatures");
    std::fs::write(dir.0.join("image.png"), b"\x89PNG\r\n\x1a\nTHM{hello}\n").unwrap();
    std::fs::write(dir.0.join("page.html"), "https://google.com\n").unwrap();
    let output = run_in(&dir.0, &["-db", "image.png", "page.html"]);
    assert!(output.contains("File Identified: image.png with Magic Numbers .PNG...."));
    assert!(output.contains("File: image.png\nMatched on: THM{hello}"));
    assert!(output.contains("File: page.html\nMatched on: https://google.com"));
    let identified = json(&run_in(
        &dir.0,
        &["-db", "--json", "image.png", "page.html"],
    ));
    let keys = |value: &serde_json::Value| -> Vec<String> {
        value.as_object().unwrap().keys().cloned().collect()
    };
    assert_eq!(keys(&identified["File Signatures"]), ["image.png"]);
    assert_eq!(keys(&identified["Regexes"]), ["image.png", "page.html"]);
}

#[test]
fn multiple_inputs_sorting() {
    let output = run(&[
        "-db",
        "--json",
        "-k",
        "name",
        "--reverse",
        "fixtures/file",
        "THM{hello}",
    ]);
    let identified = json(&output);
    let names: Vec<&str> = identified["Regexes"]["fixtures/file"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["Regex Pattern"]["Name"].as_str().unwrap())
        .collect();
    assert!(names.len() > 1);
    let mut sorted = names.clone();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    assert_eq!(names, sorted);
}

#[test]
fn sorting_without_matches() {
    // Used to raise TypeError: 'NoneType' object is not subscriptable
    assert!(run(&["-db", "-k", "name", "nothing"]).contains("Nothing found!"));
}

#[test]
fn multiple_inputs_only_text() {
    // With --only-text the paths are text, like for a single input
    let identified = json(&run(&[
        "-db",
        "-o",
        "--json",
        "fixtures/file",
        "THM{hello}",
    ]));
    let regexes = identified["Regexes"].as_object().unwrap();
    assert_eq!(regexes.keys().collect::<Vec<_>>(), ["text"]);
    let matched: Vec<&str> = regexes["text"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["Matched"].as_str().unwrap())
        .collect();
    assert_eq!(matched, ["THM{hello}"]);
}

// --stream (issue #189)

#[test]
fn stream() {
    // What is printed once the search is complete, printed while searching (the other
    // cases of test_stream are in stream_raw_is_the_complete_output)
    for args in [
        &["fixtures"][..],
        &["-pt", "THM{hello} dad@gmail.com"],
        &["THM{hello}", "THM{bye}"],
        &["-db", "--format", r"%e", "thm{2}"],
    ] {
        let expected = run(args);
        let streamed = run(&[&["--stream"], args].concat());
        assert_eq!(squeeze(&streamed), squeeze(&expected), "{args:?}");
    }
}

#[test]
fn stream_json_of_a_directory() {
    let expected = json(&run(&["--json", "fixtures"]));
    let output = run(&["--stream", "--json", "fixtures"]);
    // A JSON object for every match, on its own line, in the format of --json
    let mut regexes: Vec<(String, Vec<serde_json::Value>)> = Vec::new();
    for line in output.lines() {
        let found = json(line);
        assert!(found["File Signatures"].is_null());
        let located = found["Regexes"].as_object().unwrap();
        assert_eq!(located.len(), 1);
        let (location, matches) = located.iter().next().unwrap();
        let matches = matches.as_array().unwrap();
        assert_eq!(matches.len(), 1);
        // Whether a match is a fragment is only known once its file has been searched
        assert!(matches[0].get("Fragment").is_none());
        match regexes.iter_mut().find(|(l, _)| l == location) {
            Some((_, all)) => all.push(matches[0].clone()),
            None => regexes.push((location.clone(), vec![matches[0].clone()])),
        }
    }
    let mut expected_regexes = Vec::new();
    for (location, matches) in expected["Regexes"].as_object().unwrap() {
        let mut matches = matches.as_array().unwrap().clone();
        for found in &mut matches {
            found.as_object_mut().unwrap().remove("Fragment");
        }
        expected_regexes.push((location.clone(), matches));
    }
    assert_eq!(regexes, expected_regexes);
}

#[test]
fn stream_json_file_signature() {
    let dir = TempDir::new("stream-json");
    std::fs::write(dir.0.join("image.png"), b"\x89PNG\r\n\x1a\nTHM{hello}\n").unwrap();
    let output = run(&["--stream", "--format", "json", &dir.path("image.png")]);
    let lines: Vec<serde_json::Value> = output.lines().map(json).collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0]["Regexes"].is_null());
    assert_eq!(
        lines[0]["File Signatures"]["image.png"]["Filename Extension"],
        "png"
    );
    assert!(lines[1]["File Signatures"].is_null());
    assert_eq!(lines[1]["Regexes"]["image.png"][0]["Matched"], "THM{hello}");
}

#[test]
fn stream_with_options_that_need_all_matches() {
    // --key and --top are in errors_exit_with_1
    let (code, stdout, stderr) = what(&["--stream", "--format", "pretty", "THM{hello}"]);
    assert_eq!(code, 1);
    assert!(format!("{stdout}{stderr}").contains("--format pretty"));
    let (code, stdout, stderr) = what(&["--stream", "--interactive", "THM{hello}"]);
    assert_ne!(code, 0);
    assert!(format!("{stdout}{stderr}").contains("--interactive"));
}

#[test]
fn stream_without_sorting() {
    let output = run(&["--stream", "--key", "none", "THM{hello}"]);
    assert!(output.contains("Matched on: THM{hello}"));
}

#[test]
fn no_progress_bars_in_the_output() {
    // The output is not a terminal here, so there are no progress bars
    let (_, stdout, stderr) = what(&["-db", "--json", "fixtures"]);
    assert!(json(&stdout)["Regexes"].is_object());
    assert_eq!(stderr, "");
}

#[test]
fn json_file_signature_does_not_use_hex_filename() {
    let dir = TempDir::new("hex-name");
    let name = "89504E470D0A1A0A";
    std::fs::write(dir.0.join(name), "THM{hello}").unwrap();
    let identified = json(&run_in(&dir.0, &["-db", "--json", name]));
    assert!(identified["File Signatures"].is_null());
    assert_eq!(identified["Regexes"][name][0]["Matched"], "THM{hello}");
}

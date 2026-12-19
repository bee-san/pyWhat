//! The command line cases of tests/test_ranking.py: `--top` and `-k likely`. (The note on
//! stderr is in top_note_on_stderr; `--top` with `--interactive` is tested with the
//! interactive mode.)

use super::click::{run, TempDir};
use super::what;
use pywhat::ranking::likelihood_order;

const ETHEREUM: &str = "0x52908400098527886E0F7030069857D2E4169EE7";

/// stdout and stderr of `what args`, which must succeed.
fn run_apart(args: &[&str]) -> (String, String) {
    let (code, stdout, stderr) = what(args);
    assert_eq!(code, 0, "{args:?}: {stdout}{stderr}");
    (stdout, stderr)
}

fn json(args: &[&str]) -> serde_json::Value {
    serde_json::from_str(&run_apart(&[&["--json"], args].concat()).0).unwrap()
}

/// Every match of `--json` output, with its location.
fn located(json: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
    match json["Regexes"].as_object() {
        Some(regexes) => regexes
            .iter()
            .flat_map(|(location, matches)| {
                matches
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(move |m| (location.clone(), m.clone()))
            })
            .collect(),
        None => Vec::new(),
    }
}

fn matched_texts(output: &str) -> Vec<&str> {
    output
        .lines()
        .filter_map(|line| line.strip_prefix("Matched on: "))
        .collect()
}

/// The likelihood of a match of `--json` output: a match with its rarity and fragment.
fn likelihood(found: &serde_json::Value) -> (bool, f64) {
    let rarity = found["Regex Pattern"]["Rarity"].as_f64().unwrap();
    (found["Fragment"] == true && rarity < 1.0, -rarity)
}

#[test]
fn cli_top() {
    let (stdout, stderr) = run_apart(&["--top", "1", ETHEREUM]);
    assert_eq!(matched_texts(&stdout), [ETHEREUM]);
    assert!(stdout.contains("Ethereum (ETH) Wallet Address"));
    assert!(!stdout.contains("Phone Number"));
    let total = located(&json(&[ETHEREUM])).len();
    assert!(stderr.contains(&format!("Showing the 1 most likely of {total} matches.")));
}

#[test]
fn cli_top_percent() {
    let total = located(&json(&["fixtures/file"])).len();
    let top = json(&["--top", "5%", "fixtures/file"]);
    let matches = top["Regexes"]["file"].as_array().unwrap();
    assert_eq!(matches.len(), (total * 5).div_ceil(100));
    let mut sorted = matches.clone();
    sorted.sort_by(|a, b| likelihood(a).partial_cmp(&likelihood(b)).unwrap());
    assert_eq!(*matches, sorted);
}

#[test]
fn cli_top_json() {
    let (stdout, stderr) = run_apart(&["--top", "3", "--json", "fixtures"]);
    // Only the matches are on stdout
    let top: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(located(&top).len(), 3);
    // The most likely matches of all files
    let file = format!("{}file", std::path::MAIN_SEPARATOR);
    let locations: Vec<&String> = top["Regexes"].as_object().unwrap().keys().collect();
    assert_eq!(locations, [&file]);
    for found in top["Regexes"][&file].as_array().unwrap() {
        assert_eq!(found["Regex Pattern"]["Rarity"], 1.0);
    }
    assert!(stderr.contains("Showing the 3 most likely of"));
}

#[test]
fn cli_top_of_several_inputs() {
    // The most likely matches of all inputs (issue #171 added several inputs)
    let inputs = ["THM{hello}", ETHEREUM, "fixtures/test/file"];
    assert!(located(&json(&[&["--rarity", "0:"], &inputs[..]].concat())).len() > 3);
    let top = json(&[&["--rarity", "0:", "--top", "3"], &inputs[..]].concat());
    let regexes: Vec<(String, Vec<&str>)> = top["Regexes"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(location, matches)| {
            let matched = matches
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m["Matched"].as_str().unwrap())
                .collect();
            (location.clone(), matched)
        })
        .collect();
    // The input with the most likely match is first
    assert_eq!(
        regexes,
        [
            ("text".to_string(), vec!["THM{hello}", ETHEREUM]),
            ("fixtures/test/file".to_string(), vec!["https://google.com"]),
        ]
    );
}

#[test]
fn cli_top_and_key() {
    let top = json(&["--top", "5", "fixtures/file"]);
    let mut top = top["Regexes"]["file"].as_array().unwrap().clone();
    let by_name = json(&["--top", "5", "-k", "name", "fixtures/file"]);
    top.sort_by(|a, b| {
        a["Regex Pattern"]["Name"]
            .as_str()
            .cmp(&b["Regex Pattern"]["Name"].as_str())
    });
    assert_eq!(by_name["Regexes"]["file"].as_array().unwrap(), &top);
}

#[test]
fn cli_top_without_matches() {
    let (stdout, stderr) = run_apart(&["--top", "10", "nothing to see here"]);
    assert!(stdout.contains("Nothing found!"));
    assert_eq!(stderr, "");
}

#[test]
fn cli_top_of_all_matches() {
    // Nothing is left out, and the output is the same as without --top (the matches of
    // --top 100000 are most likely first)
    let expected = json(&["fixtures"]);
    for top in ["all", "100000"] {
        let (stdout, stderr) = run_apart(&["--top", top, "--json", "fixtures"]);
        assert_eq!(stderr, "");
        let found: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        if top == "all" {
            assert_eq!(found, expected);
        } else {
            assert_eq!(located(&found).len(), located(&expected).len());
        }
    }
}

#[test]
fn cli_invalid_top() {
    for top in ["0", "150%", "abc"] {
        let (code, stdout, _) = what(&["--top", top, "THM{hello}"]);
        assert_eq!(code, 1);
        assert!(stdout.contains(&format!("Invalid top '{top}'")), "{stdout}");
    }
}

#[test]
fn cli_likely_key() {
    let output = run(&["-k", "likely", "--format", "%n", ETHEREUM]);
    assert_eq!(output.lines().next(), Some("Ethereum (ETH) Wallet Address"));
}

#[test]
fn cli_default_order_is_unchanged() {
    // Without --top or --key, the matches are in the order they were found
    let found = pywhat::Identifier::default()
        .with_filter(pywhat::Filter::default())
        .with_boundaryless_filter(pywhat::Filter::default())
        .identify(ETHEREUM);
    let names: Vec<&str> = found.iter().map(|m| m.regex.name.as_str()).collect();
    let output = run(&["--format", "%n", ETHEREUM]);
    assert_eq!(output.lines().collect::<Vec<_>>(), names);
    // And -k likely sorts them like likelihood()
    let mut sorted = found.clone();
    sorted.sort_by(likelihood_order);
    let output = run(&["-k", "likely", "--format", "%n", ETHEREUM]);
    let sorted: Vec<&str> = sorted.iter().map(|m| m.regex.name.as_str()).collect();
    assert_eq!(output.lines().collect::<Vec<_>>(), sorted);
}

#[test]
fn cli_sorting_without_matches() {
    assert!(run(&["-k", "rarity", "nothing to see here"]).contains("Nothing found!"));
}

#[test]
fn cli_sorting_every_file() {
    let dir = TempDir::new("sorting");
    for name in ["a.txt", "b.txt"] {
        std::fs::write(
            dir.0.join(name),
            "THM{hello} github@skerritt.blog 10.0.0.1\n",
        )
        .unwrap();
    }
    std::fs::write(dir.0.join("z.txt"), "nothing to see here\n").unwrap();
    let output = run(&["-k", "name", "--format", "%n", &dir.0.to_string_lossy()]);
    let found: Vec<&str> = output.lines().collect();
    assert_eq!(found.len() % 2, 0);
    let half = found.len() / 2;
    let mut sorted = found[..half].to_vec();
    sorted.sort_unstable();
    assert_eq!(found[..half], sorted);
    assert_eq!(found[half..], found[..half]);
}

#[test]
fn cli_help() {
    let output = run(&["--help"]);
    assert!(output.contains("--top N"));
    assert!(output.contains("Top matches:"));
    assert!(output.contains("likely - Sort the most likely matches first"));
}

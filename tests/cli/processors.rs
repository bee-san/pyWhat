//! The command line cases of tests/test_processors.py and tests/test_maps.py: the dates of
//! Unix timestamps, `-dp` and `--map`. (`--verify` is tested with a fake Google in
//! src/cli/cli_tests.rs; the interactive mode with its own tests.)

use super::click::{run, run_with, words, TempDir};
use super::what;

const TIMESTAMPS: [&str; 4] = ["--rarity", "0:", "--include", "UNIX Timestamp"];
const DATE: &str = "Date: November 16, 2021 8:05:19 PM UTC";
const COORDINATES: &str = "52.6169586, -1.9779857";
const COORDS_AND_TIMESTAMPS: [&str; 4] = ["--rarity", "0:", "--include", "Coords,UNIX Timestamp"];
const NAME: &str = "Latitude & Longitude Coordinates";
const GOOGLE_URL: &str = "https://www.google.com/maps/place/";
const GOOGLE_LINK: &str = "https://www.google.com/maps/place/52.6169586,-1.9779857";
const OSM_URL: &str = "https://www.openstreetmap.org/search?query=";
const OSM_LINK: &str = "https://www.openstreetmap.org/search?query=52.6169586,-1.9779857";
const WALLET: &str = "rBPAQmwMrt7FDDPNyjwFgwSqbWZPf6SLkk";

/// The description of the regex called `name` in the regex files.
fn description(name: &str) -> String {
    pywhat::regexes()
        .iter()
        .find(|entry| entry.name == name)
        .unwrap()
        .description
        .clone()
        .unwrap()
}

fn json(output: &str) -> serde_json::Value {
    serde_json::from_str(output).unwrap()
}

/// The description of each regex that matched in the text, in `--json` output.
fn descriptions(output: &str) -> Vec<(String, serde_json::Value)> {
    json(output)["Regexes"]["text"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            let pattern = &m["Regex Pattern"];
            (
                pattern["Name"].as_str().unwrap().to_string(),
                pattern["Description"].clone(),
            )
        })
        .collect()
}

// tests/test_processors.py

#[test]
fn cli_adds_dates_to_unix_timestamps() {
    let output = words(&run(&[&TIMESTAMPS[..], &["1637093119"]].concat()));
    for name in ["Unix Timestamp", "Recent Unix Timestamp"] {
        let expected = format!("Name: {name} Description: {}. {DATE}", description(name));
        assert!(output.contains(&expected), "{output}");
    }
}

#[test]
fn cli_fractional_unix_timestamp() {
    let output = words(&run(&[&TIMESTAMPS[..], &["1637093119.558717"]].concat()));
    assert!(output.contains("Matched on: 1637093119.558717"));
    assert!(output.contains("Date: November 16, 2021 8:05:19.558717 PM UTC"));
}

#[test]
fn cli_json() {
    let output = run(&[&["--json"][..], &TIMESTAMPS, &["1637093119"]].concat());
    let expected = format!("{}. {DATE}", description("Unix Timestamp"));
    assert!(descriptions(&output)
        .iter()
        .any(|(name, description)| name == "Unix Timestamp" && *description == expected.as_str()));
}

#[test]
fn cli_format() {
    let output = words(&run(&[
        &["--format", "%n: %d"][..],
        &TIMESTAMPS,
        &["1637093119"],
    ]
    .concat()));
    let expected = format!("Unix Timestamp: {}. {DATE}", description("Unix Timestamp"));
    assert!(output.contains(&expected), "{output}");
}

#[test]
fn cli_disable_processing() {
    for flag in ["-dp", "--disable-processing"] {
        let args = [&[flag][..], &TIMESTAMPS, &["1637093119"]].concat();
        let output = words(&run(&args));
        assert!(output.contains("Name: Unix Timestamp"));
        assert!(!output.contains("Date:"));
        let output = run(&[&["--json"][..], &args].concat());
        let found = descriptions(&output);
        for name in ["Unix Timestamp", "Recent Unix Timestamp"] {
            let (_, found) = found.iter().find(|(n, _)| n == name).unwrap();
            assert_eq!(*found, description(name).as_str(), "{flag} {name}");
        }
    }
}

#[test]
fn cli_help() {
    // Of tests/test_processors.py, tests/test_maps.py and tests/test_google_api_key.py
    let output = words(&run(&["--help"]));
    for expected in [
        "-dp, --disable-processing",
        "Processing:",
        "--map [google|osm]",
        "Maps:",
        "--verify",
        "Verification:",
        "sends the keys to the services",
    ] {
        assert!(output.contains(expected), "{expected}");
    }
}

// tests/test_maps.py

/// `what args` in a wide terminal, so that the links are not folded.
fn run_wide(args: &[&str]) -> String {
    run_with(args, &[("COLUMNS", "200")])
}

#[test]
fn cli_links_to_google_maps() {
    for args in [&[][..], &["--map", "google"], &["--map", "GOOGLE"]] {
        let output = words(&run_wide(&[args, &["-db", COORDINATES]].concat()));
        assert!(output.contains(&format!("Link: {GOOGLE_LINK}")), "{args:?}");
        assert!(!output.contains("openstreetmap"));
    }
}

#[test]
fn cli_map_osm() {
    for value in ["osm", "OSM", "Osm"] {
        let output = words(&run_wide(&["--map", value, "-db", COORDINATES]));
        assert!(
            output.contains(&format!("Name: {NAME} Link: {OSM_LINK}")),
            "{value}"
        );
        assert!(!output.contains("google"));
    }
}

#[test]
fn cli_map_format() {
    // %l used to keep the space of the match
    for (args, link) in [(&[][..], GOOGLE_LINK), (&["--map", "osm"], OSM_LINK)] {
        let output = run_wide(&[args, &["-db", "--format", "%l", COORDINATES]].concat());
        assert_eq!(output.trim(), link);
    }
}

#[test]
fn cli_map_format_degrees() {
    let output = run_wide(&[
        "--map",
        "osm",
        "-db",
        "--format",
        "%l",
        "N 32\u{b0} 53.733 W 096\u{b0} 48.358",
    ]);
    assert_eq!(
        output.trim(),
        format!("{OSM_URL}N32%C2%B053.733W096%C2%B048.358")
    );
}

#[test]
fn cli_map_json() {
    let output = json(&run_wide(&["--map", "osm", "-db", "--json", COORDINATES]));
    let regex = &output["Regexes"]["text"][0]["Regex Pattern"];
    assert_eq!(regex["Name"], NAME);
    assert_eq!(regex["URL"], OSM_URL);
    assert_eq!(regex["Link"], OSM_LINK);
    let output = json(&run_wide(&["-db", "--json", COORDINATES]));
    let regex = &output["Regexes"]["text"][0]["Regex Pattern"];
    assert_eq!(regex["URL"], GOOGLE_URL);
    assert!(regex.get("Link").is_none());
}

#[test]
fn cli_map_pretty() {
    let output = run_wide(&["--map", "osm", "-db", "--format", "pretty", COORDINATES]);
    assert!(output.contains(OSM_LINK));
    assert!(!output.contains("google"));
}

#[test]
fn cli_map_file() {
    let dir = TempDir::new("map-file");
    let path = dir.path("coordinates.txt");
    std::fs::write(
        &path,
        format!("The meeting point is at {COORDINATES} tomorrow.\n"),
    )
    .unwrap();
    let output = words(&run_wide(&["--map", "osm", &path]));
    assert!(output.contains(&format!("Link: {OSM_LINK}")));
}

#[test]
fn cli_map_multiple_inputs() {
    let output = words(&run_wide(&["--map", "osm", "-db", COORDINATES, WALLET]));
    assert!(output.contains(&format!("Link: {OSM_LINK}")));
    assert!(output.contains(&format!("Link: https://xrpscan.com/account/{WALLET}")));
}

#[test]
fn cli_map_stream() {
    let output = words(&run_wide(&["--stream", "--map", "osm", "-db", COORDINATES]));
    assert!(output.contains(&format!("Name: {NAME} Link: {OSM_LINK}")));
    assert!(!output.contains("google"));
}

#[test]
fn cli_map_stream_json() {
    let output = run_wide(&["--stream", "--json", "--map", "osm", "-db", COORDINATES]);
    let regexes: Vec<(String, String)> = output
        .lines()
        .flat_map(|line| {
            json(line)["Regexes"]["text"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| {
                    let pattern = &m["Regex Pattern"];
                    (
                        pattern["Name"].as_str().unwrap().to_string(),
                        pattern["Link"].as_str().unwrap().to_string(),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(regexes, [(NAME.to_string(), OSM_LINK.to_string())]);
}

#[test]
fn cli_map_keeps_the_default_processors() {
    let options = [&["--map", "osm"][..], &COORDS_AND_TIMESTAMPS].concat();
    let output = words(&run_wide(&[&options[..], &[COORDINATES]].concat()));
    assert!(output.contains(&format!("Link: {OSM_LINK}")));
    let output = words(&run_wide(&[&options[..], &["1637093119"]].concat()));
    assert!(output.contains(DATE));
}

#[test]
fn cli_map_with_disable_processing() {
    for flag in ["-dp", "--disable-processing"] {
        let args = [
            &[flag, "--map", "osm"][..],
            &COORDS_AND_TIMESTAMPS,
            &[COORDINATES, "1637093119"],
        ]
        .concat();
        let output = words(&run_wide(&args));
        // The map is asked for, so it is kept, but nothing else is processed
        assert!(output.contains(&format!("Link: {OSM_LINK}")));
        assert!(output.contains("Name: Unix Timestamp"));
        assert!(!output.contains("Date:"));
    }
}

#[test]
fn cli_map_invalid() {
    let (code, stdout, stderr) = what(&["--map", "bing", COORDINATES]);
    assert_eq!(code, 2);
    assert!(format!("{stdout}{stderr}").contains("Invalid value for '--map'"));
}

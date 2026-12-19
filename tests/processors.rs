//! Processing of matches after a regex found them (issue #115) and the dates of Unix
//! timestamps (issue #234), like tests/test_processors.py, and the literal substitutions of
//! exploits and the order of MAC vendors of tests/test_literal_output.py. The dates
//! themselves, `processors_by_name()` and `run_processors()` are unit tests in
//! src/processors.rs and src/identify.rs.

use pywhat::processors::{BitcoinAddress, UnixTimestamp, Validator};
use pywhat::{default_processors, regexes, Filter, Identifier, Match, Processor, RegexEntry};
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// The date of 1637093119 (issue #234).
const DATE: &str = "Date: November 16, 2021 8:05:19 PM UTC";
const URL: &str = "Uniform Resource Locator (URL)";
const THM: &str = "TryHackMe Flag Format";

fn entry(name: &str) -> &'static RegexEntry {
    regexes().iter().find(|entry| entry.name == name).unwrap()
}

/// The description of the regex called `name` in the regex files.
fn description(name: &str) -> String {
    entry(name).description.clone().unwrap_or_default()
}

/// Unix timestamps, which have a rarity of 0.
fn timestamps() -> Filter {
    Filter::new(Some(&["UNIX Timestamp"]), &[], 0.0, 1.0).unwrap()
}

/// The description of the last match of the regex called `name`.
fn description_of(found: &[Match], name: &str) -> Option<String> {
    found
        .iter()
        .rev()
        .find(|m| m.regex.name == name)
        .map(|m| m.description.clone().unwrap_or_default())
}

fn matched(found: &[Match], name: &str) -> Vec<String> {
    found
        .iter()
        .filter(|m| m.regex.name == name)
        .map(|m| m.matched.clone())
        .collect()
}

fn names(found: &[Match]) -> HashSet<String> {
    found.iter().map(|m| m.regex.name.clone()).collect()
}

/// A match of the regex called `name`, as `timestamp_match()` makes one.
fn timestamp_match(matched: &str, name: &str, description: Option<&str>) -> Match {
    Match {
        matched: matched.to_string(),
        regex: entry(name),
        description: description.map(str::to_string),
        exploit: None,
        url: None,
        link: None,
        rarity: 0.0,
        tags: vec!["UNIX Timestamp".into(), "Timestamp".into(), "UNIX".into()],
        fragment: false,
        start: 0,
        end: matched.len(),
        extension: None,
    }
}

// UnixTimestamp

#[test]
fn unix_timestamp_processor() {
    for (matched, name, date) in [
        ("1637093119", "Unix Timestamp", DATE),
        ("1637093119", "Recent Unix Timestamp", DATE),
        (
            "1637093119.558717",
            "Unix Timestamp",
            "Date: November 16, 2021 8:05:19.558717 PM UTC",
        ),
        (
            "1637093119558",
            "Unix Millisecond Timestamp",
            "Date: November 16, 2021 8:05:19.558 PM UTC",
        ),
        (
            "1637093119558",
            "Recent Unix Millisecond Timestamp",
            "Date: November 16, 2021 8:05:19.558 PM UTC",
        ),
        (
            "94694400",
            "Unix Timestamp",
            "Date: January 1, 1973 12:00:00 AM UTC",
        ),
    ] {
        let processed = UnixTimestamp
            .process(timestamp_match(matched, name, Some("A timestamp")))
            .unwrap();
        assert_eq!(processed.matched, matched);
        assert_eq!(
            processed.description.unwrap(),
            format!("A timestamp. {date}")
        );
    }
}

#[test]
fn unix_timestamp_processor_without_description() {
    let processed = UnixTimestamp
        .process(timestamp_match("1637093119", "Unix Timestamp", None))
        .unwrap();
    assert_eq!(processed.description.as_deref(), Some(DATE));
}

#[test]
fn unix_timestamp_processor_keeps_matches_that_are_not_dates() {
    // After the year 9999, there is no date
    let found = timestamp_match(
        "99999999999999999999",
        "Unix Timestamp",
        Some("A timestamp"),
    );
    let processed = UnixTimestamp.process(found.clone()).unwrap();
    assert_eq!(processed.matched, found.matched);
    assert_eq!(processed.description, found.description);
}

#[test]
fn processor_names_are_regexes_in_the_database() {
    let regex_names: HashSet<&str> = regexes().iter().map(|e| e.name.as_str()).collect();
    for processor in default_processors() {
        assert!(!processor.names().is_empty());
        for name in processor.names() {
            assert!(
                regex_names.contains(name),
                "a processor processes '{name}', which is not the name of a regex"
            );
        }
    }
}

#[test]
fn default_processors_are_the_three_processors() {
    // UnixTimestamp, BitcoinAddress and Validator, in this order
    let names: Vec<Vec<String>> = default_processors()
        .iter()
        .map(|p| p.names().iter().map(|n| n.to_string()).collect())
        .collect();
    let expected: Vec<Vec<String>> = [
        UnixTimestamp.names(),
        BitcoinAddress.names(),
        Validator::new().names(),
    ]
    .iter()
    .map(|names| names.iter().map(|n| n.to_string()).collect())
    .collect();
    assert_eq!(names, expected);
}

// Identifier

#[test]
fn identify_adds_dates_to_unix_timestamps() {
    let identifier = Identifier::default().with_filter(timestamps());
    for (text, name, date) in [
        ("1637093119", "Unix Timestamp", DATE),
        ("1637093119", "Recent Unix Timestamp", DATE),
        (
            "1637093119.558717",
            "Unix Timestamp",
            "Date: November 16, 2021 8:05:19.558717 PM UTC",
        ),
        (
            "1637093119.558717",
            "Recent Unix Timestamp",
            "Date: November 16, 2021 8:05:19.558717 PM UTC",
        ),
        (
            "1637093119558",
            "Unix Millisecond Timestamp",
            "Date: November 16, 2021 8:05:19.558 PM UTC",
        ),
        (
            "1637093119558",
            "Recent Unix Millisecond Timestamp",
            "Date: November 16, 2021 8:05:19.558 PM UTC",
        ),
        (
            "94694400",
            "Unix Timestamp",
            "Date: January 1, 1973 12:00:00 AM UTC",
        ),
    ] {
        let found = identifier.identify(text);
        assert_eq!(
            description_of(&found, name),
            Some(format!("{}. {date}", description(name))),
            "{text} {name}"
        );
        // The fraction of a second is part of the match (issue #234)
        assert_eq!(matched(&found, name), [text]);
    }
}

#[cfg(feature = "files")]
#[test]
fn identify_adds_dates_to_timestamps_in_files() {
    use pywhat::{InputOptions, Key};
    let files = InputOptions {
        only_text: false,
        include_filenames: false,
    };
    let found = Identifier::default()
        .with_filter(timestamps())
        .identify_inputs(&["fixtures/file".to_string()], files, Key::None, false)
        .located_matches();
    let find = |text: &str, name: &str| {
        found
            .iter()
            .find(|(_, m)| m.matched == text && m.regex.name == name)
            .map(|(_, m)| m.description.clone().unwrap())
            .unwrap()
    };
    assert_eq!(
        find("1234567890", "Unix Timestamp"),
        format!(
            "{}. Date: February 13, 2009 11:31:30 PM UTC",
            description("Unix Timestamp")
        )
    );
    assert_eq!(
        find("12345678902", "Unix Millisecond Timestamp"),
        format!(
            "{}. Date: May 23, 1970 9:21:18.902 PM UTC",
            description("Unix Millisecond Timestamp")
        )
    );
}

#[test]
fn identify_uses_default_processors() {
    // test_regex_identifier_uses_default_processors
    let found = Identifier::default()
        .with_filter(timestamps())
        .identify("1637093119");
    assert_eq!(matched(&found, "Unix Timestamp"), ["1637093119"]);
    for m in &found {
        assert!(m.description.as_deref().unwrap().ends_with(DATE));
    }
}

#[test]
fn disable_processing() {
    let found = Identifier::default()
        .with_filter(timestamps())
        .with_processors(vec![])
        .identify("1637093119");
    for name in ["Unix Timestamp", "Recent Unix Timestamp"] {
        assert_eq!(description_of(&found, name), Some(description(name)));
    }
    assert_eq!(matched(&found, "Unix Timestamp"), ["1637093119"]);
    assert!(found
        .iter()
        .all(|m| !m.description.as_deref().unwrap_or("").contains("Date:")));
}

/// The example of issue #115: filters out the URLs of a site.
struct UrlProcessor;

impl Processor for UrlProcessor {
    fn names(&self) -> &[&str] {
        &[URL]
    }

    fn process(&self, found: Match) -> Option<Match> {
        (!found.matched.contains("trashurl.it")).then_some(found)
    }
}

/// Filters out every match of its regexes.
struct DropAll(&'static str);

impl Processor for DropAll {
    fn names(&self) -> &[&str] {
        std::slice::from_ref(&self.0)
    }

    fn process(&self, _: Match) -> Option<Match> {
        None
    }
}

#[test]
fn custom_processor_filters_out_matches() {
    let text = "https://trashurl.it/page https://skerritt.blog";
    let identifier = Identifier::default().with_boundaryless_filter(Filter::default());
    assert_eq!(
        matched(&identifier.identify(text), URL),
        ["https://trashurl.it/page", "https://skerritt.blog"]
    );
    let identifier = identifier.with_processors(vec![Box::new(UrlProcessor)]);
    assert_eq!(
        matched(&identifier.identify(text), URL),
        ["https://skerritt.blog"]
    );
}

#[test]
fn custom_processor_with_the_default_processors() {
    let every_rarity = Filter::default().with_min_rarity(0.0);
    let mut processors = default_processors();
    processors.push(Box::new(DropAll(URL)));
    let identifier = Identifier::default()
        .with_filter(every_rarity)
        .with_processors(processors);
    let unprocessed = identifier.clone().with_processors(vec![]);
    assert!(names(&unprocessed.identify("https://skerritt.blog")).contains(URL));
    assert!(!names(&identifier.identify("https://skerritt.blog")).contains(URL));
    let found = identifier.identify("1637093119");
    assert!(description_of(&found, "Unix Timestamp")
        .unwrap()
        .ends_with(DATE));
}

#[test]
fn processor_keeps_state_between_matches() {
    /// Filters out repeated flags.
    struct FirstOnly(Mutex<HashSet<String>>);
    impl Processor for FirstOnly {
        fn names(&self) -> &[&str] {
            &[THM]
        }
        fn process(&self, found: Match) -> Option<Match> {
            self.0
                .lock()
                .unwrap()
                .insert(found.matched.clone())
                .then_some(found)
        }
    }
    let identifier = Identifier::default()
        .with_processors(vec![Box::new(FirstOnly(Mutex::new(HashSet::new())))]);
    let mut found = Vec::new();
    for text in ["THM{a}", "THM{a}", "THM{b}", "THM{a}"] {
        found.extend(identifier.identify(text));
    }
    assert_eq!(matched(&found, THM), ["THM{a}", "THM{b}"]);
}

/// Changes the rarity of flags.
struct Rarity(f64);

impl Processor for Rarity {
    fn names(&self) -> &[&str] {
        &[THM]
    }

    fn process(&self, mut found: Match) -> Option<Match> {
        found.rarity = self.0;
        Some(found)
    }
}

#[test]
fn processor_changes_rarity() {
    let lowered = Identifier::default().with_processors(vec![Box::new(Rarity(0.05))]);
    // Below the default minimum rarity of 0.1, so it is filtered out
    assert!(!names(&lowered.identify("THM{hello}")).contains(THM));
    let every_rarity = lowered.with_filter(Filter::default().with_min_rarity(0.0));
    let rarities: Vec<f64> = every_rarity
        .identify("THM{hello}")
        .iter()
        .filter(|m| m.regex.name == THM)
        .map(|m| m.rarity)
        .collect();
    assert_eq!(rarities, [0.05]);
}

#[test]
fn processors_only_process_their_regexes() {
    struct Append(Arc<AtomicUsize>);
    impl Processor for Append {
        fn names(&self) -> &[&str] {
            &[URL]
        }
        fn process(&self, mut found: Match) -> Option<Match> {
            self.0.fetch_add(1, Ordering::SeqCst);
            found.description = Some(found.description.unwrap_or_default() + "!");
            Some(found)
        }
    }
    let calls = Arc::new(AtomicUsize::new(0));
    let found = Identifier::default()
        .with_processors(vec![Box::new(Append(calls.clone()))])
        .identify("THM{hello}");
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(description_of(&found, THM), Some(description(THM)));
}

#[cfg(feature = "files")]
#[test]
fn processors_are_used_for_every_file_of_a_directory() {
    use pywhat::{InputOptions, Key};
    use std::path::MAIN_SEPARATOR as SEP;
    let files = InputOptions {
        only_text: false,
        include_filenames: false,
    };
    let fixtures = ["fixtures".to_string()];
    let found = Identifier::default().identify_inputs(&fixtures, files, Key::None, false);
    for location in [format!("{SEP}file"), format!("{SEP}test{SEP}file")] {
        let matches = &found
            .regexes
            .iter()
            .find(|(l, _)| *l == location)
            .unwrap()
            .1;
        assert!(!matched(matches, URL).is_empty(), "{location}");
    }
    let found = Identifier::default()
        .with_processors(vec![Box::new(DropAll(URL))])
        .identify_inputs(&fixtures, files, Key::None, false);
    assert!(found
        .located_matches()
        .iter()
        .all(|(_, m)| m.regex.name != URL));
}

#[test]
fn processing_does_not_change_the_database() {
    /// Changes the tags and the description.
    struct Tagger;
    impl Processor for Tagger {
        fn names(&self) -> &[&str] {
            &[THM]
        }
        fn process(&self, mut found: Match) -> Option<Match> {
            found.tags.push("Checked".into());
            found.description = Some("Checked".into());
            Some(found)
        }
    }
    let before = (entry(THM).tags.clone(), entry(THM).description.clone());
    let identifier = Identifier::default().with_processors(vec![Box::new(Tagger)]);
    for _ in 0..2 {
        let found = identifier.identify("THM{hello}");
        let flag = found.iter().find(|m| m.regex.name == THM).unwrap();
        assert_eq!(flag.tags.iter().filter(|t| *t == "Checked").count(), 1);
        assert_eq!(flag.description.as_deref(), Some("Checked"));
    }
    Identifier::default()
        .with_filter(timestamps())
        .identify("1637093119");
    assert_eq!(
        (entry(THM).tags.clone(), entry(THM).description.clone()),
        before
    );
    assert!(!entry("Unix Timestamp")
        .description
        .as_deref()
        .unwrap_or("")
        .contains("Date:"));
}

// tests/test_literal_output.py

#[test]
fn exploit_substitutes_matches_literally() {
    // A backslash in a match was read as an escape: re.error: bad escape \q
    let twitter = "twitter\\q_api_secret = \"L8qq9PZyRg6ieKGEKhZolGC0vJWLw8iEJ88DRdyOg\"";
    let found = Identifier::default().identify(twitter);
    assert!(found
        .iter()
        .filter_map(|m| m.exploit.as_deref())
        .any(|exploit| exploit.contains(twitter)));
}

#[cfg(feature = "mac-vendors")]
#[test]
fn mac_vendors_longest_prefix_first() {
    let found = Identifier::default().identify("24:15:10:C0:00:00");
    assert!(found.iter().any(|m| m.description.as_deref()
        == Some("Vendor(s): Shenzhen Xtooltech Co, Ltd, Ieee Registration Authority")));
}

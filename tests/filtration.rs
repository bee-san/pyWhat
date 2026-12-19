//! Filters (`Filter`, Python's `Filter` and `Distribution`), like tests/test_filtration.py:
//! the regexes that a filter selects by tags, names and rarity. The tags and rarities that
//! `and` and `or` give are unit tests in src/filter.rs.

use pywhat::{regexes, tags, Filter, RegexEntry};

fn filter(tags: Option<&[&str]>, exclude: &[&str], min: f64, max: f64) -> Filter {
    Filter::new(tags, exclude, min, max).unwrap()
}

fn has_tag(entry: &RegexEntry, tag: &str) -> bool {
    entry.tags.iter().any(|t| t == tag)
}

fn names_of(filter: &Filter) -> Vec<&'static str> {
    filter
        .regexes()
        .into_iter()
        .map(|entry| entry.name.as_str())
        .collect()
}

/// Every regex with a rarity in `min..=max` that `wanted` accepts is in `filter`.
fn assert_has_every(filter: &Filter, min: f64, max: f64, wanted: impl Fn(&RegexEntry) -> bool) {
    let selected = filter.regexes();
    for entry in regexes() {
        if min <= entry.rarity && entry.rarity <= max && wanted(entry) {
            assert!(
                selected.iter().any(|e| e.index == entry.index),
                "{}",
                entry.name
            );
        }
    }
}

#[test]
fn tags_exclude_tags_and_rarities() {
    // test_distribution2 and test_filter3
    let dist = filter(Some(&["Networking"]), &["Identifiers"], 0.3, 0.8);
    assert_has_every(&dist, 0.3, 0.8, |entry| {
        has_tag(entry, "Networking") && !has_tag(entry, "Identifiers")
    });
    for entry in dist.regexes() {
        assert!((0.3..=0.8).contains(&entry.rarity), "{}", entry.name);
        assert!(!has_tag(entry, "Identifiers"), "{}", entry.name);
    }
}

#[test]
fn and_selects_the_regexes_of_both() {
    // test_distribution3 and test_distribution4
    let first = filter(Some(&["Networking"]), &["Identifiers"], 0.3, 1.0);
    let second = filter(None, &["Media"], 0.4, 0.8);
    for both in [first.and(&second), second.and(&first)] {
        assert_has_every(&both, 0.4, 0.8, |entry| has_tag(entry, "Networking"));
        assert_eq!((both.min_rarity(), both.max_rarity()), (0.4, 0.8));
    }
}

#[test]
fn or_selects_the_regexes_of_either() {
    // test_distribution5 and test_distribution6
    let first = filter(Some(&["Networking"]), &["Identifiers"], 0.3, 1.0);
    let second = filter(None, &["Media"], 0.4, 0.8);
    for either in [first.or(&second), second.or(&first)] {
        assert_has_every(&either, 0.3, 1.0, |entry| {
            !has_tag(entry, "Identifiers") && !has_tag(entry, "Media")
        });
        assert_eq!((either.min_rarity(), either.max_rarity()), (0.3, 1.0));
    }
}

#[test]
fn filter_by_names() {
    // Names and alternative names work like tags (issue #184), whatever their case
    let dist = filter(
        Some(&["DOGE Wallet", "ethereum (eth) wallet address"]),
        &[],
        0.0,
        1.0,
    );
    let mut names = names_of(&dist);
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "Dogecoin (DOGE) Wallet Address",
            "Ethereum (ETH) Wallet Address"
        ]
    );
    let dist = filter(Some(&["Cryptocurrency Wallet"]), &["XRP Wallet"], 0.1, 1.0);
    assert!(!names_of(&dist).contains(&"Ripple (XRP) Wallet Address"));
    assert!(names_of(&dist).contains(&"Ethereum (ETH) Wallet Address"));
}

#[test]
fn invalid_names() {
    let error = Filter::new(Some(&["Not A Name"]), &[], 0.1, 1.0).unwrap_err();
    assert_eq!(error.0.to_lowercase(), "not a name");
    assert!(Filter::new(None, &["Networking", "ETH Walet"], 0.1, 1.0).is_err());
}

#[test]
fn tags_find_the_same_regexes() {
    // Names that are tags too, such as "Email Address", are tags of their regex
    // (tests/regex_database.rs), so tags find what they used to
    let all = regexes();
    for tag in tags() {
        let with_tag: Vec<usize> = all
            .iter()
            .filter(|entry| has_tag(entry, tag))
            .map(|entry| entry.index)
            .collect();
        let without_tag: Vec<usize> = all
            .iter()
            .filter(|entry| !has_tag(entry, tag))
            .map(|entry| entry.index)
            .collect();
        let indices = |filter: Filter| -> Vec<usize> {
            filter.regexes().iter().map(|entry| entry.index).collect()
        };
        assert_eq!(
            indices(filter(Some(&[tag]), &[], 0.0, 1.0)),
            with_tag,
            "{tag}"
        );
        assert_eq!(
            indices(filter(None, &[tag], 0.0, 1.0)),
            without_tag,
            "{tag}"
        );
    }
}

#[test]
fn and_with_names_selects_the_regex() {
    // test_and_with_names: two names of the same regex
    let both = filter(Some(&["ETH Wallet", "ARN"]), &[], 0.1, 1.0).and(&filter(
        Some(&["Ethereum (ETH) Wallet Address"]),
        &[],
        0.1,
        1.0,
    ));
    assert_eq!(names_of(&both), ["Ethereum (ETH) Wallet Address"]);
}

// What the Python package's Filter asks of a filter (py/src/filter.rs)

#[test]
fn contains_labels_of_a_changed_regex() {
    // `regex in filter` for a regex dict that a processor changed: its own tags and rarity
    let networking = filter(Some(&["Networking"]), &["IPv4"], 0.1, 1.0);
    let name = "Internet Protocol (IP) Address Version 6";
    assert!(networking.contains_labels(0.5, &["Networking"], &[name]));
    assert!(!networking.contains_labels(0.05, &["Networking"], &[name]));
    assert!(!networking.contains_labels(0.5, &["Networking", "IPv4"], &[name]));
    assert!(!networking.contains_labels(0.5, &["Finance"], &["Not a name"]));
    // A name counts like a tag, case-insensitively
    assert!(networking.contains_labels(0.5, &[], &["networking"]));
    // Every tag: anything with one of the database's tags
    let every = Filter::default();
    assert!(every.contains_labels(0.5, &["Finance"], &[]));
    assert!(!every.contains_labels(0.5, &["Not a tag"], &["Not a name"]));
}

#[test]
fn included_and_excluded_tags() {
    let f = filter(Some(&["Networking", "BTC Wallet"]), &["IPv4"], 0.1, 1.0);
    let mut included = f.included_tags().unwrap();
    included.sort_unstable();
    assert_eq!(included, ["btc wallet", "networking"]);
    assert_eq!(f.excluded_tags(), ["ipv4"]);
    assert_eq!(Filter::default().included_tags(), None);
    assert!(Filter::default().excluded_tags().is_empty());
    assert!(tags()
        .iter()
        .all(|tag| Filter::default().contains_labels(1.0, &[tag], &[])));
}

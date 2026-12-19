//! Sorting the matches and showing the most likely ones (`--top`, `-k likely`), like the
//! library tests of tests/test_ranking.py. Parsing tops, `select()`, `inside_word()` and
//! `mark_fragments()` are unit tests in src/ranking.rs and src/identify.rs; the command line
//! is tested in tests/cli/ranking.rs.

use pywhat::ranking::{likelihood_order, sort_matches, top_matches};
use pywhat::{regexes, Filter, Identifier, Key, Match, RegexEntry, Top};

const ETHEREUM: &str = "0x52908400098527886E0F7030069857D2E4169EE7";

fn entry(name: &str) -> &'static RegexEntry {
    regexes().iter().find(|entry| entry.name == name).unwrap()
}

/// A match of the regex called `name`, with `rarity`, a fragment or not.
fn found(name: &str, rarity: f64, fragment: bool) -> Match {
    Match {
        matched: "x".into(),
        regex: entry(name),
        description: None,
        exploit: None,
        url: None,
        link: None,
        rarity,
        tags: Vec::new(),
        fragment,
        start: 0,
        end: 1,
        extension: None,
    }
}

fn names(matches: &[Match]) -> Vec<&str> {
    matches.iter().map(|m| m.regex.name.as_str()).collect()
}

fn boundaryless() -> Identifier {
    Identifier::default().with_boundaryless_filter(Filter::default())
}

#[test]
fn identify_marks_fragments() {
    let found = boundaryless().identify(ETHEREUM);
    let fragment = |name: &str| {
        found
            .iter()
            .find(|m| m.regex.name == name)
            .map(|m| m.fragment)
    };
    assert_eq!(fragment("Ethereum (ETH) Wallet Address"), Some(false));
    assert_eq!(fragment("MasterCard Number"), Some(true));
    // The digits in it are not a phone number (issue #240)
    assert_eq!(fragment("Phone Number"), None);
}

#[cfg(feature = "files")]
#[test]
fn fragments_of_each_text() {
    // A file is searched as several texts (e.g. its UTF-16 strings), the matches of one
    // text are not inside the matches of another one
    use pywhat::InputOptions;
    let texts = [
        "skerritt.blog".to_string(),
        "github@skerritt.blog".to_string(),
    ];
    let found = boundaryless().identify_inputs(&texts, InputOptions::default(), Key::None, false);
    let mut fragments: Vec<(String, bool)> = found
        .located_matches()
        .into_iter()
        .filter(|(_, m)| {
            ["Uniform Resource Locator (URL)", "Email Address"].contains(&m.regex.name.as_str())
        })
        .map(|(_, m)| (m.matched, m.fragment))
        .collect();
    fragments.sort();
    assert_eq!(
        fragments,
        [
            ("github@skerritt.blog".to_string(), false),
            ("skerritt.blog".to_string(), false),
            ("skerritt.blog".to_string(), true),
        ]
    );
}

#[test]
fn boundaries_mean_no_fragments() {
    // Without boundaryless mode, every match is a whole line
    let found = Identifier::default()
        .with_boundaryless_filter(Filter::new::<&str>(Some(&[]), &[], 0.1, 1.0).unwrap())
        .identify(ETHEREUM);
    assert!(names(&found).contains(&"Ethereum (ETH) Wallet Address"));
    assert!(found.iter().all(|m| !m.fragment));
}

#[test]
fn likelihood() {
    use std::cmp::Ordering::{Equal, Less};
    let order = |a: &Match, b: &Match| likelihood_order(a, b);
    let (a, b) = ("Email Address", "Phone Number");
    assert_eq!(order(&found(a, 0.7, false), &found(b, 0.5, false)), Less);
    // Fragments are less likely, unless their rarity is 1
    assert_eq!(order(&found(a, 0.3, false), &found(b, 0.5, true)), Less);
    assert_eq!(order(&found(a, 1.0, true), &found(b, 1.0, false)), Equal);
    assert_eq!(order(&found(a, 1.0, true), &found(b, 0.7, false)), Less);
}

#[test]
fn likely_key() {
    assert_eq!("likely".parse::<Key>(), Ok(Key::Likely));
    assert_eq!("LIKELY".parse::<Key>(), Ok(Key::Likely));
    let mut matches = vec![
        found("Phone Number", 0.5, true),
        found("Ethereum (ETH) Wallet Address", 0.3, false),
        found("TryHackMe Flag Format", 1.0, true),
        found("Turkish Identification Number", 0.2, true),
        found("Email Address", 0.5, false),
    ];
    sort_matches(&mut matches, Key::Likely, false);
    assert_eq!(
        names(&matches),
        [
            "TryHackMe Flag Format",
            "Email Address",
            "Ethereum (ETH) Wallet Address",
            "Phone Number",
            "Turkish Identification Number",
        ]
    );
}

#[cfg(feature = "files")]
#[test]
fn identify_with_likely_key() {
    use pywhat::InputOptions;
    let found = boundaryless().identify_inputs(
        &[ETHEREUM.to_string()],
        InputOptions::default(),
        Key::Likely,
        false,
    );
    assert_eq!(
        found.regexes[0].1[0].regex.name,
        "Ethereum (ETH) Wallet Address"
    );
}

#[test]
fn most_likely_first_is_stable() {
    let matches = [
        found("Email Address", 0.5, false),
        found("TryHackMe Flag Format", 1.0, false),
        found("Phone Number", 0.5, false),
        found("Ethereum (ETH) Wallet Address", 0.5, false),
    ];
    assert_eq!(
        names(&top_matches(&matches, &Top::Number(4))),
        [
            "TryHackMe Flag Format",
            "Email Address",
            "Phone Number",
            "Ethereum (ETH) Wallet Address"
        ]
    );
}

#[test]
fn top_is_all() {
    assert_eq!(Top::default(), Top::All);
    assert_ne!(Top::Number(1), Top::All);
    assert_ne!(Top::Percent("1".into()), Top::All);
}

/// `located_matches()`, `group_by_location()` and `top_matches()` of what
/// `identify_inputs` found (feature `files`).
#[cfg(feature = "files")]
mod located {
    use super::*;
    use pywhat::Identified;

    /// The matches of tests/test_ranking.py's FOUND: (location, name, rarity, fragment).
    fn identified() -> Identified {
        let a = |name, rarity, fragment| found(name, rarity, fragment);
        Identified {
            signatures: Vec::new(),
            regexes: vec![
                (
                    "/a".to_string(),
                    vec![
                        a("Email Address", 0.3, false),
                        a("Phone Number", 0.7, false),
                        a("UUID", 0.5, false),
                    ],
                ),
                (
                    "/b".to_string(),
                    vec![
                        a("TryHackMe Flag Format", 1.0, false),
                        a("Ethereum (ETH) Wallet Address", 0.5, true),
                    ],
                ),
            ],
        }
    }

    fn locations(identified: &Identified) -> Vec<(&str, Vec<&str>)> {
        identified
            .regexes
            .iter()
            .map(|(location, matches)| (location.as_str(), names(matches)))
            .collect()
    }

    #[test]
    fn located_matches() {
        let located: Vec<(String, String)> = identified()
            .located_matches()
            .into_iter()
            .map(|(location, m)| (location, m.regex.name.clone()))
            .collect();
        let pair = |l: &str, n: &str| (l.to_string(), n.to_string());
        assert_eq!(
            located,
            [
                pair("/a", "Email Address"),
                pair("/a", "Phone Number"),
                pair("/a", "UUID"),
                pair("/b", "TryHackMe Flag Format"),
                pair("/b", "Ethereum (ETH) Wallet Address"),
            ]
        );
        assert!(Identified::default().located_matches().is_empty());
    }

    #[test]
    fn top_matches_of_several_locations() {
        let identified = identified();
        let top = identified.top(&Top::Number(3), Key::None, false);
        // The location with the most likely match is first
        assert_eq!(
            locations(&top),
            [
                ("/b", vec!["TryHackMe Flag Format"]),
                ("/a", vec!["Phone Number", "UUID"]),
            ]
        );
        // identified is not changed
        assert_eq!(identified.located_matches().len(), 5);
        assert_eq!(
            locations(&identified.top(&Top::parse("40%").unwrap(), Key::None, false))[0],
            ("/b", vec!["TryHackMe Flag Format"])
        );
        let by_name = identified.top(&Top::Number(3), Key::Name, true);
        assert_eq!(locations(&by_name)[1], ("/a", vec!["UUID", "Phone Number"]));
        assert_eq!(
            identified.top(&Top::All, Key::None, false).to_json(),
            identified.to_json()
        );
    }

    #[test]
    fn top_matches_keep_the_file_signatures() {
        let mut identified = identified();
        let png = pywhat::files::check_magic_numbers("89504e470d0a1a0a").unwrap();
        identified.signatures.push(("/a".to_string(), png));
        let top = identified.top(&Top::Number(1), Key::None, false);
        assert_eq!(top.signatures.len(), 1);
        assert_eq!(top.signatures[0].0, "/a");
    }

    #[test]
    fn top_matches_without_matches() {
        let nothing = Identified::default();
        assert_eq!(
            nothing.top(&Top::Number(10), Key::None, false).to_json(),
            r#"{"File Signatures": null, "Regexes": null}"#
        );
    }
}

#[test]
fn top_matches_of_identify() {
    let found = boundaryless().identify(ETHEREUM);
    assert_eq!(
        names(&top_matches(&found, &Top::Number(1))),
        ["Ethereum (ETH) Wallet Address"]
    );
}

#[cfg(feature = "files")]
mod files {
    use super::*;
    use pywhat::InputOptions;
    use std::path::MAIN_SEPARATOR as SEP;

    const FILES: InputOptions = InputOptions {
        only_text: false,
        include_filenames: false,
    };

    #[test]
    fn top_matches_of_a_directory() {
        // The most likely matches of all files
        let found = Identifier::default().identify_inputs(
            &["fixtures".to_string()],
            FILES,
            Key::None,
            false,
        );
        assert_eq!(found.regexes.len(), 2);
        let mut all: Vec<(String, Match)> = found.located_matches();
        all.sort_by(|a, b| likelihood_order(&a.1, &b.1));
        let key = |(location, m): &(String, Match)| (location.clone(), m.start, m.regex.index);
        for top in [1, 5, all.len() - 1] {
            let mut shown: Vec<_> = found
                .top(&Top::Number(top), Key::None, false)
                .located_matches()
                .iter()
                .map(key)
                .collect();
            let mut expected: Vec<_> = all[..top].iter().map(key).collect();
            shown.sort();
            expected.sort();
            assert_eq!(shown, expected, "{top}");
        }
    }

    #[test]
    fn sorting_without_matches() {
        // Used to raise TypeError: 'NoneType' object is not subscriptable
        let found = Identifier::default().identify_inputs(
            &["nothing to see here".to_string()],
            InputOptions::default(),
            Key::Name,
            false,
        );
        assert_eq!(
            found.to_json(),
            r#"{"File Signatures": null, "Regexes": null}"#
        );
    }

    #[test]
    fn sorting_every_file() {
        // Only the matches of the last file used to be sorted, and if the last file (z.txt)
        // had none: KeyError
        for empty_file in [true, false] {
            let dir = std::env::temp_dir().join(format!(
                "pywhat-ranking-{empty_file}-{}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            for name in ["a.txt", "b.txt"] {
                std::fs::write(dir.join(name), "THM{hello} github@skerritt.blog 10.0.0.1\n")
                    .unwrap();
            }
            if empty_file {
                std::fs::write(dir.join("z.txt"), "nothing to see here\n").unwrap();
            }
            let found = boundaryless().identify_inputs(
                &[dir.to_string_lossy().into_owned()],
                FILES,
                Key::Name,
                false,
            );
            std::fs::remove_dir_all(&dir).unwrap();
            let locations: Vec<&str> = found.regexes.iter().map(|(l, _)| l.as_str()).collect();
            assert_eq!(locations, [format!("{SEP}a.txt"), format!("{SEP}b.txt")]);
            for (_, matches) in &found.regexes {
                let names = names(matches);
                let mut sorted = names.clone();
                sorted.sort_unstable();
                assert_eq!(names, sorted);
                assert!(matches.len() > 2);
            }
        }
    }
}

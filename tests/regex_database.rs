//! The rules of the regex files, like tests/test_regex_database.py: the format of the
//! names, tags, regexes, rarities and examples, as written in `pywhat/Data/regex.json` and
//! `pywhat/Data/regexes/*.json` and as loaded. (Every regex having valid examples, and
//! every example matching, is checked by tests/examples.rs; joining lists of regexes and
//! of example parts by unit tests in src/data.rs.)

use pywhat::{regexes, split_tags, tags, Filter, Identifier};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::Path;

/// The regex files, in the order in which they are loaded (`regex_files()`).
fn regex_files() -> Vec<String> {
    let source = std::fs::read_to_string("src/data.rs").unwrap();
    let mut files = vec!["regex.json".to_string()];
    for part in source
        .split("include_str!(\"../pywhat/Data/regexes/")
        .skip(1)
    {
        let name = &part[..part.find(".json\")").unwrap()];
        files.push(format!("regexes/{name}.json"));
    }
    files
}

/// The regexes as written in the files.
fn raw_database() -> Vec<(String, Map<String, Value>)> {
    let mut entries = Vec::new();
    for path in regex_files() {
        let text = std::fs::read_to_string(format!("pywhat/Data/{path}")).unwrap();
        let file: Vec<Map<String, Value>> = serde_json::from_str(&text).unwrap();
        entries.extend(file.into_iter().map(|entry| (path.clone(), entry)));
    }
    entries
}

fn lower(text: &str) -> String {
    text.to_lowercase()
}

#[test]
fn area_files_are_the_listed_areas() {
    // Every file in pywhat/Data/regexes is loaded, in the order of REGEX_AREAS
    let mut on_disk: Vec<String> = std::fs::read_dir("pywhat/Data/regexes")
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    on_disk.sort_unstable();
    let mut listed: Vec<String> = regex_files()[1..]
        .iter()
        .map(|path| {
            Path::new(path)
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        listed,
        ["crypto", "cloud", "ctf", "network", "ids", "files", "social"]
    );
    listed.sort_unstable();
    assert_eq!(on_disk, listed);
}

#[test]
fn every_regex_file_is_a_list() {
    for path in regex_files() {
        let text = std::fs::read_to_string(format!("pywhat/Data/{path}")).unwrap();
        let file: Value = serde_json::from_str(&text).unwrap();
        assert!(file.is_array(), "{path}");
    }
}

#[test]
fn name_capitalization() {
    // The alternative names too
    for entry in regexes() {
        for name in entry.names() {
            for word in name.split_whitespace() {
                if word.chars().any(|c| c.is_uppercase() || c.is_numeric()) {
                    continue;
                }
                let cleaned: String = word.chars().filter(|c| !"(),.".contains(*c)).collect();
                if ["a", "of", "etc"].contains(&cleaned.as_str()) {
                    continue;
                }
                // word.title() == word: a word without upper case letters has no letters
                assert!(
                    !word.chars().any(char::is_lowercase),
                    "Wrong capitalization in regex name: \"{name}\". Please capitalize the \
                     first letter of each word."
                );
            }
        }
    }
}

#[test]
fn alternative_names_format() {
    // "Alternative Names" is optional (issue #184)
    for (_, entry) in raw_database() {
        let name = entry["Name"].as_str().unwrap();
        let Some(names) = entry.get("Alternative Names") else {
            continue;
        };
        let names = names
            .as_array()
            .unwrap_or_else(|| panic!("'Alternative Names' of {name} should be a list of names"));
        assert!(
            !names.is_empty(),
            "'Alternative Names' of {name}: leave it out if the regex has no other names"
        );
        for alternative in names {
            let alternative = alternative.as_str().unwrap();
            assert!(
                alternative.trim() == alternative && !alternative.is_empty(),
                "Alternative name {alternative:?} of {name} should be a non-empty string \
                 without surrounding whitespace"
            );
        }
    }
}

#[test]
fn names_and_tags_can_be_listed() {
    // --include and --exclude take comma separated lists of tags and names
    let names = regexes().iter().flat_map(|entry| entry.names());
    for value in tags().into_iter().chain(names) {
        assert_eq!(
            split_tags(&format!("{value},{value}")),
            [value, value],
            "\"{value}\" cannot be in a comma separated list. Commas are only allowed in \
             parentheses."
        );
    }
}

#[test]
fn split_tags_like_python() {
    // Like str.split(",") without parentheses
    for (text, parts) in [
        ("AWS", &["AWS"][..]),
        ("", &[""]),
        ("AWS, Bug Bounty,", &["AWS", " Bug Bounty", ""]),
        (
            "EUI-48 Identifier (Ethernet, WiFi, Bluetooth, etc),UUID",
            &["EUI-48 Identifier (Ethernet, WiFi, Bluetooth, etc)", "UUID"],
        ),
        ("a (b, (c, d)), e", &["a (b, (c, d))", " e"]),
        ("a), b", &["a)", " b"]),
        ("a (b, c", &["a (b, c"]),
    ] {
        assert_eq!(split_tags(text), parts, "{text}");
    }
}

#[test]
fn names_are_unique() {
    // A name or an alternative name is the name of a single regex, whatever its case
    let mut owners: HashMap<String, &str> = HashMap::new();
    for entry in regexes() {
        let names: Vec<String> = entry.names().map(lower).collect();
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), names.len(), "{}: {names:?}", entry.name);
        for name in names {
            let owner = *owners.entry(name.clone()).or_insert(&entry.name);
            assert_eq!(owner, entry.name, "\"{name}\" is a name of both");
        }
    }
}

#[test]
fn names_that_are_tags() {
    // Names work like tags in filters. A name that is a tag too (such as "Email Address")
    // has to be a tag of its regex, so that filtering by the tag still finds exactly the
    // regexes with the tag.
    let all_tags: Vec<String> = tags().into_iter().map(lower).collect();
    for entry in regexes() {
        let own: Vec<String> = entry.tags.iter().map(|tag| lower(tag)).collect();
        for name in entry.names() {
            assert!(
                !all_tags.contains(&lower(name)) || own.contains(&lower(name)),
                "\"{name}\" is a name of \"{}\" and a tag of other regexes",
                entry.name
            );
        }
    }
}

/// Whether `pattern` is `^(...)$`, optionally after `(?i)`.
fn anchored(pattern: &str) -> bool {
    let pattern = pattern.strip_prefix("(?i)").unwrap_or(pattern);
    pattern.starts_with("^(") && pattern.ends_with(")$") && !pattern.contains('\n')
}

#[test]
fn regex_format() {
    // As written in the files; "Regex" may be a list
    for (path, entry) in raw_database() {
        let patterns = match &entry["Regex"] {
            Value::Array(patterns) => patterns.iter().map(|p| p.as_str().unwrap()).collect(),
            pattern => vec![pattern.as_str().unwrap()],
        };
        for pattern in patterns {
            assert!(
                anchored(pattern),
                "{path}: {pattern}: please use the ^(regex)$ format. If there is '\\n' \
                 character, you have to escape it. If there is '(?i)', it is allowed and \
                 should be before the '^'."
            );
            for boundary in ["^|", "|^", "$|^", "$|", "|$"] {
                assert!(
                    !pattern.contains(boundary),
                    "{path}: {pattern}: remove in-between boundaries. For example, '^|$' \
                     should only be '|'."
                );
            }
        }
    }
}

#[test]
fn regex_list_is_joined_on_load() {
    let flag = "TryHackMe Flag Format";
    let identifier =
        Identifier::default().with_filter(Filter::new(Some(&[flag]), &[], 0.0, 1.0).unwrap());
    for text in ["thm{a}", "TryHackMe{a}"] {
        let found = identifier.identify(text);
        assert!(found.iter().any(|m| m.regex.name == flag), "{text}");
    }
    let boundaryless = identifier.with_boundaryless_filter(Filter::default());
    let found = boundaryless.identify("xx tryhackme{a} yy");
    assert!(found.iter().any(|m| m.matched == "tryhackme{a}"));
}

#[test]
fn examples_format() {
    // As written in the files; an example may be a list of parts, so that fake API keys
    // don't look like leaked secrets (issue #150)
    for (path, entry) in raw_database() {
        let name = entry["Name"].as_str().unwrap();
        let Some(Value::Object(examples)) = entry.get("Examples") else {
            continue;
        };
        for examples in examples.values() {
            for example in examples.as_array().unwrap() {
                let message = format!(
                    "{path}: {example} in {name:?} should be a string or a list of strings"
                );
                match example {
                    Value::Array(parts) => {
                        assert!(parts.len() > 1, "{message}");
                        assert!(parts.iter().all(Value::is_string), "{message}");
                    }
                    other => assert!(other.is_string(), "{message}"),
                }
            }
        }
    }
}

#[test]
fn examples_are_joined_on_load() {
    let entry = regexes()
        .iter()
        .find(|entry| entry.name == "Shopify Access Token")
        .unwrap();
    assert_eq!(
        entry.valid_examples,
        [concat!("shp", "at_d07fa97cc5213b189110525a4048ea84")]
    );
    for entry in regexes() {
        for kind in ["Valid", "Invalid"] {
            if let Some(examples) = entry.to_json_value()["Examples"].get(kind) {
                assert!(examples.as_array().unwrap().iter().all(Value::is_string));
            }
        }
    }
}

#[test]
fn check_keys() {
    for entry in regexes() {
        for key in [
            "Name",
            "Regex",
            "plural_name",
            "Description",
            "Rarity",
            "URL",
            "Tags",
            "Examples",
        ] {
            assert!(
                entry.to_json_value().contains_key(key),
                "{key} is missing in {}",
                entry.name
            );
        }
    }
}

#[test]
fn sorted_by_rarity() {
    let rarities: Vec<f64> = regexes().iter().map(|entry| entry.rarity).collect();
    assert!(
        rarities.windows(2).all(|pair| pair[0] >= pair[1]),
        "regexes() sorts the regexes by rarity, the highest first"
    );
    // Each file is sorted by rarity too, so that its order is the order of the database
    for path in regex_files() {
        let text = std::fs::read_to_string(format!("pywhat/Data/{path}")).unwrap();
        let file: Vec<Map<String, Value>> = serde_json::from_str(&text).unwrap();
        let rarities: Vec<f64> = file.iter().map(|e| e["Rarity"].as_f64().unwrap()).collect();
        assert!(
            rarities.windows(2).all(|pair| pair[0] >= pair[1]),
            "Regexes should be sorted by rarity in '{path}'. Regexes with rarity '1' are at \
             the top of the file and '0' is at the bottom."
        );
    }
}

#[test]
fn no_duplicate_regexes() {
    let mut names: Vec<&str> = regexes().iter().map(|entry| entry.name.as_str()).collect();
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(
        names.len(),
        count,
        "a regex is in the regex files more than once"
    );
}

#[test]
fn every_regex_is_loaded() {
    // test_regex_successfully_parses of tests/test_regex_identifier.py
    assert_eq!(regexes().len(), raw_database().len());
    assert!(!Filter::default().regexes().is_empty());
}

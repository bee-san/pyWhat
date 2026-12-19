//! The searches of interactive mode, a port of `Query` and `complete_query()` in
//! `pywhat/interactive.py` (issue #233):
//!
//! ```text
//! location:"/", include:"Bug Bounty", exclude:"Credit Card", rarity:"0.1:0.6"
//! ```
//!
//! Offsets are in bytes where Python's are in characters; they point at the same places.

use super::python;
use crate::filter::{split_tags, Filter};
use crate::identify::Match;
use std::fmt;
use std::sync::OnceLock;

/// The search keys, with the "includes" and "excludes" spelling of #233.
fn search_key(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "location" => Some("location"),
        "include" | "includes" => Some("include"),
        "exclude" | "excludes" => Some("exclude"),
        "rarity" => Some("rarity"),
        _ => None,
    }
}

const KEY_NAMES: [&str; 4] = ["location", "include", "exclude", "rarity"];

/// The order of the parts of a search when it is shown, free text ("") first.
const ORDER: [&str; 5] = ["", "location", "include", "exclude", "rarity"];

/// The defaults of `Filter` and of the `--rarity` option.
pub(crate) const MIN_RARITY: f64 = 0.1;
pub(crate) const MAX_RARITY: f64 = 1.0;

/// `key:value`, `key:"quoted value"`, `"quoted text"` or text. Unknown keys are text, so
/// that searching for `http://example.com` works. Unquoted values can be lists of tags
/// (`include:AWS,Google`), commas separate everything else. `\s` is Python's, which takes
/// U+001C to U+001F too.
fn token_regex() -> &'static regex::Regex {
    static TOKEN: OnceLock<regex::Regex> = OnceLock::new();
    TOKEN.get_or_init(|| {
        regex::Regex::new(concat!(
            r#"(?P<key>[A-Za-z]+):(?:"(?P<quoted_value>[^"]*)(?P<value_end>"?)"#,
            r#"|(?P<value>[^\s\x1c-\x1f"]*))"#,
            r#"|"(?P<quoted_word>[^"]*)(?P<word_end>"?)"#,
            r#"|(?P<word>[^\s\x1c-\x1f",]+)"#,
        ))
        .expect("valid regex")
    })
}

/// A search that can't be understood (`QueryError`), with the message to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct QueryError(pub(crate) String);

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A part of a search (`_Token`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    /// The search key, "" for free text.
    key: &'static str,
    value: String,
    start: usize,
    end: usize,
    /// Where the value starts: after the opening quote, if there is one.
    value_start: usize,
    quoted: bool,
    /// Whether the closing quote has been typed.
    closed: bool,
}

/// `string.whitespace` and `,`, which `_scan()` strips from values without quotes.
fn is_ascii_space_or_comma(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c' | ',')
}

/// `_scan()`: the parts of a search, which are separated by spaces or commas.
fn scan(query: &str) -> Vec<Token> {
    token_regex()
        .captures_iter(query)
        .map(|captures| {
            let whole = captures.get(0).expect("a match");
            let key = captures
                .name("key")
                .and_then(|key| search_key(key.as_str()))
                .unwrap_or("");
            // The group of the value: the whole text if the key is unknown, e.g.
            // incldue:"Bug Bounty", whose quotes can't be shown in "text"
            let (group, quoted) = if !key.is_empty() {
                match captures.name("quoted_value") {
                    Some(value) => (value, true),
                    None => (captures.name("value").expect("a value"), false),
                }
            } else if let Some(word) = captures.name("quoted_word") {
                (word, true)
            } else {
                (whole, false)
            };
            let value = if quoted {
                python::strip(group.as_str()).to_string()
            } else {
                group
                    .as_str()
                    .replace('"', "")
                    .trim_matches(is_ascii_space_or_comma)
                    .to_string()
            };
            let typed = |name: &str| captures.name(name).is_some_and(|end| !end.is_empty());
            Token {
                key,
                value,
                start: whole.start(),
                end: whole.end(),
                value_start: group.start(),
                quoted,
                closed: typed("value_end") || typed("word_end"),
            }
        })
        .collect()
}

/// `re.split(r"(?<=\d)\s*-", text)`: split at every `-` after a digit and optional spaces.
fn split_at_dashes(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    // Where the current part starts, which is where the next dash can be searched from
    let mut part_start = 0;
    let mut previous: Option<char> = None;
    for (index, c) in text.char_indices() {
        if index >= part_start && previous.is_some_and(|p| python::decimal_value(p).is_some()) {
            let rest = &text[index..];
            let spaces = rest.len() - python::lstrip(rest).len();
            if rest[spaces..].starts_with('-') {
                parts.push(&text[part_start..index]);
                part_start = index + spaces + 1;
            }
        }
        previous = Some(c);
    }
    parts.push(&text[part_start..]);
    parts
}

/// `parse_rarity()`: a rarity range such as "0.1:0.6" or "0.1 - 0.6". Like with --rarity,
/// a bound can be left out ("0.5:" or ":0.5"). A single rarity, such as "0.5", is the range
/// from that rarity to the same rarity.
pub(crate) fn parse_rarity(rarity: &str) -> Result<(f64, f64), QueryError> {
    let mut bounds: Vec<&str> = if rarity.contains(':') {
        rarity.split(':').collect()
    } else {
        split_at_dashes(rarity)
    };
    if bounds.len() == 1 {
        bounds.push(bounds[0]);
    }
    let error = || {
        QueryError(format!(
            "Invalid rarity '{rarity}', use a range such as 0.1:0.6 or 0.5: or a single rarity \
             such as 0.5"
        ))
    };
    if python::strip(rarity).is_empty() || bounds.len() != 2 {
        return Err(error());
    }
    let bound = |text: &str, default: f64| {
        if python::strip(text).is_empty() {
            Some(default)
        } else {
            python::float(text)
        }
    };
    let min_rarity = bound(bounds[0], MIN_RARITY).ok_or_else(error)?;
    let max_rarity = bound(bounds[1], MAX_RARITY).ok_or_else(error)?;
    Ok((min_rarity, max_rarity))
}

/// `f"{value:g}"`: 6 significant digits without the zeros at the end, in scientific
/// notation below 1e-4 and from 1e6.
pub(crate) fn format_g(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    let without_zeros = |text: &str| -> String {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            text.to_string()
        }
    };
    let scientific = format!("{value:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').expect("an exponent");
    let exponent: i32 = exponent.parse().expect("a number");
    if (-4..6).contains(&exponent) {
        let decimals = usize::try_from(5 - exponent).unwrap_or(0);
        without_zeros(&format!("{value:.decimals$}"))
    } else {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!(
            "{}e{sign}{:02}",
            without_zeros(mantissa),
            exponent.unsigned_abs()
        )
    }
}

/// `_normalise_location()`.
fn normalise_location(location: &str) -> String {
    location.replace('\\', "/").to_lowercase()
}

/// Every tag and name of the regexes, which include: and exclude: take.
fn is_tag_or_name(value: &str) -> bool {
    let value = value.to_lowercase();
    crate::regexes().iter().any(|entry| {
        entry
            .tags
            .iter()
            .map(String::as_str)
            .chain(entry.names())
            .any(|label| label.to_lowercase() == value)
    })
}

/// A search through the loaded matches (`Query`). Every part of it has to match:
///
/// * `location:PATH`: the location of the match (the file) contains PATH
/// * `include:TAG[,TAG...]`: the match has at least one of the tags
/// * `exclude:TAG[,TAG...]`: the match has none of the tags
/// * `rarity:MIN:MAX`: the rarity is in the range, see [`parse_rarity`]. A search without
///   a rarity uses 0.1:1, like the --rarity option.
/// * anything else is text that the matched text or a name of the regex contains
///
/// The names of the regexes work like tags.
#[derive(Debug, Clone)]
pub(crate) struct Query {
    /// The parts of the search: the key ("" for text) and the value.
    pub(crate) parts: Vec<(&'static str, String)>,
    filters: Vec<Filter>,
    locations: Vec<String>,
    words: Vec<String>,
}

impl Query {
    /// `Query(query)`.
    pub(crate) fn parse(query: &str) -> Result<Query, QueryError> {
        let mut parsed = Query {
            parts: Vec::new(),
            filters: Vec::new(),
            locations: Vec::new(),
            words: Vec::new(),
        };
        for token in scan(query) {
            parsed.add(token.key, token.value)?;
        }
        if !parsed.parts.iter().any(|(key, _)| *key == "rarity") {
            parsed.add("rarity", "0.1:1".to_string())?;
        }
        Ok(parsed)
    }

    fn add(&mut self, key: &'static str, value: String) -> Result<(), QueryError> {
        if value.is_empty() {
            if !key.is_empty() {
                return Err(QueryError(format!(
                    "{key}: needs a value, e.g. {key}:\"...\""
                )));
            }
            return Ok(());
        }
        let value = match key {
            "rarity" => {
                let (min_rarity, max_rarity) = parse_rarity(&value)?;
                self.filters.push(
                    Filter::new::<&str>(None, &[], min_rarity, max_rarity)
                        .expect("a filter without tags"),
                );
                let mut value = format_g(min_rarity);
                if min_rarity != max_rarity {
                    value.push(':');
                    value.push_str(&format_g(max_rarity));
                }
                value
            }
            "include" | "exclude" => {
                let tags: Vec<String> = split_tags(&value)
                    .iter()
                    .map(|tag| python::strip(tag))
                    .filter(|tag| !tag.is_empty())
                    .map(str::to_string)
                    .collect();
                if tags.is_empty() {
                    return Err(QueryError(format!(
                        "{key}: needs a tag, e.g. {key}:\"Bug Bounty\""
                    )));
                }
                if let Some(unknown) = tags.iter().find(|tag| !is_tag_or_name(tag)) {
                    return Err(QueryError(format!(
                        "Unknown tag '{unknown}'. Press Tab to complete tags and names, or run \
                         'pywhat --tags' and 'pywhat --names' to see all of them."
                    )));
                }
                let filter = if key == "include" {
                    Filter::new(Some(&tags), &[], 0.0, MAX_RARITY)
                } else {
                    Filter::new(None, &tags, 0.0, MAX_RARITY)
                };
                self.filters
                    .push(filter.map_err(|error| QueryError(error.to_string()))?);
                tags.join(",")
            }
            "location" => {
                self.locations.push(normalise_location(&value));
                value
            }
            _ => {
                self.words.push(value.to_lowercase());
                value
            }
        };
        self.parts.push((key, value));
        Ok(())
    }

    /// Whether the search finds a match, found in `location`.
    pub(crate) fn matches(&self, location: &str, found: &Match) -> bool {
        self.filters
            .iter()
            .all(|filter| filter.contains_with(found.regex, found.rarity, &found.tags))
            && self.matches_location(location)
            && (self.words.is_empty() || {
                let mut texts = vec![found.matched.to_lowercase()];
                texts.extend(found.regex.names().map(str::to_lowercase));
                self.words
                    .iter()
                    .all(|word| texts.iter().any(|text| text.contains(word.as_str())))
            })
    }

    /// Whether the location: parts of the search find `location`.
    pub(crate) fn matches_location(&self, location: &str) -> bool {
        let location = normalise_location(location);
        self.locations
            .iter()
            .all(|part| location.contains(part.as_str()))
    }
}

impl fmt::Display for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts: Vec<&(&str, String)> = self.parts.iter().collect();
        let order = |key: &str| ORDER.iter().position(|k| *k == key).unwrap_or(0);
        parts.sort_by_key(|(key, _)| order(key));
        for (index, (key, value)) in parts.into_iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }
            if key.is_empty() {
                write!(f, "\"{value}\"")?;
            } else {
                write!(f, "{key}:\"{value}\"")?;
            }
        }
        Ok(())
    }
}

/// `query_from_options()`: the search of the --rarity, --include and --exclude options.
pub(crate) fn query_from_options(
    rarity: Option<&str>,
    include: Option<&str>,
    exclude: Option<&str>,
) -> String {
    [
        ("include", include),
        ("exclude", exclude),
        ("rarity", rarity),
    ]
    .iter()
    .filter_map(|(key, value)| value.map(|value| format!("{key}:\"{value}\"")))
    .collect::<Vec<_>>()
    .join(", ")
}

/// `complete_query()`: completes a search, `before` is the search up to the cursor.
/// Returns where the completed text starts in `before`, and the completions, which replace
/// the text from there.
///
/// Search keys are completed, and the values of include: and exclude: (from `tags`, which
/// can be the names of regexes too), rarity: (from `rarities`) and location: (from
/// `locations`). Values are completed with quotes, so that include:Bug becomes
/// include:"Bug Bounty".
pub(crate) fn complete_query(
    before: &str,
    tags: &[String],
    rarities: &[f64],
    locations: &[String],
) -> (usize, Vec<String>) {
    let tokens = scan(before);
    let keys: Vec<String> = KEY_NAMES.iter().map(|key| format!("{key}:")).collect();
    let token = match tokens.last() {
        // After a separator, a new part of the search starts
        Some(token) if token.end == before.len() => token,
        _ => return (before.len(), keys),
    };
    if token.key.is_empty() {
        if token.quoted {
            return (before.len(), Vec::new());
        }
        let word = before[token.start..].to_lowercase();
        let found = keys.into_iter().filter(|key| key.starts_with(&word));
        return (token.start, found.collect());
    }
    if token.closed {
        return (before.len(), Vec::new());
    }
    let values: Vec<String> = match token.key {
        "rarity" => {
            let mut rarities = rarities.to_vec();
            rarities.sort_by(f64::total_cmp);
            rarities.dedup();
            rarities.into_iter().map(format_g).collect()
        }
        "location" => {
            let mut locations = locations.to_vec();
            locations.sort();
            locations.dedup();
            locations
        }
        _ => {
            let mut tags = tags.to_vec();
            tags.sort();
            tags.dedup();
            tags.sort_by_cached_key(|tag| tag.to_lowercase());
            tags
        }
    };
    let mut typed = &before[token.value_start..];
    // The tags before the one that is completed, "AWS," in include:"AWS,Bug
    let mut done = "";
    if matches!(token.key, "include" | "exclude") {
        let last = split_tags(typed).pop().unwrap_or_default();
        let rest = &typed[typed.len() - last.len()..];
        let spaces = rest.len() - python::lstrip(rest).len();
        done = &typed[..typed.len() - last.len() + spaces];
        typed = &typed[done.len()..];
    }
    let typed = typed.to_lowercase();
    let found = values
        .into_iter()
        .filter(|value| value.to_lowercase().starts_with(&typed));
    if token.quoted {
        let found = found.map(|value| format!("{value}\""));
        return (token.value_start + done.len(), found.collect());
    }
    let found = found.map(|value| format!("\"{done}{value}\""));
    (token.value_start, found.collect())
}

/// `_readline_matches()`: readline replaces `line[begidx..]` (up to the cursor) with the
/// match that is chosen. Turns completions of `line[start..]` into such matches.
pub(crate) fn readline_matches(
    line: &str,
    begidx: usize,
    start: usize,
    completions: Vec<String>,
) -> Vec<String> {
    if begidx <= start {
        let before = line.get(begidx..start).unwrap_or("");
        return completions
            .into_iter()
            .map(|completion| format!("{before}{completion}"))
            .collect();
    }
    let typed = line.get(start..begidx).unwrap_or("").to_lowercase();
    // completion[len(typed):], in characters
    let skip = typed.chars().count();
    completions
        .into_iter()
        .filter(|completion| completion.to_lowercase().starts_with(&typed))
        .map(|completion| completion.chars().skip(skip).collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A match of the regex `name`, with a rarity and tags of its own.
    pub(crate) fn found(matched: &str, name: &str, rarity: f64, tags: &[&str]) -> Match {
        let regex = crate::regexes()
            .iter()
            .find(|entry| entry.name == name)
            .unwrap_or_else(|| panic!("no regex {name}"));
        Match {
            matched: matched.to_string(),
            regex,
            description: None,
            exploit: None,
            url: None,
            link: None,
            rarity,
            tags: tags.iter().map(|tag| tag.to_string()).collect(),
            fragment: false,
            start: 0,
            end: matched.len(),
            extension: None,
        }
    }

    fn flag() -> Match {
        found("THM{hello}", "TryHackMe Flag Format", 1.0, &["CTF Flag"])
    }

    fn email() -> Match {
        found(
            "github@skerritt.blog",
            "Email Address",
            0.5,
            &["Identifiers", "Email"],
        )
    }

    fn key_value() -> Match {
        found("key:value", "Key:Value Pair", 0.0, &["Credentials"])
    }

    fn bitcoin() -> Match {
        found(
            "1KFHE7w8BhaENAswwryaoccDb6qcT6DbYY",
            "Bitcoin (₿) Wallet Address",
            0.7,
            &["Finance"],
        )
    }

    fn query(text: &str) -> Query {
        Query::parse(text).unwrap_or_else(|error| panic!("{text}: {error}"))
    }

    fn shown(text: &str) -> String {
        query(text).to_string()
    }

    #[test]
    fn query_from_issue() {
        // The search of issue #233
        let parsed = query(
            r#"location:"/", includes:"bug bounty", excludes:"credit card", rarity:"0.1 - 0.6""#,
        );
        assert_eq!(
            parsed.to_string(),
            r#"location:"/", include:"bug bounty", exclude:"credit card", rarity:"0.1:0.6""#
        );
        assert_eq!(query(&parsed.to_string()).parts, parsed.parts);
    }

    #[test]
    fn query_default_rarity() {
        assert_eq!(shown(""), r#"rarity:"0.1:1""#);
        assert_eq!(shown("bitcoin"), r#""bitcoin", rarity:"0.1:1""#);
        assert!(!query("").matches("text", &key_value()));
        assert!(query("").matches("text", &email()));
    }

    #[test]
    fn parse_rarities() {
        for (rarity, expected) in [
            ("0.1:0.6", (0.1, 0.6)),
            ("0.1 - 0.6", (0.1, 0.6)),
            ("0.2-0.4", (0.2, 0.4)),
            ("0.5:", (0.5, 1.0)),
            (":0.5", (0.1, 0.5)),
            ("0:", (0.0, 1.0)),
            (":", (0.1, 1.0)),
            ("0.5", (0.5, 0.5)),
            ("0.1 -0.6", (0.1, 0.6)),
            ("1e-05", (1e-05, 1e-05)),
        ] {
            assert_eq!(parse_rarity(rarity), Ok(expected), "{rarity}");
        }
        // Python's float() and \d: underscores, other digits, a sign
        assert_eq!(parse_rarity("-0.5"), Ok((-0.5, -0.5)));
        assert_eq!(parse_rarity("\u{661}-\u{662}"), Ok((1.0, 2.0)));
        assert_eq!(parse_rarity("1_0:"), Ok((10.0, 1.0)));
    }

    #[test]
    fn parse_invalid_rarities() {
        for rarity in ["", "abc", "0.1:0.2:0.3", "0.1-0.2-0.3", "  "] {
            let error = parse_rarity(rarity).unwrap_err();
            assert_eq!(
                error.0,
                format!(
                    "Invalid rarity '{rarity}', use a range such as 0.1:0.6 or 0.5: or a single \
                     rarity such as 0.5"
                )
            );
        }
    }

    #[test]
    fn dashes_like_re_split() {
        assert_eq!(split_at_dashes("0.1 - 0.6"), ["0.1", " 0.6"]);
        assert_eq!(split_at_dashes("1-2-3"), ["1", "2", "3"]);
        assert_eq!(split_at_dashes("1e-05"), ["1e-05"]);
        assert_eq!(split_at_dashes("-1"), ["-1"]);
        assert_eq!(split_at_dashes("1--2"), ["1", "-2"]);
        assert_eq!(split_at_dashes("1 \u{3000}-2"), ["1", "2"]);
    }

    #[test]
    fn query_str() {
        for (text, expected) in [
            ("rarity:0.5", r#"rarity:"0.5""#),
            ("rarity:0.5:", r#"rarity:"0.5:1""#),
            ("rarity:0.2-0.4", r#"rarity:"0.2:0.4""#),
            (
                "include:Identifiers,Media",
                r#"include:"Identifiers,Media", rarity:"0.1:1""#,
            ),
            (
                r#"INCLUDE:" CTF Flag , Email""#,
                r#"include:"CTF Flag,Email", rarity:"0.1:1""#,
            ),
            (
                r#"rarity:0: "two words", one,"#,
                r#""two words", "one", rarity:"0:1""#,
            ),
            (r#""", word"#, r#""word", rarity:"0.1:1""#),
            // Commas separate the parts, unquoted values can be lists of tags
            (
                r#"include:"AWS",exclude:"Credit Card""#,
                r#"include:"AWS", exclude:"Credit Card", rarity:"0.1:1""#,
            ),
            ("bitcoin,rarity:0.5", r#""bitcoin", rarity:"0.5""#),
            (
                "include:AWS,Google,",
                r#"include:"AWS,Google", rarity:"0.1:1""#,
            ),
            ("rarity:0.00001:", r#"rarity:"1e-05:1""#),
            // Unknown keys are text
            (
                "http://example.com",
                r#""http://example.com", rarity:"0.1:1""#,
            ),
            (
                r#"incldue:"Bug Bounty""#,
                r#""incldue:Bug Bounty", rarity:"0.1:1""#,
            ),
        ] {
            assert_eq!(shown(text), expected, "{text}");
            assert_eq!(shown(expected), expected, "{expected}");
        }
    }

    #[test]
    fn invalid_queries() {
        for (text, message) in [
            (
                r#"include:"Not A Tag""#,
                "Unknown tag 'Not A Tag'. Press Tab to complete tags and names, or run 'pywhat \
                 --tags' and 'pywhat --names' to see all of them.",
            ),
            (
                "exclude:nope",
                "Unknown tag 'nope'. Press Tab to complete tags and names, or run 'pywhat \
                 --tags' and 'pywhat --names' to see all of them.",
            ),
            ("include:", r#"include: needs a value, e.g. include:"...""#),
            (
                r#"includes:",""#,
                r#"include: needs a tag, e.g. include:"Bug Bounty""#,
            ),
            (
                r#"location:"""#,
                r#"location: needs a value, e.g. location:"...""#,
            ),
            (
                "rarity:abc",
                "Invalid rarity 'abc', use a range such as 0.1:0.6 or 0.5: or a single rarity \
                 such as 0.5",
            ),
        ] {
            assert_eq!(Query::parse(text).unwrap_err().0, message, "{text}");
        }
    }

    #[test]
    fn query_include() {
        // One of the tags of an include: part
        let parsed = query(r#"include:"CTF Flag,Email", rarity:0:"#);
        assert!(parsed.matches("text", &flag()));
        assert!(parsed.matches("text", &email()));
        assert!(!parsed.matches("text", &key_value()));
    }

    #[test]
    fn query_every_part_has_to_match() {
        let parsed = query("include:Identifiers include:Email rarity:0:");
        assert!(parsed.matches("text", &email()));
        let ip = found(
            "1.1.1.1",
            "Internet Protocol (IP) Address Version 4",
            1.0,
            &["Identifiers"],
        );
        assert!(!parsed.matches("text", &ip));

        let parsed = query("rarity:0: rarity::0.5");
        assert!(parsed.matches("text", &email()));
        assert!(!parsed.matches("text", &flag()));
        assert!(!parsed.matches("text", &key_value()));
    }

    #[test]
    fn query_exclude() {
        let parsed = query("exclude:Email,credentials rarity:0:");
        assert!(parsed.matches("text", &flag()));
        assert!(!parsed.matches("text", &email()));
        assert!(!parsed.matches("text", &key_value()));
    }

    #[test]
    fn query_rarity() {
        assert!(query("rarity:0:").matches("text", &key_value()));
        assert!(query("rarity:1").matches("text", &flag()));
        assert!(!query("rarity:1").matches("text", &email()));
    }

    #[test]
    fn query_location() {
        let parsed = query("location:SUB/file");
        assert!(parsed.matches("/sub/file.txt", &flag()));
        assert!(parsed.matches("\\sub\\file.txt", &flag()));
        assert!(!parsed.matches("/other/file.txt", &flag()));
        assert!(parsed.matches_location("/sub/file.txt"));
    }

    #[test]
    fn query_text() {
        // The matched text or the name contains each text
        assert!(query("SKERRITT").matches("text", &email()));
        assert!(query(r#""flag format" thm"#).matches("text", &flag()));
        assert!(!query("flag skerritt").matches("text", &flag()));
    }

    #[test]
    fn query_names() {
        // Names and alternative names work like tags (issue #184)
        let parsed = query(r#"include:"TryHackMe Flag Format,BTC Wallet" rarity:0:"#);
        assert!(parsed.matches("text", &flag()));
        assert!(parsed.matches("text", &bitcoin()));
        assert!(!parsed.matches("text", &email()));
        let parsed = query(r#"exclude:"btc wallet""#);
        assert!(!parsed.matches("text", &bitcoin()));
        assert!(parsed.matches("text", &email()));
        // Text is searched for in the alternative names too
        assert!(query("btc").matches("text", &bitcoin()));
        assert!(!query("btc").matches("text", &flag()));
    }

    #[test]
    fn query_names_with_commas() {
        let parsed = query(r#"include:"EUI-48 Identifier (Ethernet, WiFi, Bluetooth, etc), UUID""#);
        assert_eq!(
            parsed.to_string(),
            r#"include:"EUI-48 Identifier (Ethernet, WiFi, Bluetooth, etc),UUID", rarity:"0.1:1""#
        );
        assert_eq!(query(&parsed.to_string()).parts, parsed.parts);
    }

    #[test]
    fn query_from_cli_options() {
        assert_eq!(
            query_from_options(Some("0.1:1"), None, None),
            r#"rarity:"0.1:1""#
        );
        let text = query_from_options(Some("0.5:"), Some("Bug Bounty,AWS"), Some("Credit Card"));
        assert_eq!(
            text,
            r#"include:"Bug Bounty,AWS", exclude:"Credit Card", rarity:"0.5:""#
        );
        assert_eq!(
            shown(&text),
            r#"include:"Bug Bounty,AWS", exclude:"Credit Card", rarity:"0.5:1""#
        );
    }

    #[test]
    fn numbers_like_python() {
        for (value, expected) in [
            (0.1, "0.1"),
            (1.0, "1"),
            (0.0, "0"),
            (-0.0, "-0"),
            (1e-05, "1e-05"),
            (0.0001, "0.0001"),
            (0.123456789, "0.123457"),
            (123456.0, "123456"),
            (1234567.0, "1.23457e+06"),
            (999999.5, "1e+06"),
            (1e100, "1e+100"),
            (f64::INFINITY, "inf"),
            (f64::NEG_INFINITY, "-inf"),
            (f64::NAN, "nan"),
        ] {
            assert_eq!(format_g(value), expected, "{value}");
        }
    }

    const KEYS: [&str; 4] = ["location:", "include:", "exclude:", "rarity:"];

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn complete_queries() {
        let tags = strings(&["Bug Bounty", "AWS", "Bitcoin", "Credit Card"]);
        let rarities = [1.0, 0.5, 0.3, 0.5];
        let locations = strings(&["/sub/file", "/other"]);
        for (before, start, expected) in [
            ("", 0, &KEYS[..]),
            ("rar", 0, &["rarity:"]),
            ("bitcoin EXC", 8, &["exclude:"]),
            ("bitcoin,", 8, &KEYS),
            ("include:\"AWS\" ", 14, &KEYS),
            ("include:\"AWS\",", 14, &KEYS),
            ("include:Bu", 8, &["\"Bug Bounty\""]),
            ("exclude:b", 8, &["\"Bitcoin\"", "\"Bug Bounty\""]),
            ("include:\"bug b", 9, &["Bug Bounty\""]),
            ("include:\"AWS, Bu", 14, &["Bug Bounty\""]),
            ("include:AWS,Bu", 8, &["\"AWS,Bug Bounty\""]),
            ("rarity:", 7, &["\"0.3\"", "\"0.5\"", "\"1\""]),
            ("rarity:0.", 7, &["\"0.3\"", "\"0.5\""]),
            ("location:/s", 9, &["\"/sub/file\""]),
            // Nothing to complete
            ("include:\"AWS\"", 13, &[]),
            ("\"some text", 10, &[]),
            ("http://exa", 0, &[]),
        ] {
            assert_eq!(
                complete_query(before, &tags, &rarities, &locations),
                (start, strings(expected)),
                "{before}"
            );
        }
    }

    #[test]
    fn complete_names_with_commas() {
        // A comma in parentheses is part of a name, it does not separate tags
        let tags = strings(&[
            "EUI-48 Identifier (Ethernet, WiFi, Bluetooth, etc)",
            "WiFi Address",
            "UUID",
        ]);
        let before = "include:\"EUI-48 Identifier (Ethernet, Wi";
        assert_eq!(
            complete_query(before, &tags, &[], &[]),
            (
                9,
                strings(&["EUI-48 Identifier (Ethernet, WiFi, Bluetooth, etc)\""])
            )
        );
        let before = "include:\"EUI-48 Identifier (Ethernet, WiFi, Bluetooth, etc), U";
        assert_eq!(
            complete_query(before, &tags, &[], &[]),
            (before.len() - 1, strings(&["UUID\""]))
        );
    }

    #[test]
    fn readline_matches_of_completions() {
        let line = "search include:\"Bug Bo";
        // readline replaces the text after the last space...
        assert_eq!(
            readline_matches(line, 20, 16, strings(&["Bug Bounty\""])),
            ["Bounty\""]
        );
        // ...or more, depending on its word delimiters
        assert_eq!(
            readline_matches(line, 7, 16, strings(&["Bug Bounty\""])),
            ["include:\"Bug Bounty\""]
        );
        // Completions that do not fit are left out
        assert!(readline_matches("rarity:0.1:0", 11, 7, strings(&["\"0.1:0.5\""])).is_empty());
    }
}

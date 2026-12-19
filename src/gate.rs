//! Literal gates: a string that every match of a regex contains, found in the regex's
//! syntax tree, so that a text without it can skip the regex without compiling it.
//!
//! Compiling is most of the time of identifying a short text for the first time: about
//! 0.35 s for every form of every regex on one thread, while searching them takes a few
//! milliseconds. Discord Webhook and Guilded Webhook alone take 40 to 50 ms each, as the
//! `regex` crate builds a state machine for each of the 68 or 86 Unicode `\w` they repeat.
//! Most regexes require a literal (`ghp_`, `discord`, `.iam.gserviceaccount.com`), and one
//! Aho-Corasick pass over the text finds which of them it has.
//!
//! A gate only ever skips a regex that can't match: the literal is required by the
//! regex as the `regex` crate parses it, and it is searched for ASCII case-insensitively,
//! which finds a superset of where the regex's own case matches. So skipping changes no
//! result. Regexes that the `regex` crate can't parse (look-arounds, back-references) and
//! regexes without a required literal of 3 bytes or more have no gate.

use aho_corasick::AhoCorasick;
use regex_syntax::hir::{Class, Hir, HirKind};

/// The shortest literal worth a gate: shorter ones are in almost every text.
const MIN_LEN: usize = 3;

/// The longest literal, ASCII-lowercased, that every match of `pattern` contains, if it
/// has one of [`MIN_LEN`] bytes or more.
pub(crate) fn required_literal(pattern: &str) -> Option<String> {
    let hir = regex_syntax::ParserBuilder::new()
        .build()
        .parse(pattern)
        .ok()?;
    let mut required = Vec::new();
    if let Some(whole) = literal_parts(&hir, &mut required) {
        required.push(whole);
    }
    required
        .into_iter()
        .filter(|literal| literal.len() >= MIN_LEN)
        .filter_map(|literal| String::from_utf8(literal).ok())
        .max_by_key(String::len)
}

/// Adds to `required` the literals (ASCII-lowercased) that every match of `hir` contains.
/// Returns what `hir` matches if that is always the same literal (empty for assertions,
/// which consume nothing, so the literals on both sides of one stay adjacent).
fn literal_parts(hir: &Hir, required: &mut Vec<Vec<u8>>) -> Option<Vec<u8>> {
    match hir.kind() {
        HirKind::Empty | HirKind::Look(_) => Some(Vec::new()),
        HirKind::Literal(literal) => Some(literal.0.to_ascii_lowercase()),
        HirKind::Class(Class::Unicode(class)) => one_char(
            class
                .ranges()
                .iter()
                .map(|range| (u32::from(range.start()), u32::from(range.end()))),
        ),
        HirKind::Class(Class::Bytes(class)) => one_char(
            class
                .ranges()
                .iter()
                .map(|range| (u32::from(range.start()), u32::from(range.end())))
                // A byte class can match bytes of no character: only ASCII ones count
                .filter(|&(_, end)| end < 0x80),
        )
        .filter(|_| class.ranges().iter().all(|range| range.end() < 0x80)),
        HirKind::Capture(capture) => literal_parts(&capture.sub, required),
        HirKind::Repetition(repetition) => {
            let mut inner = Vec::new();
            let sub = literal_parts(&repetition.sub, &mut inner);
            if repetition.min == 0 {
                // Nothing in it is required
                return None;
            }
            required.extend(inner);
            if repetition.max == Some(1) {
                return sub;
            }
            if let Some(sub) = sub.filter(|sub| !sub.is_empty()) {
                required.push(sub);
            }
            None
        }
        HirKind::Concat(parts) => {
            let mut run = Vec::new();
            let mut whole = true;
            for part in parts {
                match literal_parts(part, required) {
                    Some(bytes) => run.extend(bytes),
                    None => {
                        whole = false;
                        if !run.is_empty() {
                            required.push(std::mem::take(&mut run));
                        }
                    }
                }
            }
            if whole {
                Some(run)
            } else {
                if !run.is_empty() {
                    required.push(run);
                }
                None
            }
        }
        // A literal of one alternative isn't required
        HirKind::Alternation(_) => None,
    }
}

/// The character a class matches, ASCII-lowercased, if it matches one character, or the
/// two cases of one ASCII letter. Classes with anything else (`[Kk\u{212A}]` for `(?i)k`)
/// aren't literals.
fn one_char(ranges: impl Iterator<Item = (u32, u32)>) -> Option<Vec<u8>> {
    let chars: Vec<u32> = ranges
        .map(|(start, end)| (start == end).then_some(start))
        .collect::<Option<Vec<u32>>>()?;
    let char_of = |c: u32| char::from_u32(c);
    match chars.as_slice() {
        [c] => {
            let c = char_of(*c)?.to_ascii_lowercase();
            Some(c.to_string().into_bytes())
        }
        [a, b] => {
            let (a, b) = (char_of(*a)?, char_of(*b)?);
            (a.is_ascii_alphabetic() && a.eq_ignore_ascii_case(&b) && a != b)
                .then(|| vec![a.to_ascii_lowercase() as u8])
        }
        _ => None,
    }
}

/// The gates of a set of patterns, searched for together.
pub(crate) struct Gates {
    automaton: Option<AhoCorasick>,
    /// The gate of each pattern: an index into the automaton's literals.
    of: Vec<Option<usize>>,
    count: usize,
}

impl Gates {
    /// The gates of patterns whose [`required_literal`]s are `required`.
    pub(crate) fn new(required: Vec<Option<String>>) -> Gates {
        let mut literals: Vec<String> = Vec::new();
        let of = required
            .into_iter()
            .map(|literal| {
                let literal = literal?;
                Some(match literals.iter().position(|known| *known == literal) {
                    Some(i) => i,
                    None => {
                        literals.push(literal);
                        literals.len() - 1
                    }
                })
            })
            .collect();
        let automaton = AhoCorasick::builder()
            .ascii_case_insensitive(true)
            .build(&literals)
            .ok();
        Gates {
            count: literals.len(),
            automaton,
            of,
        }
    }

    /// The gate of the `i`th pattern.
    pub(crate) fn gate(&self, i: usize) -> Option<usize> {
        self.of[i].filter(|_| self.automaton.is_some())
    }

    /// Which gates `text` contains.
    pub(crate) fn present(&self, text: &str) -> Vec<bool> {
        let mut seen = vec![false; self.count];
        let Some(automaton) = &self.automaton else {
            return vec![true; self.count];
        };
        let mut left = self.count;
        // Overlapping: a literal inside, or overlapping, another one must be found too
        for found in automaton.find_overlapping_iter(text) {
            let i = found.pattern().as_usize();
            if !seen[i] {
                seen[i] = true;
                left -= 1;
                if left == 0 {
                    break;
                }
            }
        }
        seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literals() {
        for (pattern, expected) in [
            (r"^(ghp_[0-9a-zA-Z]{36})$", Some("ghp_")),
            (
                r"(?i)^(https?:\/\/(?:ptb\.|canary\.)?discord(?:app)?\.com\/api(?:\/v\d{1,2})?\/webhooks\/(\d{17,19})\/([\w-]{68}))$",
                Some(".com/api"),
            ),
            // (?i)s and (?i)k also match U+017F and U+212A, so they end literals
            (r"(?i)^(sk_lives)$", Some("_live")),
            (r"^(xox[pboa]-[0-9]{12})$", Some("xox")),
            (r"^(ab|abc)$", None),
            (r"^((?:abcd)?x)$", None),
            (r"^((?:abcd)+x)$", Some("abcd")),
            (r"^(a.b)$", None),
            (r"^(é\.gg)$", Some("é.gg")),
            (r"^(AB)$", None),
            (r"^(?<!x)abc$", None),
        ] {
            assert_eq!(required_literal(pattern).as_deref(), expected, "{pattern}");
        }
    }

    #[test]
    fn present() {
        let gates = Gates::new(
            ["^ghp_x$", "^https://$", "^a$", "(?i)^HTTP$"]
                .into_iter()
                .map(required_literal)
                .collect(),
        );
        assert_eq!(gates.gate(2), None);
        let found = gates.present("xx HTTPS://y");
        let is = |i: usize| found[gates.gate(i).unwrap()];
        assert!(!is(0) && is(1) && is(3));
    }

    /// Every regex of the database, in both forms: its gate never skips one of its valid
    /// examples.
    #[test]
    fn database_examples_pass_their_gates() {
        let entries = crate::data::regexes();
        let forms: [fn(&crate::data::RegexEntry) -> &str; 2] =
            [|entry| &entry.regex, |entry| &entry.boundaryless_regex];
        for form in forms {
            let gates = Gates::new(
                entries
                    .iter()
                    .map(|entry| required_literal(form(entry)))
                    .collect(),
            );
            let mut gated = 0;
            for (i, entry) in entries.iter().enumerate() {
                let Some(gate) = gates.gate(i) else { continue };
                gated += 1;
                for example in &entry.valid_examples {
                    assert!(gates.present(example)[gate], "{}: {example}", entry.name);
                }
            }
            // 88 of 178 had one when this was written
            assert!(gated >= 80, "only {gated} regexes have a gate");
        }
    }
}

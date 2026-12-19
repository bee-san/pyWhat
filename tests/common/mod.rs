//! What tests of single regexes share: the matches of one regex, and timing a regex on
//! adversarial texts.
#![allow(dead_code)]

use pywhat::{Filter, Identifier, Match};
use std::time::{Duration, Instant};

/// Everything that every regex matches in `text`, with `boundaryless` as the filter of the
/// regexes that are searched for without boundaries (Python's
/// `Identifier(boundaryless=...)`).
pub fn identifier(boundaryless: Filter) -> Identifier {
    Identifier::default().with_boundaryless_filter(boundaryless)
}

/// The matches of the regex called `name` in `text`.
pub fn matches_of(identifier: &Identifier, text: &str, name: &str) -> Vec<Match> {
    identifier
        .identify(text)
        .into_iter()
        .filter(|found| found.regex.name == name)
        .collect()
}

/// What the regex called `name` matches in `text`.
pub fn matched(identifier: &Identifier, text: &str, name: &str) -> Vec<String> {
    matches_of(identifier, text, name)
        .into_iter()
        .map(|found| found.matched)
        .collect()
}

/// Whether a regex is searched for with or without boundaries.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Boundaries,
    Boundaryless,
}

/// Searches `text` for the regexes called `names`, in every one of `modes`, and fails if it
/// takes long: linear time takes milliseconds, catastrophic backtracking would take ages.
/// Python allows 2 to 5 seconds; a debug build gets much more, as fancy-regex runs many
/// times slower unoptimised.
pub fn assert_fast(names: &[&str], modes: &[Mode], id: &str, text: &str) {
    let filter = Filter::new(Some(names), &[], 0.0, 1.0).unwrap();
    let nothing = Filter::new::<&str>(Some(&[]), &[], 0.0, 1.0).unwrap();
    let limit = Duration::from_secs(if cfg!(debug_assertions) { 120 } else { 5 });
    for &mode in modes {
        let boundaryless = match mode {
            Mode::Boundaries => nothing.clone(),
            Mode::Boundaryless => filter.clone(),
        };
        let start = Instant::now();
        Identifier::default()
            .with_filter(filter.clone())
            .with_boundaryless_filter(boundaryless)
            .with_processors(vec![])
            .identify(text);
        let elapsed = start.elapsed();
        assert!(elapsed < limit, "{id}: {elapsed:?}");
    }
}

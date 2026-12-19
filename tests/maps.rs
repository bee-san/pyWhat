//! Linking coordinates to OpenStreetMap instead of Google Maps (`what --map osm`, issue
//! #263), and the links of matches, like tests/test_maps.py.

use pywhat::processors::OpenStreetMap;
use pywhat::{default_processors, regexes, Filter, Identifier, Match, Processor, RegexEntry};

const NAME: &str = "Latitude & Longitude Coordinates";
const COORDINATES: &str = "52.6169586, -1.9779857";
const GOOGLE_URL: &str = "https://www.google.com/maps/place/";
const GOOGLE_LINK: &str = "https://www.google.com/maps/place/52.6169586,-1.9779857";
const OSM_URL: &str = "https://www.openstreetmap.org/search?query=";
const OSM_LINK: &str = "https://www.openstreetmap.org/search?query=52.6169586,-1.9779857";
/// A Ripple wallet, whose regex has a URL.
const WALLET: &str = "rBPAQmwMrt7FDDPNyjwFgwSqbWZPf6SLkk";

fn entry(name: &str) -> &'static RegexEntry {
    regexes().iter().find(|entry| entry.name == name).unwrap()
}

fn coords() -> Filter {
    Filter::new(Some(&["Coords"]), &[], 0.1, 1.0).unwrap()
}

/// The links of the matches of the regex called `name`.
fn links(found: &[Match], name: &str) -> Vec<Option<String>> {
    found
        .iter()
        .filter(|m| m.regex.name == name)
        .map(Match::link)
        .collect()
}

/// The match of the coordinates regex in `text`, unprocessed.
fn coordinates_match(text: &str) -> Match {
    Identifier::default()
        .with_filter(coords())
        .with_processors(vec![])
        .identify(text)
        .into_iter()
        .find(|m| m.regex.name == NAME)
        .unwrap()
}

/// `text` with its %XX escapes decoded.
fn unquote(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            out.push(u8::from_str_radix(&text[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

// The search of OpenStreetMap

#[test]
fn query() {
    for (coordinates, query) in [
        ("52.6169586, -1.9779857", "52.6169586,-1.9779857"),
        ("53.76297,-1.9388732", "53.76297,-1.9388732"),
        ("40.741895,-73.989308", "40.741895,-73.989308"),
        ("+52.6169586, +1.9779857", "52.6169586,1.9779857"),
        ("52.6169586,   -1.9779857 ", "52.6169586,-1.9779857"),
        (
            "N 32\u{b0} 53.733 W 096\u{b0} 48.358",
            "N32\u{b0}53.733W096\u{b0}48.358",
        ),
        (
            "41\u{b0}24'12.2\" N 2\u{b0}10'26.5\" E",
            "41\u{b0}24'12.2\"N2\u{b0}10'26.5\"E",
        ),
        ("77\u{b0} 30' 29.9988\" N", "77\u{b0}30'29.9988\"N"),
        // The space between two numbers is kept: 2 minutes 12.2 seconds
        (
            "41\u{b0} 2 12.2 N 2\u{b0} 10 26.5 E",
            "41\u{b0}2 12.2N2\u{b0}10 26.5E",
        ),
        // The notation of Google Maps, which OpenStreetMap does not understand
        ("@13.923404,101.3395163,17z", "13.923404,101.3395163"),
        ("@13.923404,101.3395163,17Z", "13.923404,101.3395163"),
        ("@-33.8688,151.2093,12.5z", "-33.8688,151.2093"),
    ] {
        assert_eq!(OpenStreetMap::query(coordinates), query, "{coordinates}");
    }
}

#[test]
fn links_of_the_examples() {
    // Every example of the regex links to a search for its coordinates
    let examples = &entry(NAME).valid_examples;
    assert!(!examples.is_empty());
    for example in examples {
        let processed = OpenStreetMap.process(coordinates_match(example)).unwrap();
        let link = processed.link.clone().unwrap();
        assert!(
            link.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"%,.:/?=_-".contains(&b)),
            "{link}"
        );
        let query = link.strip_prefix(OSM_URL).unwrap();
        assert_eq!(unquote(query), OpenStreetMap::query(example), "{example}");
    }
}

#[test]
fn processor() {
    let processed = OpenStreetMap
        .process(coordinates_match(COORDINATES))
        .unwrap();
    assert_eq!(processed.matched, COORDINATES);
    assert_eq!(processed.url.as_deref(), Some(OSM_URL));
    assert_eq!(processed.link.as_deref(), Some(OSM_LINK));
    assert_eq!(processed.description, None);
}

#[test]
fn processor_names_are_regexes_in_the_database() {
    assert_eq!(OpenStreetMap.names(), [NAME]);
    // The default link is the one that OpenStreetMap replaces
    assert_eq!(entry(NAME).url.as_deref(), Some(GOOGLE_URL));
}

#[test]
fn openstreetmap_is_not_a_default_processor() {
    assert!(default_processors()
        .iter()
        .all(|processor| !processor.names().contains(&NAME)));
}

// The links of matches (printer.get_link())

#[test]
fn link_of_a_processor() {
    let mut found = coordinates_match(COORDINATES);
    found.link = Some(OSM_LINK.to_string());
    assert_eq!(found.link().as_deref(), Some(OSM_LINK));
}

#[test]
fn link_from_the_url_of_the_regex() {
    // Without the spaces of the match
    assert_eq!(
        coordinates_match(COORDINATES).link().as_deref(),
        Some(GOOGLE_LINK)
    );
}

#[test]
fn no_link_without_a_url() {
    let mut found = coordinates_match(COORDINATES);
    found.matched = "THM{hello}".into();
    for (url, link) in [(None, None), (Some(""), None)] {
        found.url = url.map(str::to_string);
        found.link = link;
        assert_eq!(found.link(), None);
    }
}

// Identifier

#[test]
fn identifier_links_to_google_maps_by_default() {
    let found = Identifier::default()
        .with_filter(coords())
        .identify(COORDINATES);
    assert_eq!(links(&found, NAME), [Some(GOOGLE_LINK.to_string())]);
    for m in &found {
        // Unchanged, e.g. in the JSON output
        assert_eq!(m.link, None);
        assert_eq!(m.url.as_deref(), Some(GOOGLE_URL));
        assert!(m.to_json_value(true)["Regex Pattern"].get("Link").is_none());
    }
}

#[test]
fn identifier_links_to_openstreetmap() {
    let mut processors = default_processors();
    processors.push(Box::new(OpenStreetMap));
    let identifier = Identifier::default()
        .with_filter(coords())
        .with_processors(processors);
    assert_eq!(
        links(&identifier.identify(COORDINATES), NAME),
        [Some(OSM_LINK.to_string())]
    );
    // No processors turns it off
    let unprocessed = identifier.with_processors(vec![]);
    assert_eq!(
        links(&unprocessed.identify(COORDINATES), NAME),
        [Some(GOOGLE_LINK.to_string())]
    );
    let only_osm = unprocessed.with_processors(vec![Box::new(OpenStreetMap)]);
    assert_eq!(
        links(&only_osm.identify(COORDINATES), NAME),
        [Some(OSM_LINK.to_string())]
    );
    // test_regex_identifier_links_to_openstreetmap
    assert_eq!(
        links(&only_osm.identify("@13.923404,101.3395163,17z"), NAME),
        [Some(format!("{OSM_URL}13.923404,101.3395163"))]
    );
}

#[test]
fn openstreetmap_only_changes_the_links_of_coordinates() {
    let identifier = Identifier::default().with_processors(vec![Box::new(OpenStreetMap)]);
    let mut found = identifier.identify(COORDINATES);
    found.extend(identifier.identify(WALLET));
    assert_eq!(links(&found, NAME), [Some(OSM_LINK.to_string())]);
    assert_eq!(
        links(&found, "Ripple (XRP) Wallet Address"),
        [Some(format!("https://xrpscan.com/account/{WALLET}"))]
    );
}

#[test]
fn openstreetmap_does_not_change_the_database() {
    let identifier = Identifier::default()
        .with_filter(coords())
        .with_processors(vec![Box::new(OpenStreetMap)]);
    assert_eq!(
        links(&identifier.identify(COORDINATES), NAME),
        [Some(OSM_LINK.to_string())]
    );
    assert_eq!(entry(NAME).url.as_deref(), Some(GOOGLE_URL));
    assert!(entry(NAME).to_json_value().get("Link").is_none());
    let found = Identifier::default()
        .with_filter(coords())
        .identify(COORDINATES);
    assert_eq!(links(&found, NAME), [Some(GOOGLE_LINK.to_string())]);
}

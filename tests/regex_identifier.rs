//! Matches of single regexes, like tests/test_regex_identifier.py: their descriptions
//! (children), exploits and international URLs. Every example of the regex files is
//! checked by tests/examples.rs (test_regex_valid_match and test_regex_invalid_match).

use pywhat::{Filter, Identifier, Match};

/// The anchored identifier of `RegexIdentifier.check()`, every rarity.
fn every_rarity() -> Identifier {
    Identifier::default().with_filter(Filter::default().with_min_rarity(0.0))
}

/// The first match of `RegexIdentifier().check([text])`: anchored regexes only.
fn first(text: &str) -> Match {
    let anchored = Filter::new::<&str>(Some(&[]), &[], 0.1, 1.0).unwrap();
    Identifier::default()
        .with_boundaryless_filter(anchored)
        .identify(text)
        .remove(0)
}

#[test]
fn international_url() {
    // The TLD is not in punycode (xn--p1ai)
    let found = every_rarity().identify(
        "http://\u{43f}\u{430}\u{43f}\u{438}\u{440}\u{43e}\u{441}\u{43a}\u{430}.\u{440}\u{444}",
    );
    assert!(found
        .iter()
        .any(|m| m.regex.name.contains("Uniform Resource Locator (URL)")));
}

#[cfg(feature = "mac-vendors")]
#[test]
fn match_description() {
    // Fake keys, in parts so that secret scanners don't take them for leaked ones
    let cases: &[(&str, &str)] = &[
        ("00:00:00:00:00:00", "Xerox Corp"),
        ("00-00-00-00-00-00", "Xerox Corp"),
        ("0000.0000.0000", "Xerox Corp"),
        ("+1-202-555-0156", "United States"),
        ("+662025550156", "Thailand"),
        ("+356 202 555 0156", "Malta"),
        (concat!("AK", "IAIOSFODNN7EXAMPLE"), "Long-term access key"),
        (
            concat!("AS", "IAY34FZKBOKMUTVV7A"),
            "Temporary (AWS STS) access key",
        ),
        (concat!("AI", "DACKCEVSQ6C2EXAMPLE"), "IAM user"),
        (concat!("AR", "OADBQP57FF2AEXAMPLE"), "Role"),
    ];
    for &(text, description) in cases {
        let found = first(text);
        assert!(
            found
                .description
                .as_deref()
                .unwrap_or("")
                .contains(description),
            "{text}: {:?}",
            found.description
        );
    }
}

#[test]
fn mastercard_number_has_no_issuer() {
    // The issuer bank names were removed in 6.0.0, as the terms of their source forbid
    // redistribution (docs/data-sources.md); the regex still identifies the number
    for text in ["5409010000000005", "5409 0100 0000 0005"] {
        let found = first(text);
        assert_eq!(found.regex.name, "MasterCard Number");
        assert_eq!(found.description, None);
        let json = found.to_json_value(true);
        assert_eq!(
            json["Regex Pattern"]["Description"],
            serde_json::Value::Null
        );
        assert!(json["Regex Pattern"].get("Children").is_none());
    }
}

#[test]
fn match_exploit() {
    let cases: &[(&str, &str)] = &[
        (
            concat!(
                "xo",
                "xp-514654431830-843187921057-792480346180-d44d2r9b71f954o8z2k5llt41ovpip6v"
            ),
            concat!(
                "https://slack.com/api/auth.test?token=xo",
                "xp-514654431830-843187921057-792480346180-d44d2r9b71f954o8z2k5llt41ovpip6v"
            ),
        ),
        (
            concat!("xo", "xb-51465443183-hgvhXVd2ISC2x7gaoRWBOUdQ"),
            concat!(
                "https://slack.com/api/auth.test?token=xo",
                "xb-51465443183-hgvhXVd2ISC2x7gaoRWBOUdQ"
            ),
        ),
    ];
    for &(text, exploit) in cases {
        assert!(first(text).exploit.unwrap().contains(exploit), "{text}");
    }
}

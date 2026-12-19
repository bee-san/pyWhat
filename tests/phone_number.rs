//! The phone number regex, like tests/test_phone_number.py: whole numbers, not the numbers
//! of issue #240, and the country of a number in text.

mod common;

use common::Mode::Boundaryless;
use common::{assert_fast, matched};
use pywhat::{Filter, Identifier};

const PHONE: &str = "Phone Number";

fn everything() -> Filter {
    Filter::default().with_min_rarity(0.0)
}

/// Python's `Identifier(dist=Distribution(EVERYTHING))`, with the default boundaryless
/// filter or `boundaryless`.
fn identifier(boundaryless: Option<Filter>) -> Identifier {
    let identifier = Identifier::default().with_filter(everything());
    match boundaryless {
        Some(filter) => identifier.with_boundaryless_filter(filter),
        None => identifier,
    }
}

fn numbers(text: &str, boundaryless: Option<Filter>) -> Vec<String> {
    matched(&identifier(boundaryless), text, PHONE)
}

#[test]
fn issue_240_numbers_are_not_phone_numbers() {
    let cases: &[&str] = &[
        "0000000000000",
        "0123456789",
        "3333333333333",
        "3333333333",
        "4444444444444",
        "22223333333",
        "-1606586780",
    ];
    for &text in cases {
        assert!(numbers(text, None).is_empty(), "{text}");
        assert!(numbers(text, Some(everything())).is_empty(), "{text}");
    }
}

#[test]
fn phone_number_is_fully_matched() {
    let cases: &[&str] = &[
        "202-555-0178",
        "202.555.0178",
        "202 555-0178",
        "(202) 555-0178",
        "(202)555-0178",
        "(202) 555 0178",
        "1-800-555-0199",
        "1 (800) 555-0199",
        "1.800.555.0199",
        "+1-202-555-0156",
        "+1 (202) 555-0156",
        "+1.202.555.0156",
        "+12025550156",
        "+1606586780",
        "+662025550156",
        "+356 202 555 0156",
        "+91 (385) 985 2821",
        "+91 98765 43210",
        "+44 20 7946 0958",
        "+44 (0)20 7946 0958",
        "+442079460958",
        "+49 30 901820",
        "+49 (0)30 901820",
        "+33 1 23 45 67 89",
        "+7 (495) 123-45-67",
        "+81 3-1234-5678",
        "+86 138 0013 8000",
        "+55 11 91234-5678",
        "+61 2 9876 5432",
        "+1.2025550156",
        "+44.2079460958",
        "+7.4951234567",
        "+356.21234567",
        "+123456789012345",
        "202-555-0178 x123",
        "202-555-0178 ext. 1234",
        "+44 20 7946 0958 ext 12",
    ];
    for &number in cases {
        assert_eq!(numbers(number, None), [number]);
        // Without the spaces around it, in boundaryless mode too
        assert_eq!(
            numbers(&format!("Call {number} today"), Some(everything())),
            [number]
        );
    }
}

#[test]
fn text_is_not_a_phone_number() {
    let cases: &[&str] = &[
        "2025550178",
        "12025550178",
        "1637093119",
        "123-456-7890",
        "012-345-6789",
        "202-155-0178",
        "(102) 555-0178",
        "555-0178",
        "202-555-01789",
        "+1234567",
        "+123456789",
        "+1234567890123456",
        "+0123456789",
        "+3.14159265",
        "+3.14159265358979",
        "+12345678.90",
        "+1.2345678901e+02",
        "+40.7127753",
        "+192.168.100.200",
        "202 555 0178",
        "+1 (202 555 0156",
        "+1 202) 555 0156",
        "+1 202  555 0156",
        "2021-12-02",
        "13-08-1987",
        "001-01-0001",
        "4111 1111 1111 1111",
        "4111-1111-1111-1111",
    ];
    for &text in cases {
        assert!(numbers(text, None).is_empty(), "{text}");
    }
}

#[test]
fn phone_numbers_in_text() {
    let cases: &[(&str, &[&str])] = &[
        (
            "fajfdk;fa+91 (385) 985 2821kl;fajf;la",
            &["+91 (385) 985 2821"],
        ),
        ("(+1 202 555 0156)", &["+1 202 555 0156"]),
        ("Phone: (202) 555-0178.", &["(202) 555-0178"]),
        ("{\"phone\": \"+14155552671\"}", &["+14155552671"]),
        ("tel:+1-202-555-0156;ext=1", &["+1-202-555-0156"]),
        ("Call +44 20 7946 0958 (9am-5pm)", &["+44 20 7946 0958"]),
        (
            "Tel: +44 20 7946 0958, Fax: +44 20 7946 0959",
            &["+44 20 7946 0958", "+44 20 7946 0959"],
        ),
        (
            "202-555-0156 or 202-555-0178",
            &["202-555-0156", "202-555-0178"],
        ),
        ("Registrant Phone: +1.4155552671\n", &["+1.4155552671"]),
        ("11-202-555-0178", &[]),
        ("2021-202-555-0178", &[]),
        ("202-555-0178-9", &[]),
        ("202-555-0178.5", &[]),
        ("id=12345678902", &[]),
        ("Order 3333333333 shipped", &[]),
        ("Balance: +12345678.90", &[]),
        ("x = 1.5e+1234567890", &[]),
        ("y = +1.2345678901e+02", &[]),
        ("0x52908400098527886E0F7030069857D2E4169EE7", &[]),
        ("1.0.0+20130313144700", &[]),
        ("800 900 1000", &[]),
    ];
    for &(text, expected) in cases {
        assert_eq!(numbers(text, Some(everything())), expected, "{text}");
    }
}

#[cfg(feature = "children")]
#[test]
fn country_of_phone_number_in_text() {
    // The space before the "+" used to be part of the match, so the country code was not
    // found
    let cases: &[(&str, &str)] = &[
        ("+1-202-555-0156", "United States"),
        ("Tel: +44 20 7946 0958", "United Kingdom"),
        ("call +91 98765 43210 now", "India"),
        ("Phone: +44.2079460958", "United Kingdom"),
    ];
    for &(text, country) in cases {
        let found = common::matches_of(&identifier(Some(everything())), text, PHONE);
        assert_eq!(found.len(), 1, "{text}");
        assert_eq!(
            found[0].description.as_deref(),
            Some(format!("Location(s): {country}").as_str())
        );
    }
}

#[test]
fn phone_number_regex_does_not_backtrack_catastrophically() {
    for (id, text) in [
        ("spaces", " ".repeat(50000)),
        ("digits", "1".repeat(50000)),
        ("plus and digits", format!("+{}", "2".repeat(50000))),
        ("country codes", "+1 ".repeat(20000)),
        ("brackets", "+1 (1)".repeat(10000)),
        ("area codes", "(202) ".repeat(10000)),
        ("unfinished numbers", "202-555-".repeat(10000)),
        ("decimals", "+1.2".repeat(10000)),
        ("long WHOIS number", format!("+44.{}", "2".repeat(50000))),
        (
            "long extension",
            format!("202-555-0178 x{}", "1".repeat(50000)),
        ),
    ] {
        assert_fast(&[PHONE], &[Boundaryless], id, &text);
    }
}

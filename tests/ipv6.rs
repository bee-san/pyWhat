//! IPv6 addresses, like tests/test_ipv6.py: `::` alone, and `::` between names, is not an
//! address (issue #201).

use pywhat::{Filter, Identifier, Match};

/// The matches of the regexes tagged IPv6 in `text`.
fn ipv6(text: &str, boundaryless: Option<Filter>) -> Vec<Match> {
    let identifier = match boundaryless {
        Some(filter) => Identifier::default().with_boundaryless_filter(filter),
        None => Identifier::default(),
    };
    identifier
        .identify(text)
        .into_iter()
        .filter(|found| found.tags.iter().any(|tag| tag == "IPv6"))
        .collect()
}

#[test]
fn ipv6_rejects_lone_double_colon() {
    assert!(ipv6("::", None).is_empty());
}

#[test]
fn ipv6_rejects_scope_operator_false_positive_in_boundaryless_mode() {
    assert!(ipv6("std::vector<int> v(10);", Some(Filter::default())).is_empty());
}

#[test]
fn ipv6_rejects_multiple_double_colons() {
    assert!(ipv6("::::", None).is_empty());
}

#[test]
fn ipv6_matches_loopback() {
    assert!(!ipv6("::1", None).is_empty());
}

#[test]
fn ipv6_matches_compressed_addresses() {
    for address in ["2001:db8::1", "fe80::1", "2001::", "fe80::"] {
        assert!(!ipv6(address, None).is_empty(), "{address}");
    }
}

#[test]
fn ipv6_matches_full_address() {
    assert!(!ipv6("2001:0db8:85a3:0000:0000:8a2e:0370:7334", None).is_empty());
}

#[test]
fn ipv6_matches_bracketed_with_numeric_port() {
    assert!(!ipv6("[2001:db8::1]:8080", None).is_empty());
}

#[test]
fn ipv6_rejects_bracketed_with_hex_port() {
    // Ports are decimal
    assert!(ipv6("[2001:db8::1]:808a", None).is_empty());
}

#[test]
fn ipv6_matches_uppercase_hex() {
    // IPv6 hex digits are case-insensitive (RFC 4291)
    for address in [
        "2001:DB8::1",
        "FE80::1",
        "2001:0DB8:85A3:0000:0000:8A2E:0370:7334",
        "2001:db8:3333:4444:CCCC:DDDD:EEEE:FFFF",
    ] {
        assert!(!ipv6(address, None).is_empty(), "{address}");
    }
}

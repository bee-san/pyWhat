//! Validators (checksums) of the regexes in `pywhat/Data/regexes/ids.json`: add a function,
//! document what it checks and how many random strings pass it, name it in [`VALIDATORS`],
//! and test it. Pure Rust only (the crate builds for wasm32).
//!
//! * `iban`: ISO 13616's check of an IBAN: with its first four characters moved to the end
//!   and letters read as 10 to 35, the number is 1 modulo 97 (ISO 7064 MOD 97-10). Spaces are
//!   ignored. The country code must be one in SWIFT's IBAN registry, and the IBAN as long as
//!   that country's. About 1 in 97 random strings of the right country and length pass.
//! * `orcid`: the ISO 7064 MOD 11-2 check character of an ORCID iD (`X` for 10). Hyphens and
//!   a leading `https://orcid.org/` are ignored. 1 in 11 random iDs pass.
//! * `isbn-13`: the check digit of an ISBN-13 (EAN-13: weights 1 and 3, modulo 10). Hyphens
//!   are ignored. 1 in 10 random numbers pass.

/// The validators of this area, by the name that a regex gives in its `"Validator"`: add
/// `("name", function)`.
pub(super) const VALIDATORS: super::Table =
    &[("iban", iban), ("orcid", orcid), ("isbn-13", isbn_13)];

/// The length of the IBANs of each country in SWIFT's IBAN registry.
#[rustfmt::skip]
const IBAN_LENGTHS: &[(&[u8; 2], usize)] = &[
    (b"AD", 24), (b"AE", 23), (b"AL", 28), (b"AT", 20), (b"AZ", 28), (b"BA", 20), (b"BE", 16),
    (b"BG", 22), (b"BH", 22), (b"BI", 27), (b"BR", 29), (b"BY", 28), (b"CH", 21), (b"CR", 22),
    (b"CY", 28), (b"CZ", 24), (b"DE", 22), (b"DJ", 27), (b"DK", 18), (b"DO", 28), (b"EE", 20),
    (b"EG", 29), (b"ES", 24), (b"FI", 18), (b"FK", 18), (b"FO", 18), (b"FR", 27), (b"GB", 22),
    (b"GE", 22), (b"GI", 23), (b"GL", 18), (b"GR", 27), (b"GT", 28), (b"HN", 28), (b"HR", 21),
    (b"HU", 28), (b"IE", 22), (b"IL", 23), (b"IQ", 23), (b"IS", 26), (b"IT", 27), (b"JO", 30),
    (b"KW", 30), (b"KZ", 20), (b"LB", 28), (b"LC", 32), (b"LI", 21), (b"LT", 20), (b"LU", 20),
    (b"LV", 21), (b"LY", 25), (b"MC", 27), (b"MD", 24), (b"ME", 22), (b"MK", 19), (b"MN", 20),
    (b"MR", 27), (b"MT", 31), (b"MU", 30), (b"NI", 28), (b"NL", 18), (b"NO", 15), (b"OM", 23),
    (b"PK", 24), (b"PL", 28), (b"PS", 29), (b"PT", 25), (b"QA", 29), (b"RO", 24), (b"RS", 22),
    (b"RU", 33), (b"SA", 24), (b"SC", 31), (b"SD", 18), (b"SE", 24), (b"SI", 19), (b"SK", 24),
    (b"SM", 27), (b"SO", 23), (b"ST", 25), (b"SV", 28), (b"TL", 23), (b"TN", 24), (b"TR", 26),
    (b"UA", 29), (b"VA", 22), (b"VG", 24), (b"XK", 20), (b"YE", 30),
];

/// Whether `text` is an IBAN of a country in SWIFT's registry, of that country's length, whose
/// check digits are right.
pub fn iban(text: &str) -> bool {
    let compact: Vec<u8> = text.bytes().filter(|&b| b != b' ').collect();
    if compact.len() < 4 || !compact.iter().all(u8::is_ascii_alphanumeric) {
        return false;
    }
    let country = [compact[0], compact[1]];
    if !IBAN_LENGTHS
        .iter()
        .any(|(code, length)| **code == country && *length == compact.len())
    {
        return false;
    }
    let (head, tail) = compact.split_at(4);
    let mut remainder: u32 = 0;
    for &b in tail.iter().chain(head) {
        let value = match b {
            b'0'..=b'9' => u32::from(b - b'0'),
            b'A'..=b'Z' => u32::from(b - b'A') + 10,
            b'a'..=b'z' => u32::from(b - b'a') + 10,
            _ => return false,
        };
        remainder = if value < 10 {
            (remainder * 10 + value) % 97
        } else {
            (remainder * 100 + value) % 97
        };
    }
    remainder == 1
}

/// Whether `text` is an ORCID iD whose check character is right.
pub fn orcid(text: &str) -> bool {
    let id = text
        .strip_prefix("https://orcid.org/")
        .or_else(|| text.strip_prefix("http://orcid.org/"))
        .unwrap_or(text);
    let chars: Vec<u8> = id.bytes().filter(|&b| b != b'-').collect();
    let Some((&check, digits)) = chars.split_last() else {
        return false;
    };
    if digits.len() != 15 || !digits.iter().all(u8::is_ascii_digit) {
        return false;
    }
    let mut total: u32 = 0;
    for &d in digits {
        total = (total + u32::from(d - b'0')) * 2;
    }
    let expected = (12 - total % 11) % 11;
    match check {
        b'X' => expected == 10,
        b'0'..=b'9' => expected == u32::from(check - b'0'),
        _ => false,
    }
}

/// Whether `text` is an ISBN-13 whose check digit is right.
pub fn isbn_13(text: &str) -> bool {
    let digits: Vec<u32> = text
        .bytes()
        .filter(|&b| b != b'-' && b != b' ')
        .map(|b| {
            if b.is_ascii_digit() {
                u32::from(b - b'0')
            } else {
                99
            }
        })
        .collect();
    if digits.len() != 13 || digits.contains(&99) {
        return false;
    }
    let sum: u32 = digits
        .iter()
        .enumerate()
        .map(|(i, d)| if i % 2 == 0 { *d } else { d * 3 })
        .sum();
    sum.is_multiple_of(10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ibans() {
        // The examples of the European Committee for Banking Standards
        assert!(iban("GB82WEST12345698765432"));
        assert!(iban("GB82 WEST 1234 5698 7654 32"));
        assert!(iban("DE89370400440532013000"));
        assert!(iban("FR1420041010050500013M02606"));
        assert!(!iban("GB83WEST12345698765432"));
        assert!(!iban("GB82WEST1234569876543"));
        assert!(!iban("GB82"));
        assert!(!iban("GB82-WEST12345698765432"));
        // a country not in the registry, and the length of another country
        assert!(!iban("XX82WEST12345698765432"));
        assert!(!iban("DE82WEST12345698765432123"));
    }

    #[test]
    fn orcids() {
        // ORCID's documentation examples
        assert!(orcid("0000-0002-1825-0097"));
        assert!(orcid("https://orcid.org/0000-0001-5109-3700"));
        assert!(orcid("0000-0002-1694-233X"));
        assert!(!orcid("0000-0002-1825-0098"));
        assert!(!orcid("0000-0002-1825-009"));
        assert!(!orcid("0000-0002-1694-233Y"));
    }

    #[test]
    fn isbns() {
        assert!(isbn_13("9780306406157"));
        assert!(isbn_13("978-0-306-40615-7"));
        assert!(!isbn_13("9780306406158"));
        assert!(!isbn_13("978030640615"));
        assert!(!isbn_13("978030640615X"));
    }
}

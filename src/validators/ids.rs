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
//!   are ignored. 1 in 10 random numbers pass. ISMNs (979-0) have the same check digit.
//! * `isbn-10`: the check character of a 10 digit ISBN: weights 10 to 2, modulo 11, `X` for
//!   10. A leading `ISBN` or `ISBN-10`, `:`, spaces and hyphens are ignored. 1 in 11 pass.
//! * `issn`: the check character of an ISSN: weights 8 to 2, modulo 11, `X` for 10. A leading
//!   `ISSN`, `:`, spaces and the hyphen are ignored. 1 in 11 pass.
//! * `vin`: the check digit in position 9 of a VIN (49 CFR 565.15(c)): letters have the values
//!   of its Table III, the weights are 8 7 6 5 4 3 2 10 0 9 8 7 6 5 4 3 2, and the sum modulo
//!   11 is the check digit (`X` for 10). 1 in 11 pass.
//! * `isin`: an ISIN's check digit: letters become 10 to 35, then the Luhn check (the
//!   "Double-Add-Double" modulus 10) of the digits. About 1 in 10 pass.
//! * `lei`: ISO 17442: letters become 10 to 35, and the number is 1 modulo 97 (ISO 7064
//!   MOD 97-10). 1 in 97 pass.
//! * `aadhaar`: the Verhoeff check digit of an Aadhaar number (UIDAI). Spaces are ignored. 1 in
//!   10 pass.
//! * `cnpj`: the two check digits of a CNPJ (Receita Federal's manual for alphanumeric CNPJs,
//!   which also holds for numeric ones): characters have their ASCII value minus 48, weights 2
//!   to 9 from the right, modulo 11. Dots, the slash and the hyphen are ignored. 1 in 100 pass.
//! * `nif`: the letter of a Spanish DNI or NIE (Ministerio del Interior): the number modulo 23,
//!   with X, Y and Z of an NIE read as 0, 1 and 2. A hyphen is ignored. 1 in 23 pass.
//! * `nir`: the key of a French NIR (INSEE): 97 minus the 13 digit number modulo 97, with 2A
//!   and 2B (Corsica) read as 19 and 18. Spaces are ignored. 1 in 97 pass.
//! * `abn`: an Australian Business Number (ABR): with 1 taken from its first digit, the sum of
//!   its digits times 10 1 3 5 7 9 11 13 15 17 19 is a multiple of 89. Spaces are ignored. 1 in
//!   89 pass.
//! * `china-resident-id`: GB 11643-1999's ISO 7064 MOD 11-2 check character (`X` for 10).
//!   1 in 11 pass.
//! * `upu-s10`: the check digit of a UPU S10 item identifier: weights 8 6 4 2 3 5 9 7, 11 minus
//!   the sum modulo 11, 0 for 10 and 5 for 11. Spaces are ignored. About 1 in 10 pass.
//! * `usps-impb`: the MOD 10 check digit of a USPS tracking number (Publication 199): from the
//!   right, the digits next to the check digit and every second one after it count three
//!   times. Spaces are ignored. 1 in 10 pass.

/// The validators of this area, by the name that a regex gives in its `"Validator"`: add
/// `("name", function)`.
pub(super) const VALIDATORS: super::Table = &[
    ("iban", iban),
    ("orcid", orcid),
    ("isbn-13", isbn_13),
    ("isbn-10", isbn_10),
    ("issn", issn),
    ("vin", vin),
    ("isin", isin),
    ("lei", lei),
    ("aadhaar", aadhaar),
    ("cnpj", cnpj),
    ("nif", nif),
    ("nir", nir),
    ("abn", abn),
    ("china-resident-id", china_resident_id),
    ("upu-s10", upu_s10),
    ("usps-impb", usps_impb),
];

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

/// `text` without the bytes in `skip`.
fn without(text: &str, skip: &[u8]) -> Vec<u8> {
    text.bytes().filter(|b| !skip.contains(b)).collect()
}

/// The digits of `chars` if they are all ASCII digits.
fn digit_values(chars: &[u8]) -> Option<Vec<u32>> {
    chars
        .iter()
        .map(|&b| b.is_ascii_digit().then(|| u32::from(b - b'0')))
        .collect()
}

/// A modulus 11 check character (`X` for 10) of digits weighted from `chars.len() + 1` down
/// to 2, as ISBN-10 and ISSN have.
fn mod_11_check(chars: &[u8]) -> bool {
    let Some((&check, body)) = chars.split_last() else {
        return false;
    };
    let Some(digits) = digit_values(body) else {
        return false;
    };
    let top = digits.len() as u32 + 1;
    let sum: u32 = digits.iter().zip((2..=top).rev()).map(|(d, w)| d * w).sum();
    let expected = (11 - sum % 11) % 11;
    match check {
        b'X' => expected == 10,
        b'0'..=b'9' => expected == u32::from(check - b'0'),
        _ => false,
    }
}

/// Whether `text` is a 10 digit ISBN whose check character is right.
pub fn isbn_10(text: &str) -> bool {
    let rest = text
        .strip_prefix("ISBN-10")
        .or_else(|| text.strip_prefix("ISBN"))
        .unwrap_or(text);
    let chars = without(rest, b"-: ");
    chars.len() == 10 && mod_11_check(&chars)
}

/// Whether `text` is an ISSN whose check character is right.
pub fn issn(text: &str) -> bool {
    let rest = text.strip_prefix("ISSN").unwrap_or(text);
    let chars = without(rest, b"-: ");
    chars.len() == 8 && mod_11_check(&chars)
}

/// The value of a VIN character in 49 CFR 565.15 Table III (I, O and Q have none).
fn vin_value(b: u8) -> Option<u32> {
    let value = match b {
        b'0'..=b'9' => b - b'0',
        b'A'..=b'H' => b - b'A' + 1,
        b'J'..=b'N' => b - b'J' + 1,
        b'P' => 7,
        b'R' => 9,
        b'S'..=b'Z' => b - b'S' + 2,
        _ => return None,
    };
    Some(u32::from(value))
}

/// Whether `text` is a VIN whose check digit (position 9) is right.
pub fn vin(text: &str) -> bool {
    const WEIGHTS: [u32; 17] = [8, 7, 6, 5, 4, 3, 2, 10, 0, 9, 8, 7, 6, 5, 4, 3, 2];
    let chars = text.as_bytes();
    if chars.len() != 17 {
        return false;
    }
    let mut sum = 0;
    for (&b, weight) in chars.iter().zip(WEIGHTS) {
        let Some(value) = vin_value(b) else {
            return false;
        };
        sum += value * weight;
    }
    match (sum % 11, chars[8]) {
        (10, b'X') => true,
        (remainder, check) => check.is_ascii_digit() && remainder == u32::from(check - b'0'),
    }
}

/// The digits of an alphanumeric code with letters read as 10 to 35 (ISO 7064 and ISIN), as a
/// string of ASCII digits.
fn letters_as_numbers(chars: &[u8]) -> Option<String> {
    let mut out = String::with_capacity(chars.len() * 2);
    for &b in chars {
        match b {
            b'0'..=b'9' => out.push(char::from(b)),
            b'A'..=b'Z' => out.push_str(&(u32::from(b - b'A') + 10).to_string()),
            _ => return None,
        }
    }
    Some(out)
}

/// Whether `text` is an ISIN whose check digit is right.
pub fn isin(text: &str) -> bool {
    let chars = text.as_bytes();
    chars.len() == 12
        && chars[..2].iter().all(u8::is_ascii_uppercase)
        && letters_as_numbers(chars).is_some_and(|digits| super::luhn(&digits))
}

/// Whether `text` is an LEI whose check digits are right.
pub fn lei(text: &str) -> bool {
    let chars = text.as_bytes();
    if chars.len() != 20 || !chars[18..].iter().all(u8::is_ascii_digit) {
        return false;
    }
    letters_as_numbers(chars).is_some_and(|digits| {
        digits.bytes().fold(0, |remainder, d| {
            (remainder * 10 + u32::from(d - b'0')) % 97
        }) == 1
    })
}

/// Whether `text` is an Aadhaar number whose Verhoeff check digit is right.
pub fn aadhaar(text: &str) -> bool {
    // The multiplication table of the dihedral group D5, the permutation applied to the
    // digit in each position (modulo 8), as in Verhoeff's scheme
    const D: [[u8; 10]; 10] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        [1, 2, 3, 4, 0, 6, 7, 8, 9, 5],
        [2, 3, 4, 0, 1, 7, 8, 9, 5, 6],
        [3, 4, 0, 1, 2, 8, 9, 5, 6, 7],
        [4, 0, 1, 2, 3, 9, 5, 6, 7, 8],
        [5, 9, 8, 7, 6, 0, 4, 3, 2, 1],
        [6, 5, 9, 8, 7, 1, 0, 4, 3, 2],
        [7, 6, 5, 9, 8, 2, 1, 0, 4, 3],
        [8, 7, 6, 5, 9, 3, 2, 1, 0, 4],
        [9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
    ];
    const P: [[u8; 10]; 8] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        [1, 5, 7, 6, 2, 8, 3, 0, 9, 4],
        [5, 8, 0, 3, 7, 9, 6, 1, 4, 2],
        [8, 9, 1, 6, 0, 4, 3, 5, 2, 7],
        [9, 4, 5, 3, 1, 2, 6, 8, 7, 0],
        [4, 2, 8, 6, 5, 7, 3, 9, 0, 1],
        [2, 7, 9, 3, 8, 0, 6, 4, 1, 5],
        [7, 0, 4, 6, 9, 1, 3, 2, 5, 8],
    ];
    let chars = without(text, b" ");
    if chars.len() != 12 || !chars.iter().all(u8::is_ascii_digit) {
        return false;
    }
    let check = chars.iter().rev().enumerate().fold(0, |c, (i, &b)| {
        D[usize::from(c)][usize::from(P[i % 8][usize::from(b - b'0')])]
    });
    check == 0
}

/// A CNPJ check digit of `chars` (values: ASCII minus 48; weights 2 to 9 from the right).
fn cnpj_digit(chars: &[u8]) -> u32 {
    let sum: u32 = chars
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &b)| u32::from(b - b'0') * (i as u32 % 8 + 2))
        .sum();
    match sum % 11 {
        0 | 1 => 0,
        remainder => 11 - remainder,
    }
}

/// Whether `text` is a CNPJ (numeric, or alphanumeric) whose two check digits are right.
pub fn cnpj(text: &str) -> bool {
    let chars = without(text, b"./-");
    if chars.len() != 14
        || !chars[..12]
            .iter()
            .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
        || !chars[12..].iter().all(u8::is_ascii_digit)
    {
        return false;
    }
    let first = cnpj_digit(&chars[..12]);
    let second = cnpj_digit(&chars[..13]);
    first == u32::from(chars[12] - b'0') && second == u32::from(chars[13] - b'0')
}

/// Whether `text` is a Spanish DNI (8 digits) or NIE (X, Y or Z and 7 digits) whose letter is
/// right.
pub fn nif(text: &str) -> bool {
    const LETTERS: &[u8; 23] = b"TRWAGMYFPDXBNJZSQVHLCKE";
    let chars = without(text, b"-");
    let Some((&letter, body)) = chars.split_last() else {
        return false;
    };
    let (first, digits) = match body.split_first() {
        Some((b'X', rest)) => (0, rest),
        Some((b'Y', rest)) => (1, rest),
        Some((b'Z', rest)) => (2, rest),
        _ => (0, body),
    };
    if body.len() != 8 || !digits.iter().all(u8::is_ascii_digit) {
        return false;
    }
    let number = digits
        .iter()
        .fold(first, |n, &b| n * 10 + u32::from(b - b'0'));
    LETTERS[(number % 23) as usize] == letter
}

/// Whether `text` is a French NIR whose key is right.
pub fn nir(text: &str) -> bool {
    let mut chars = without(text, b" ");
    if chars.len() != 15 {
        return false;
    }
    // Corsica: 2A and 2B (positions 6 and 7) count as 19 and 18
    match &chars[5..7] {
        b"2A" => chars[5..7].copy_from_slice(b"19"),
        b"2B" => chars[5..7].copy_from_slice(b"18"),
        _ => {}
    }
    let Some(digits) = digit_values(&chars) else {
        return false;
    };
    let number = digits[..13]
        .iter()
        .fold(0u64, |n, &d| n * 10 + u64::from(d));
    let key = u64::from(digits[13] * 10 + digits[14]);
    97 - number % 97 == key
}

/// Whether `text` is an Australian Business Number whose check digits are right.
pub fn abn(text: &str) -> bool {
    const WEIGHTS: [i64; 11] = [10, 1, 3, 5, 7, 9, 11, 13, 15, 17, 19];
    let chars = without(text, b" ");
    let Some(digits) = digit_values(&chars) else {
        return false;
    };
    if digits.len() != 11 {
        return false;
    }
    let sum: i64 = digits
        .iter()
        .zip(WEIGHTS)
        .enumerate()
        .map(|(i, (&d, w))| (i64::from(d) - i64::from(i == 0)) * w)
        .sum();
    sum % 89 == 0
}

/// Whether `text` is a Chinese citizen identification number whose check character is right.
pub fn china_resident_id(text: &str) -> bool {
    const WEIGHTS: [u32; 17] = [7, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2];
    const CHECKS: &[u8; 11] = b"10X98765432";
    let chars = text.as_bytes();
    if chars.len() != 18 {
        return false;
    }
    let Some(digits) = digit_values(&chars[..17]) else {
        return false;
    };
    let sum: u32 = digits.iter().zip(WEIGHTS).map(|(d, w)| d * w).sum();
    CHECKS[(sum % 11) as usize] == chars[17]
}

/// Whether `text` is a UPU S10 item identifier whose check digit is right.
pub fn upu_s10(text: &str) -> bool {
    const WEIGHTS: [u32; 8] = [8, 6, 4, 2, 3, 5, 9, 7];
    let chars = without(text, b" ");
    if chars.len() != 13 {
        return false;
    }
    let Some(digits) = digit_values(&chars[2..11]) else {
        return false;
    };
    let sum: u32 = digits.iter().zip(WEIGHTS).map(|(d, w)| d * w).sum();
    let expected = match 11 - sum % 11 {
        10 => 0,
        11 => 5,
        digit => digit,
    };
    digits[8] == expected
}

/// Whether `text` is a USPS tracking number whose MOD 10 check digit is right.
pub fn usps_impb(text: &str) -> bool {
    let chars = without(text, b" ");
    let Some(digits) = digit_values(&chars) else {
        return false;
    };
    let Some((&check, body)) = digits.split_last() else {
        return false;
    };
    let sum: u32 = body
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| if i % 2 == 0 { d * 3 } else { *d })
        .sum();
    (10 - sum % 10) % 10 == check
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

    #[test]
    fn isbn_10s() {
        // The example of the ISBN Users' Manual (before 2007)
        assert!(isbn_10("0-8436-1072-7"));
        assert!(isbn_10("ISBN 0843610727"));
        assert!(isbn_10("ISBN-10: 0-8436-1072-7"));
        assert!(!isbn_10("0-8436-1072-8"));
        assert!(!isbn_10("0-8436-1072"));
        assert!(!isbn_10("0-8436-1072-Y"));
    }

    #[test]
    fn issns() {
        // The examples of the ISSN International Centre
        assert!(issn("ISSN 0317-8471"));
        assert!(issn("1050-124X"));
        assert!(!issn("0317-8472"));
        assert!(!issn("1050-1240"));
        assert!(!issn("1050-12X"));
    }

    #[test]
    fn ismns() {
        // The Library of Congress's example: ISMNs have the check digit of an ISBN-13
        assert!(isbn_13("979-0-2600-0043-8"));
        assert!(!isbn_13("979-0-2600-0043-9"));
    }

    #[test]
    fn vins() {
        // The sample of 49 CFR 565.15 Table VI
        assert!(vin("1G4AH59H45G118341"));
        assert!(!vin("1G4AH59H55G118341"));
        assert!(!vin("1G4AH59H45G11834"));
        // I, O and Q have no value
        assert!(!vin("1G4OH59H45G118341"));
    }

    #[test]
    fn isins_and_leis() {
        // Published identifiers: Apple's ISIN, GLEIF's own LEI
        assert!(isin("US0378331005"));
        assert!(!isin("US0378331006"));
        assert!(!isin("1S0378331005"));
        assert!(lei("506700GE1G29325QX363"));
        assert!(!lei("506700GE1G29325QX364"));
        assert!(!lei("506700GE1G29325QX36"));
    }

    #[test]
    fn aadhaars() {
        // Generated with an independent Python Verhoeff, checked first on Verhoeff's own
        // example (the check digit of 236 is 3)
        assert!(aadhaar("325512666592"));
        assert!(aadhaar("9255 4849 4527"));
        assert!(!aadhaar("325512666593"));
        assert!(!aadhaar("32551266659"));
    }

    #[test]
    fn cnpjs() {
        // Receita Federal's example of an alphanumeric CNPJ
        assert!(cnpj("12.ABC.345/01DE-35"));
        assert!(cnpj("12ABC34501DE35"));
        assert!(cnpj("99.991.972/0001-52"));
        assert!(!cnpj("12.ABC.345/01DE-36"));
        assert!(!cnpj("12.ABC.345/01DE-3"));
    }

    #[test]
    fn nifs() {
        // The Ministerio del Interior's example
        assert!(nif("12345678Z"));
        assert!(nif("12345678-Z"));
        assert!(!nif("12345678A"));
        assert!(nif("X7050068Q") && nif("Y1254992B") && nif("Z1254992W"));
        assert!(!nif("X7050068H"));
        assert!(!nif("1234567Z"));
    }

    #[test]
    fn nirs() {
        assert!(nir("179127502249179"));
        assert!(nir("2 56 05 2A 551 634 26"));
        assert!(nir("109072B84765239"));
        assert!(!nir("179127502249180"));
        assert!(!nir("17912750224917"));
    }

    #[test]
    fn abns() {
        // The ABR's example
        assert!(abn("51 824 753 556"));
        assert!(abn("51824753556"));
        assert!(!abn("51824753557"));
        assert!(!abn("5182475355"));
    }

    #[test]
    fn china_resident_ids() {
        // The examples of GB 11643-1999, appendix A
        assert!(china_resident_id("11010519491231002X"));
        assert!(china_resident_id("440524188001010014"));
        assert!(!china_resident_id("110105194912310020"));
        assert!(!china_resident_id("440524188001010015"));
    }

    #[test]
    fn upu_s10s() {
        // The example of UPU S10: serial number 47312482, check digit 9
        assert!(upu_s10("RR473124829GB"));
        assert!(upu_s10("RR 473 124 829 GB"));
        assert!(!upu_s10("RR473124828GB"));
        assert!(!upu_s10("RR47312482GB"));
    }

    #[test]
    fn usps_impbs() {
        // The example of USPS Publication 199
        assert!(usps_impb("9212391234567812345670"));
        assert!(usps_impb("9212 3912 3456 7812 3456 70"));
        assert!(!usps_impb("9212391234567812345671"));
        assert!(!usps_impb(""));
    }
}

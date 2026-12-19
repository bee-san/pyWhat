//! `cargo xtask tlds`: updates the top-level domains (TLDs) of the URL regex in regex.json
//! from IANA's list, as scripts/get_tlds.py did. The regex has two lists: all TLDs, with
//! the internationalized ones in punycode (XN--P1AI), and the internationalized TLDs in
//! Unicode, written as \u escapes (\u0440\u0444 for .рф).

use crate::{data, no_options, Failure};
use regex::{NoExpand, Regex};

const HELP: &str = "\
usage: cargo xtask tlds [-h]

Update the top-level domains (TLDs) of the URL regex in pywhat/Data/regex.json from the
list of IANA (https://data.iana.org/TLD/tlds-alpha-by-domain.txt).
";

const IANA: &str = "https://data.iana.org/TLD/tlds-alpha-by-domain.txt";

/// A TLD of the Unicode list in regex.json, where the backslash of every \u escape is
/// escaped.
const UNICODE_TLD: &str = r"(?:[a-z]|\\\\u[0-9a-f]{4})*\\\\u[0-9a-f]{4}(?:[a-z]|\\\\u[0-9a-f]{4})*";

/// RFC 3492's Punycode decoding, as Python's `codecs.decode(..., "punycode")`.
pub(crate) fn punycode_decode(text: &str) -> Option<String> {
    const BASE: u32 = 36;
    const T_MIN: u32 = 1;
    const T_MAX: u32 = 26;
    let (basic, extended) = match text.rfind('-') {
        Some(position) => (&text[..position], &text[position + 1..]),
        None => ("", text),
    };
    if !basic.is_ascii() {
        return None;
    }
    let mut output: Vec<char> = basic.chars().collect();
    let (mut n, mut i, mut bias) = (128u32, 0u32, 72u32);
    let mut digits = extended.bytes().peekable();
    while digits.peek().is_some() {
        let old_i = i;
        let mut weight = 1u32;
        let mut k = BASE;
        loop {
            let digit = match digits.next()? {
                c @ b'a'..=b'z' => c - b'a',
                c @ b'A'..=b'Z' => c - b'A',
                c @ b'0'..=b'9' => c - b'0' + 26,
                _ => return None,
            } as u32;
            i = i.checked_add(digit.checked_mul(weight)?)?;
            let t = if k <= bias {
                T_MIN
            } else if k >= bias + T_MAX {
                T_MAX
            } else {
                k - bias
            };
            if digit < t {
                break;
            }
            weight = weight.checked_mul(BASE - t)?;
            k += BASE;
        }
        let length = output.len() as u32 + 1;
        // adapt()
        let mut delta = if old_i == 0 {
            (i - old_i) / 700
        } else {
            (i - old_i) / 2
        };
        delta += delta / length;
        let mut k = 0;
        while delta > ((BASE - T_MIN) * T_MAX) / 2 {
            delta /= BASE - T_MIN;
            k += BASE;
        }
        bias = k + (BASE - T_MIN + 1) * delta / (delta + 38);
        n = n.checked_add(i / length)?;
        i %= length;
        output.insert(i as usize, char::from_u32(n)?);
        i += 1;
    }
    Some(output.into_iter().collect())
}

/// The Unicode form of a TLD in punycode: XN--P1AI becomes рф.
fn unicode_name(tld: &str) -> Result<String, Failure> {
    let encoded = tld["XN--".len()..].to_lowercase();
    punycode_decode(&encoded).ok_or_else(|| Failure::new(format!("invalid punycode: {tld}")))
}

/// рф becomes \u0440\u0444, like the other regexes write non-ASCII letters.
fn unicode_regex(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii() {
                c.to_string()
            } else {
                format!("\\u{:04x}", c as u32)
            }
        })
        .collect()
}

/// regex.json with the TLDs of IANA's list (the text of tlds-alpha-by-domain.txt).
pub(crate) fn update(database: &str, iana: &str) -> Result<String, Failure> {
    let lines: Vec<&str> = iana.split('\n').collect();
    let tlds: &[&str] = if lines.len() >= 2 {
        &lines[1..lines.len() - 1]
    } else {
        &[]
    };
    let mut sorted = tlds.to_vec();
    // The longest TLDs first, so that the regex does not stop at a shorter TLD
    sorted.sort_by_key(|tld| std::cmp::Reverse(tld.chars().count()));
    let final_string = sorted.join("|");
    let mut names: Vec<String> = tlds
        .iter()
        .filter(|tld| tld.starts_with("XN--"))
        .map(|tld| unicode_name(tld))
        .collect::<Result<_, _>>()?;
    names.sort_by(|a, b| {
        b.chars()
            .count()
            .cmp(&a.chars().count())
            .then_with(|| a.cmp(b))
    });
    names.dedup();
    let unicode_string: Vec<String> = names.iter().map(|name| unicode_regex(name)).collect();
    // The JSON string of the regex escapes its backslashes
    let unicode_string = unicode_string.join("|").replace('\\', "\\\\");
    let ascii = Regex::new(r"(?:[A-Z0-9-]+\|){500,}[A-Z0-9-]+").expect("a valid regex");
    let database = ascii.replace_all(database, NoExpand(&final_string));
    let unicode =
        Regex::new(&format!(r"(?:{UNICODE_TLD}\|){{100,}}{UNICODE_TLD}")).expect("a valid regex");
    Ok(unicode
        .replace_all(&database, NoExpand(&unicode_string))
        .into_owned())
}

pub(crate) fn main(args: &[String]) -> Result<(), Failure> {
    if no_options(args, HELP, "cargo xtask tlds")? {
        return Ok(());
    }
    let iana = crate::http::get(IANA)?;
    let path = data().join("regex.json");
    let database = std::fs::read_to_string(&path)?;
    std::fs::write(&path, update(&database, &iana)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punycode_like_python() {
        for (encoded, decoded) in [
            ("p1ai", "\u{440}\u{444}"),
            ("80asehdb", "\u{43e}\u{43d}\u{43b}\u{430}\u{439}\u{43d}"),
            ("fiqs8s", "\u{4e2d}\u{56fd}"),
            ("mgbaam7a8h", "\u{627}\u{645}\u{627}\u{631}\u{627}\u{62a}"),
            ("vermgensberater-ctb", "verm\u{f6}gensberater"),
            ("bcher-kva", "b\u{fc}cher"),
            ("abc-", "abc"),
        ] {
            assert_eq!(
                punycode_decode(encoded).as_deref(),
                Some(decoded),
                "{encoded}"
            );
        }
        assert_eq!(punycode_decode("a!"), None);
    }

    #[test]
    fn unicode_regexes() {
        assert_eq!(unicode_regex("\u{440}\u{444}"), "\\u0440\\u0444");
        assert_eq!(
            unicode_regex("verm\u{f6}gensberater"),
            "verm\\u00f6gensberater"
        );
    }

    #[test]
    fn update_the_lists() {
        let iana = "# Version 2026121900, Last Updated Sat Dec 19 07:07:01 2026 UTC\n\
                    AAA\nCOM\nXN--P1AI\nXN--80ASEHDB\nAC\n";
        // The lists of the regex: 500 TLDs or more, and 100 Unicode TLDs or more
        let old_ascii = ["OLD"; 600].join("|");
        let old_unicode = ["\\\\u0430\\\\u0431"; 120].join("|");
        let database = format!("[\"x(?:{old_ascii})y(?:{old_unicode})z\"]");
        assert_eq!(
            update(&database, iana).unwrap(),
            "[\"x(?:XN--80ASEHDB|XN--P1AI|AAA|COM|AC)y(?:\\\\u043e\\\\u043d\\\\u043b\\\\u0430\
             \\\\u0439\\\\u043d|\\\\u0440\\\\u0444)z\"]"
        );
        // Shorter lists are not the TLDs
        let short = format!("[\"{}\"]", ["OLD"; 10].join("|"));
        assert_eq!(update(&short, iana).unwrap(), short);
    }

    #[test]
    fn the_urls_tlds_are_found() {
        let database = std::fs::read_to_string(data().join("regex.json")).unwrap();
        let ascii = Regex::new(r"(?:[A-Z0-9-]+\|){500,}[A-Z0-9-]+").unwrap();
        let unicode = Regex::new(&format!(r"(?:{UNICODE_TLD}\|){{100,}}{UNICODE_TLD}")).unwrap();
        assert_eq!(ascii.find_iter(&database).count(), 1);
        assert_eq!(unicode.find_iter(&database).count(), 1);
    }
}

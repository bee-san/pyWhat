//! Unicode support (issue #34), like tests/test_unicode.py: UTF-8, UTF-16 and UTF-32 files,
//! the UTF-16LE strings in binary data, and the signatures of byte order marks. stdin and
//! the output are tested in tests/cli.rs.

use pywhat::unicode::{decode, texts, utf16_strings};

const FLAG: &str = "THM{\u{fc}n\u{ef}c\u{f6}d\u{e9}}";
const EMAIL: &str = "github@skerritt.blog";
const URL: &str = "https://tryhackme.com/room/unicode";

/// Windows line breaks, they become "\n".
fn text() -> String {
    format!("{FLAG}\r\n{EMAIL}\r\n{URL}\r\n")
}

fn lines() -> String {
    format!("{FLAG}\n{EMAIL}\n{URL}\n")
}

/// `text` in an encoding, as Python's `text.encode(encoding)`.
fn encode(text: &str, encoding: &str) -> Vec<u8> {
    match encoding {
        "utf-8" => text.as_bytes().to_vec(),
        "utf-16-le" => text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        "utf-16-be" => text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
        "utf-32-le" => text
            .chars()
            .flat_map(|c| (c as u32).to_le_bytes())
            .collect(),
        "utf-32-be" => text
            .chars()
            .flat_map(|c| (c as u32).to_be_bytes())
            .collect(),
        _ => unreachable!("{encoding}"),
    }
}

/// (encoding, byte order mark, the description of its file signature)
const BOMS: [(&str, &[u8], &str); 5] = [
    ("utf-8", b"\xef\xbb\xbf", "UTF-8"),
    ("utf-16-le", b"\xff\xfe", "little-endian UTF-16"),
    ("utf-16-be", b"\xfe\xff", "big-endian UTF-16"),
    ("utf-32-le", b"\xff\xfe\x00\x00", "little-endian UTF-32"),
    ("utf-32-be", b"\x00\x00\xfe\xff", "big-endian UTF-32"),
];

/// A Windows program with its strings in UTF-16LE.
fn program() -> Vec<u8> {
    [
        &b"MZ\x90\x00\x03\x00\x00\x00\x04\x00\x00\x00\xff\xff\x00\x00"[..],
        &encode(URL, "utf-16-le"),
        b"\x00\x00\x13\x37",
        // Too short to be a string
        &encode("abc", "utf-16-le"),
        b"\x00\x00",
        &encode(EMAIL, "utf-16-le"),
        b"\x00\x00",
    ]
    .concat()
}

#[test]
fn decode_with_and_without_bom() {
    assert_eq!(decode(&encode(&text(), "utf-8")), lines());
    for (encoding, bom, _) in BOMS {
        let data = [bom, &encode(&text(), encoding)].concat();
        assert_eq!(decode(&data), lines(), "{encoding}");
    }
}

#[test]
fn decode_line_breaks() {
    assert_eq!(decode(b"a\r\nb\rc\nd\r"), "a\nb\nc\nd\n");
}

#[test]
fn decode_skips_bytes_that_are_not_utf8() {
    // As before, so that the text in binary files can be searched
    assert_eq!(decode(b"\xff\x00thm{abc}\x80\xc3"), "\x00thm{abc}");
}

#[test]
fn decode_binary_data_that_starts_like_a_bom() {
    // A high surrogate (D800) without a low one is not UTF-16
    assert_eq!(decode(b"\xff\xfe\x00\xd8thm{abc}"), "\x00thm{abc}");
}

#[test]
fn decode_utf16_text_that_starts_like_utf32() {
    // FF FE 00 00 also starts UTF-16LE text that starts with U+0000
    let data = [&b"\xff\xfe"[..], &encode("\x00thm{abc}", "utf-16-le")].concat();
    assert!(data.starts_with(b"\xff\xfe\x00\x00"));
    assert_eq!(decode(&data), "\x00thm{abc}");
}

#[test]
fn decode_is_utf8() {
    // Python's decode(data, encoding) also tries the encoding of stdin; the crate only
    // decodes UTF-8 (the same where stdin is UTF-8), and skips the other bytes
    assert_eq!(decode("THM{caf\u{e9}}".as_bytes()), "THM{caf\u{e9}}");
    assert_eq!(decode(b"THM{caf\xe9}"), "THM{caf}");
    assert_eq!(decode(b"THM{caf\xe9\x81}"), "THM{caf}");
}

#[test]
fn utf16_strings_in_binary_data() {
    let tabbed = "\tTHM{wide strings}";
    let data = [program(), encode(tabbed, "utf-16-le")].concat();
    assert_eq!(utf16_strings(&data), [URL, EMAIL, tabbed]);
    // Strings are found in any byte position
    let shifted = [&b"\x01"[..], &data].concat();
    assert_eq!(utf16_strings(&shifted), [URL, EMAIL, tabbed]);
}

#[test]
fn no_utf16_strings() {
    for data in [
        Vec::new(),
        EMAIL.as_bytes().to_vec(),
        lines().into_bytes(),
        encode("abc", "utf-16-le"),
        b"a\x00b\x00c\x00\xffd\x00e\x00f\x00".to_vec(),
    ] {
        assert!(utf16_strings(&data).is_empty(), "{data:?}");
    }
}

#[test]
fn texts_of_binary_data() {
    let data = [
        &b"\x7fELF\x02\x01"[..],
        FLAG.as_bytes(),
        b"\x00",
        &program(),
    ]
    .concat();
    // The bytes that are not UTF-8 are skipped
    let decoded: String = String::from_utf8_lossy(&data).replace('\u{fffd}', "");
    assert_eq!(texts(&data), [decoded, format!("{URL}\n{EMAIL}")]);
}

#[test]
fn texts_of_utf16_text() {
    // The decoded text is not searched for UTF-16LE strings again
    let data = [&b"\xff\xfe"[..], &encode(&text(), "utf-16-le")].concat();
    assert_eq!(texts(&data), [lines()]);
}

#[test]
fn read_text_file_like_before() {
    // Like open(path, encoding="utf-8", errors="ignore").read()
    for path in ["fixtures/file", "fixtures/test/file"] {
        let data = std::fs::read(path).unwrap();
        let text = String::from_utf8(data.clone())
            .unwrap()
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        assert_eq!(texts(&data), [text], "{path}");
    }
}

#[cfg(feature = "files")]
mod files {
    use super::*;
    use pywhat::files::check_magic_numbers;
    use pywhat::{Filter, Identified, Identifier, InputOptions, Key};
    use std::path::PathBuf;

    /// A file in a directory of its own, removed at the end of the test.
    struct TempFile(PathBuf);

    impl TempFile {
        fn new(test: &str, name: &str, data: &[u8]) -> TempFile {
            let dir =
                std::env::temp_dir().join(format!("pywhat-unicode-{test}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join(name);
            std::fs::write(&path, data).unwrap();
            TempFile(path)
        }
    }

    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    fn identify(identifier: &Identifier, file: &TempFile) -> Identified {
        let files = InputOptions {
            only_text: false,
            include_filenames: false,
        };
        let input = file.0.to_string_lossy().into_owned();
        identifier.identify_inputs(&[input], files, Key::None, false)
    }

    fn matched(found: &Identified, location: &str) -> Vec<String> {
        found
            .regexes
            .iter()
            .filter(|(l, _)| l == location)
            .flat_map(|(_, matches)| matches.iter().map(|m| m.matched.clone()))
            .collect()
    }

    fn description(found: &Identified, location: &str) -> String {
        let (_, signature) = found
            .signatures
            .iter()
            .find(|(l, _)| l == location)
            .unwrap();
        signature["Description"].as_str().unwrap().to_string()
    }

    #[test]
    fn identify_unicode_file() {
        for (encoding, bom, name) in BOMS {
            let data = [bom, &encode(&text(), encoding)].concat();
            let file = TempFile::new(encoding, "unicode.txt", &data);
            let found = identify(&Identifier::default(), &file);
            // Without boundaryless mode, so the first line is found after the BOM too
            let matched = matched(&found, "unicode.txt");
            for expected in [FLAG, EMAIL, URL] {
                assert!(
                    matched.iter().any(|m| m == expected),
                    "{encoding}: {expected}"
                );
            }
            assert!(
                description(&found, "unicode.txt").contains(name),
                "{encoding}"
            );
        }
    }

    #[test]
    fn identify_utf16_strings_in_binary_file() {
        let file = TempFile::new("binary", "program.exe", &program());
        let found = identify(&Identifier::default(), &file);
        assert!(description(&found, "program.exe").contains("DOS MZ executable"));
        let matched = matched(&found, "program.exe");
        assert!(matched.iter().any(|m| m == URL));
        assert!(matched.iter().any(|m| m == EMAIL));
    }

    #[test]
    fn identify_utf16_strings_once() {
        let file = TempFile::new("once", "program.exe", &program());
        let identifier = Identifier::default().with_boundaryless_filter(Filter::default());
        let found = matched(&identify(&identifier, &file), "program.exe");
        assert_eq!(found.iter().filter(|m| *m == URL).count(), 1);
        assert_eq!(found.iter().filter(|m| *m == EMAIL).count(), 1);
        // No string is found again from the wrong byte position
        assert!(!found.iter().any(|m| m == &EMAIL[1..]));
        assert!(!found.iter().any(|m| m == &URL[1..]));
    }

    #[test]
    fn byte_order_mark_signature() {
        for (encoding, bom, name) in BOMS {
            let data = [bom, &encode("thm", encoding)].concat();
            let hex: String = data.iter().map(|b| format!("{b:02x}")).collect();
            let signature = check_magic_numbers(&hex).unwrap();
            assert!(
                signature["Description"].as_str().unwrap().contains(name),
                "{encoding}"
            );
        }
    }

    #[test]
    fn longest_signature_is_used() {
        // 00 is a signature too, 0000FEFF is the more specific one
        let description = |hex: &str| {
            check_magic_numbers(hex).map(|s| s["Description"].as_str().unwrap().to_string())
        };
        assert!(description("0000feff00000074").unwrap().contains("UTF-32"));
        assert!(description("fffe7400").unwrap().contains("UTF-16"));
        assert_eq!(description("74686d7b"), None);
    }
}

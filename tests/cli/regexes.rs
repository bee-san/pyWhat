//! The command line cases of the tests of single regexes: tests/test_bitcoin.py,
//! tests/test_url.py, tests/test_youtube.py, tests/test_phone_number.py and
//! tests/test_regex101_library.py.

use super::click::run;

const BITCOIN: &str = "Bitcoin (\u{20bf}) Wallet Address";
/// The false positive of issue #239.
const ISSUE: &str = "3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F";

#[test]
fn bitcoin_issue_example() {
    let output = run(&[ISSUE]);
    assert!(!output.contains(BITCOIN));
    assert!(!output.contains("blockchain.com"));
}

#[test]
fn bitcoin_disable_processing() {
    for flag in ["-dp", "--disable-processing"] {
        assert!(
            run(&[flag, ISSUE]).contains(&format!("Name: {BITCOIN}")),
            "{flag}"
        );
    }
}

#[test]
fn bitcoin_valid_address() {
    let output = run(&["bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0"]);
    assert!(output.contains(&format!("Name: {BITCOIN}")));
}

#[test]
fn prints_the_full_url() {
    let output = run(&[
        "--include",
        "URL",
        "Visit https://www.google.com/search?q=hello.",
    ]);
    assert!(output.contains("Matched on: https://www.google.com/search?q=hello\n"));
}

#[test]
fn prints_the_full_video_link() {
    let output = run(&[
        "--include",
        "YouTube",
        "Watch https://youtu.be/dQw4w9WgXcQ?t=42.",
    ]);
    assert!(output.contains("Matched on: https://youtu.be/dQw4w9WgXcQ?t=42\nName: YouTube Video\n"));
}

#[test]
fn video_id_is_only_shown_with_rarity_0() {
    // A video ID on its own has a rarity of 0, it could be any 11 characters
    assert!(!run(&["dQw4w9WgXcQ"]).contains("YouTube"));
    let output = run(&["--rarity", "0:", "dQw4w9WgXcQ"]);
    assert!(output.contains("Name: YouTube Video ID"));
    assert!(output.contains("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
}

#[test]
fn does_not_identify_issue_240_numbers() {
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
        let output = run(&["--rarity", "0:", "--", text]);
        assert!(!output.contains("Phone Number"), "{text}");
    }
}

#[test]
fn regex101_library_output() {
    let output = run(&["*/10 * * * * root /usr/local/bin/backup"]);
    assert!(output.contains("Cron Schedule"));
    let output = run(&[
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                        (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
    ]);
    assert!(output.contains("Browser User Agent"));
    assert!(output.contains("Detected: Windows, Chrome"));
}

//! The regexes from regex101's library (cron schedules, browser user agents, ISO 8601
//! timestamps, UK postcodes and regex101 permalinks), like tests/test_regex101_library.py.

mod common;

use common::Mode::{Boundaries, Boundaryless};
use common::{assert_fast, identifier, matched};
use pywhat::Filter;

const CRON: &str = "Cron Schedule";
const USER_AGENT: &str = "Browser User Agent";
const ISO_8601: &str = "ISO 8601 Timestamp";
const POSTCODE: &str = "United Kingdom (UK) Postcode";
const REGEX101: &str = "Regex101 Permalink";
const NEW_REGEXES: [&str; 5] = [CRON, USER_AGENT, ISO_8601, POSTCODE, REGEX101];

/// Everything that the regex called `name` matches in `text` (boundaryless).
fn matches(name: &str, text: &str) -> Vec<String> {
    matched(
        &identifier(Filter::default().with_min_rarity(0.0)),
        text,
        name,
    )
}

/// The description of the match of the regex called `name` in `text`.
#[cfg(feature = "children")]
fn description(name: &str, text: &str) -> String {
    let nothing = Filter::new::<&str>(Some(&[]), &[], 0.1, 1.0).unwrap();
    common::matches_of(&identifier(nothing), text, name)[0]
        .description
        .clone()
        .unwrap()
}

#[test]
fn matches_in_longer_text() {
    let cases: &[(&str, &str, &[&str])] = &[
    ("Cron Schedule", "schedule: \"*/5 * * * *\"", &["*/5 * * * *"]),
    ("Cron Schedule", "  - cron: '30 5 * * 1,3'", &["30 5 * * 1,3"]),
    ("Cron Schedule", "Runs at 0 0 * * *. Every day.", &["0 0 * * *"]),
    ("Cron Schedule", "# m h dom mon dow command\n0 5 * * 1 tar -zcf /var/backups/home.tgz /home/\n*/15 * * * * root /usr/local/bin/poll >/dev/null 2>&1\n", &["0 5 * * 1 tar -zcf /var/backups/home.tgz /home/", "*/15 * * * * root /usr/local/bin/poll >/dev/null 2>&1"]),
    ("Browser User Agent", "127.0.0.1 - - [10/Oct/2000:13:55:36 -0700] \"GET / HTTP/1.1\" 200 2326 \"-\" \"Mozilla/5.0 (X11; Linux x86_64; rv:121.0) Gecko/20100101 Firefox/121.0\"", &["Mozilla/5.0 (X11; Linux x86_64; rv:121.0) Gecko/20100101 Firefox/121.0"]),
    ("Browser User Agent", "User-Agent: Mozilla/5.0 (Windows NT 10.0; WOW64; Trident/7.0; rv:11.0) like Gecko\r\n", &["Mozilla/5.0 (Windows NT 10.0; WOW64; Trident/7.0; rv:11.0) like Gecko"]),
    ("ISO 8601 Timestamp", "{\"created_at\": \"2021-06-26T16:50:36Z\", \"id\": 1}", &["2021-06-26T16:50:36Z"]),
    ("United Kingdom (UK) Postcode", "Buckingham Palace, London SW1A 1AA, United Kingdom", &["SW1A 1AA"]),
    ("Regex101 Permalink", "See https://regex101.com/r/wY0rM7/3, it explains the regex.", &["https://regex101.com/r/wY0rM7/3"]),
];
    for &(name, text, expected) in cases {
        assert_eq!(matches(name, text), expected, "{name}: {text}");
    }
}

#[test]
fn no_false_positives() {
    let cases: &[(&str, &str)] = &[
        ("Cron Schedule", "volume = 2 * 3 * 4"),
        ("Cron Schedule", "print(2 * 3 * 4 * 5 * 6)"),
        ("Cron Schedule", "seconds = 24 * 60 * 60"),
        ("Cron Schedule", "1 2 3 4 5 6 7 8 9 10"),
        ("Cron Schedule", "* * * * * * * * * * * * * * * * * * * *"),
        ("Cron Schedule", " *  0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5\n"),
        ("Cron Schedule", "a/1 * * * *"),
        ("Cron Schedule", "0 2 * * *x"),
        (
            "United Kingdom (UK) Postcode",
            "color: #FF00AA; background: #AB12EF;",
        ),
        ("United Kingdom (UK) Postcode", "S16LE S32BE E11HD"),
        ("United Kingdom (UK) Postcode", "SW1A1AA"),
        ("ISO 8601 Timestamp", "2016-01-19"),
        ("ISO 8601 Timestamp", "2016-01-19 15:21:32"),
        ("Browser User Agent", "Mozilla/5.0 and/or later"),
        ("Regex101 Permalink", "https://regex101.com/r/abcdefgh"),
    ];
    for &(name, text) in cases {
        assert!(matches(name, text).is_empty(), "{name}: {text}");
    }
}

#[cfg(feature = "children")]
#[test]
fn user_agent_detection() {
    let cases: &[(&str, &str)] = &[
    ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36", "Windows, Chrome"),
    ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 Edg/120.0.0.0", "Windows, Microsoft Edge"),
    ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 OPR/105.0.0.0", "Windows, Opera"),
    ("Mozilla/5.0 (X11; Linux x86_64; rv:121.0) Gecko/20100101 Firefox/121.0", "Linux, Firefox"),
    ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.1 Safari/605.1.15", "macOS, Safari"),
    ("Mozilla/5.0 (iPhone; CPU iPhone OS 17_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.2 Mobile/15E148 Safari/604.1", "iOS, Safari"),
    ("Mozilla/5.0 (iPhone; CPU iPhone OS 17_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/120.0.6099.119 Mobile/15E148 Safari/604.1", "iOS, Chrome"),
    ("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36", "Android, Chrome"),
    ("Mozilla/5.0 (Linux; Android 13; SM-S901B) AppleWebKit/537.36 (KHTML, like Gecko) SamsungBrowser/23.0 Chrome/115.0.0.0 Mobile Safari/537.36", "Android, Samsung Internet"),
    ("Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36", "ChromeOS, Chrome"),
    ("Mozilla/5.0 (Windows NT 10.0; WOW64; Trident/7.0; rv:11.0) like Gecko", "Windows, Internet Explorer"),
    ("Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)", "Bot"),
];
    for &(user_agent, detected) in cases {
        assert_eq!(
            description(USER_AGENT, user_agent),
            format!("Detected: {detected}")
        );
    }
}

#[test]
fn no_catastrophic_backtracking() {
    for (id, text) in [
        ("numbers", "1 ".repeat(20000)),
        ("stars", "* ".repeat(20000)),
        ("steps", "*/".repeat(20000)),
        ("list", format!("{}x", "1,".repeat(20000))),
        ("ranges", "1-".repeat(20000)),
        ("products", "2 * 3 * 4 ".repeat(5000)),
        ("tabs", "1\t".repeat(20000)),
        ("spaces", format!("{}x", " ".repeat(40000))),
        ("pluses", "a+".repeat(20000)),
        ("user agent starts", "Mozilla/5.0 (".repeat(5000)),
        (
            "user agent products",
            format!("Mozilla/5.0 (x){}\"", " a/b".repeat(10000)),
        ),
        (
            "user agent mobile",
            format!("Mozilla/5.0 (x){}!", " Mobile".repeat(10000)),
        ),
        (
            "unclosed comment",
            format!("Mozilla/5.0 ({}", "a".repeat(40000)),
        ),
        ("postcodes", "SW1A ".repeat(10000)),
        ("dates", "2016-01-19T".repeat(5000)),
        (
            "long fraction",
            format!("2016-01-19T15:21:32.{}x", "1".repeat(40000)),
        ),
        ("permalinks", "regex101.com/r/".repeat(5000)),
    ] {
        assert_fast(&NEW_REGEXES, &[Boundaries, Boundaryless], id, &text);
    }
}

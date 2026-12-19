//! The YouTube video regex, like tests/test_youtube.py: whole links, without the text
//! around them.

mod common;

use common::Mode::{Boundaries, Boundaryless};
use common::{assert_fast, identifier, matched};
use pywhat::{regexes, Filter, Identifier};

const VIDEO: &str = "YouTube Video";

fn videos(text: &str) -> Vec<String> {
    matched(&identifier(Filter::default()), text, VIDEO)
}

#[test]
fn video_link_is_fully_matched() {
    let entry = regexes().iter().find(|entry| entry.name == VIDEO).unwrap();
    assert!(!entry.valid_examples.is_empty());
    for link in &entry.valid_examples {
        assert_eq!(videos(&format!("Watch {link} now")), [link.as_str()]);
    }
}

#[test]
fn video_link_is_matched_by_default_api() {
    // The API is not in boundaryless mode by default
    let cases: &[&str] = &[
        "https://youtu.be/dQw4w9WgXcQ?si=Ab_cD-eF0123gHiJ",
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s",
        "https://www.youtube.com/watch?app=desktop&v=dQw4w9WgXcQ",
        "https://m.youtube.com/watch?v=dQw4w9WgXcQ",
        "youtu.be/dQw4w9WgXcQ",
    ];
    for &link in cases {
        assert_eq!(matched(&Identifier::default(), link, VIDEO), [link]);
    }
}

#[test]
fn video_link_does_not_include_surrounding_text() {
    let cases: &[(&str, &[&str])] = &[
        (
            "(see https://youtu.be/dQw4w9WgXcQ)",
            &["https://youtu.be/dQw4w9WgXcQ"],
        ),
        (
            "[Rick](https://youtu.be/dQw4w9WgXcQ?t=42).",
            &["https://youtu.be/dQw4w9WgXcQ?t=42"],
        ),
        (
            "Have you seen youtu.be/dQw4w9WgXcQ?",
            &["youtu.be/dQw4w9WgXcQ"],
        ),
        (
            "Watch https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s!",
            &["https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s"],
        ),
        (
            "https://youtu.be/dQw4w9WgXcQ, https://youtu.be/ScOAntcCa78",
            &[
                "https://youtu.be/dQw4w9WgXcQ",
                "https://youtu.be/ScOAntcCa78",
            ],
        ),
        (
            "<iframe src=\"https://www.youtube.com/embed/dQw4w9WgXcQ?si=abc\">",
            &["https://www.youtube.com/embed/dQw4w9WgXcQ?si=abc"],
        ),
        (
            "<iframe src=\"//www.youtube.com/embed/dQw4w9WgXcQ\">",
            &["//www.youtube.com/embed/dQw4w9WgXcQ"],
        ),
        (
            "<a href=\"https://www.youtube.com/watch?v=dQw4w9WgXcQ&amp;t=1\">",
            &["https://www.youtube.com/watch?v=dQw4w9WgXcQ&amp;t=1"],
        ),
        (
            "{\"url\":\"https://youtu.be/dQw4w9WgXcQ\"}",
            &["https://youtu.be/dQw4w9WgXcQ"],
        ),
        (
            "動画https://youtu.be/dQw4w9WgXcQです",
            &["https://youtu.be/dQw4w9WgXcQ"],
        ),
    ];
    for &(text, links) in cases {
        assert_eq!(videos(text), links, "{text}");
    }
}

#[test]
fn not_a_video_link() {
    let cases: &[&str] = &[
        "dQw4w9WgXcQ",
        "notyoutube.com/watch?v=dQw4w9WgXcQ",
        "my-youtube.com/watch?v=dQw4w9WgXcQ",
        "youtube.com.example.org/watch?v=dQw4w9WgXcQ",
        "ayoutu.be/dQw4w9WgXcQ",
        "https://youtu.be/dQw4w9WgXcQxyz",
        "https://www.youtube.com/watch?v=trj15fjXWDwasdasdasd",
        "https://www.youtube.com/watch?v=dQw4w9WgXc&t=42s",
        "https://www.youtube.com/watch?list=PLx0sYbCqOb8TBPRdmBHs5Iftvv9TPboYG",
        "https://www.youtube.com/channel/UCjXfkj5iapKHJrhYfAF9ZGg",
        "https://www.youtube.com/@RickAstleyYT",
        "https://www.youtube.com/embed/videoseries?list=PLx0sYbCqOb8TBPRdmBHs5Iftvv9TPboYG",
        "https://www.youtube.com/embed/live_stream?channel=UCjXfkj5iapKHJrhYfAF9ZGg",
    ];
    for &text in cases {
        assert!(videos(&format!("Watch {text} now")).is_empty(), "{text}");
    }
}

#[test]
fn video_regex_does_not_backtrack_catastrophically() {
    for (id, text) in [
        ("long word", "a".repeat(50000)),
        ("repeated host", "youtube.".repeat(7000)),
        ("repeated short host", "youtu.be/".repeat(6000)),
        (
            "many parameters",
            format!("youtube.com/watch?{}", "a&".repeat(25000)),
        ),
        (
            "many short v",
            format!("youtube.com/watch?{}", "v=a&".repeat(12500)),
        ),
        (
            "many links",
            format!("youtube.com/watch?{}", "a=b&".repeat(25)).repeat(500),
        ),
        (
            "dots",
            format!("https://youtu.be/dQw4w9WgXcQ?{}", ".".repeat(50000)),
        ),
        (
            "bangs",
            format!("https://youtu.be/dQw4w9WgXcQ?t=1{}", "!".repeat(50000)),
        ),
    ] {
        assert_fast(&[VIDEO], &[Boundaries, Boundaryless], id, &text);
    }
}

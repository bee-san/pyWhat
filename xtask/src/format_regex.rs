//! `cargo xtask format-regex`: rewrites the regex files in pywhat/Data in their format,
//! `json.dumps(indent=3)` and a line break, as scripts/format_regex.py did.

use crate::{data, no_options, pyjson, Failure};
use std::path::PathBuf;

const HELP: &str = "\
usage: cargo xtask format-regex [-h]

Rewrite the regex files in pywhat/Data in their format: json.dumps(indent=3).
";

/// regex.json, then the area files in pywhat/Data/regexes in the order of their names.
pub(crate) fn regex_files() -> std::io::Result<Vec<PathBuf>> {
    let mut areas: Vec<PathBuf> = std::fs::read_dir(data().join("regexes"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    areas.retain(|path| {
        path.extension()
            .is_some_and(|extension| extension == "json")
    });
    areas.sort();
    Ok([vec![data().join("regex.json")], areas].concat())
}

/// The text of a regex file in its format.
pub(crate) fn format(text: &str) -> Result<String, serde_json::Error> {
    let database: serde_json::Value = serde_json::from_str(text)?;
    Ok(pyjson::dumps(&database, Some(3)) + "\n")
}

pub(crate) fn main(args: &[String]) -> Result<(), Failure> {
    if no_options(args, HELP, "cargo xtask format-regex")? {
        return Ok(());
    }
    for path in regex_files()? {
        let text = std::fs::read_to_string(&path)?;
        let formatted =
            format(&text).map_err(|error| Failure::new(format!("{}: {error}", path.display())))?;
        std::fs::write(&path, formatted)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_regex_files_are_in_their_format() {
        // What format-regex would write is what the files have (with Unix line ends: a
        // checkout on Windows may have others)
        for path in regex_files().unwrap() {
            let text = std::fs::read_to_string(&path)
                .unwrap()
                .replace("\r\n", "\n");
            assert!(format(&text).unwrap() == text, "{}", path.display());
        }
    }

    #[test]
    fn format_like_python() {
        let text = r#"[{"Name": "Caf\u00e9", "Rarity": 1, "Other": 0.50, "Tags": [],
            "Examples": {"Valid": ["\u20bf", "a\"b\\c"]}}]"#;
        assert_eq!(
            format(text).unwrap(),
            "[\n   {\n      \"Name\": \"Caf\\u00e9\",\n      \"Rarity\": 1,\n      \"Other\": 0.5,\n      \
             \"Tags\": [],\n      \"Examples\": {\n         \"Valid\": [\n            \
             \"\\u20bf\",\n            \"a\\\"b\\\\c\"\n         ]\n      }\n   }\n]\n"
        );
    }
}

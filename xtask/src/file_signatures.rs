//! `cargo xtask file-signatures`: updates pywhat/Data/file_signatures.json from the table
//! of Wikipedia's List of file signatures, as scripts/get_file_sigs.py did (which wrote
//! file_signatures.json in the current directory).

use crate::{data, pyjson, Failure};
use regex::Regex;
use serde_json::{Map, Value};

const USAGE: &str = "usage: cargo xtask file-signatures [-h] [--revision REVISION]\n";
const PROG: &str = "cargo xtask file-signatures";
const HELP: &str = "\
usage: cargo xtask file-signatures [-h] [--revision REVISION]

Update pywhat/Data/file_signatures.json from the table of Wikipedia's List of file
signatures (https://en.wikipedia.org/wiki/List_of_file_signatures). The file is under
CC BY-SA 4.0, see NOTICE and docs/data-sources.md.

options:
  -h, --help           show this help message and exit
  --revision REVISION  the revision (oldid) of the article to read instead of the latest
                       one, e.g. 1021969603
";

const ARTICLE: &str = "https://en.wikipedia.org/w/index.php?title=List_of_file_signatures";

/// The signatures that are marked popular. The script compared them with the signatures
/// without their spaces, so none is.
const POPULARS: [&str; 1] = ["23 21"];

/// `str.isspace()`: Rust's whitespace and the separators U+001C to U+001F.
fn is_python_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// `cleanhtml()` of the script: the text of a cell without tags and markup.
pub(crate) fn clean_html(raw_html: &str) -> String {
    let tags = Regex::new("<.*?>").expect("a valid regex");
    let mut text = tags.replace_all(raw_html, "").into_owned();
    for (from, to) in [
        ("\n", " "),
        ("\t", " "),
        ("{", ""),
        ("}", ""),
        ("|", ""),
        ("<", ""),
        (">", ""),
        ("show file signature", ""),
        ("[[", ""),
        ("]]", ""),
        ("web url", ""),
        ("cite", ""),
    ] {
        text = text.replace(from, to);
    }
    text.trim_matches(is_python_space).to_string()
}

/// The entries of file_signatures.json from the rows of the table (the first row is the
/// header), and the lines that the script printed: the URLs of descriptions that were
/// followed by other arguments of their template.
pub(crate) fn signatures(
    rows: &[Vec<Option<String>>],
) -> Result<(Vec<Value>, Vec<String>), Failure> {
    let mut entries = Vec::new();
    let mut printed = Vec::new();
    for row in rows.iter().skip(1) {
        // A row with fewer cells than the header has None in the others, which the script
        // failed on; they are empty here
        let cell =
            |index: usize| -> &str { row.get(index).and_then(Option::as_deref).unwrap_or("") };
        let mut entry = Map::new();
        let signature = clean_html(cell(0)).replace(' ', "");
        entry.insert(
            "Hexadecimal File Signature".into(),
            Value::String(signature.clone()),
        );
        let check_iso = clean_html(cell(1));
        let mut distinct: Vec<char> = check_iso.chars().collect();
        distinct.sort_unstable();
        distinct.dedup();
        entry.insert(
            "ISO 8859-1".into(),
            if distinct.len() <= 2 {
                Value::Null
            } else {
                Value::String(check_iso)
            },
        );
        let check = cell(3);
        entry.insert(
            "Filename Extension".into(),
            if check.is_empty() {
                Value::Null
            } else {
                Value::String(clean_html(check))
            },
        );
        let description = cell(4);
        if description.contains("url") {
            let splits: Vec<&str> = description.split('=').collect();
            let Some(url) = splits.get(1) else {
                return Err(Failure::new(format!(
                    "a description with \"url\" and no \"=\": {description}"
                )));
            };
            if url.contains('|') {
                // https://wiki.wireshark.org/Development/LibpcapFileFormat#Global_Header|title
                let split_more: Vec<&str> = url.split('|').collect();
                printed.push(pyjson::repr_list(&split_more));
                entry.insert("URL".into(), Value::String(split_more[0].to_string()));
            } else {
                entry.insert("URL".into(), Value::String(url.to_string()));
            }
            entry.insert("Description".into(), Value::String(clean_html(splits[0])));
        } else {
            entry.insert("Description".into(), Value::String(clean_html(description)));
        }
        let popular = POPULARS.contains(&signature.as_str());
        entry.insert("Popular".into(), Value::from(u8::from(popular)));
        entries.push(Value::Object(entry));
    }
    Ok((entries, printed))
}

/// The text of file_signatures.json: `json.dump(indent=4)`, without a line break at the
/// end.
pub(crate) fn file(entries: Vec<Value>) -> String {
    pyjson::dumps(&Value::Array(entries), Some(4))
}

/// `--revision REVISION`; `None` for --help.
fn parse_args(args: &[String]) -> Result<Option<Option<u64>>, Failure> {
    let usage = |message: String| Failure::usage(USAGE, PROG, message);
    let mut revision = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let value = match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--revision" => args
                .next()
                .ok_or_else(|| usage("argument --revision: expected one argument".into()))?,
            _ => match arg.strip_prefix("--revision=") {
                Some(value) => value,
                None => return Err(usage(format!("unrecognized arguments: {arg}"))),
            },
        };
        revision =
            Some(value.trim().parse().map_err(|_| {
                usage(format!("argument --revision: invalid int value: '{value}'"))
            })?);
    }
    Ok(Some(revision))
}

pub(crate) fn main(args: &[String]) -> Result<(), Failure> {
    let Some(revision) = parse_args(args)? else {
        print!("{HELP}");
        return Ok(());
    };
    let url = match revision {
        Some(revision) => format!("{ARTICLE}&action=raw&oldid={revision}"),
        None => format!("{ARTICLE}&action=raw"),
    };
    let wikitext = crate::http::get(&url)?;
    let rows = crate::wikitable::first_table_data(&wikitext)
        .ok_or_else(|| Failure::new(format!("{url}: no table")))?;
    let (entries, printed) = signatures(&rows)?;
    for line in printed {
        println!("{line}");
    }
    std::fs::write(data().join("file_signatures.json"), file(entries))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(rows: &[&[&str]]) -> Vec<Vec<Option<String>>> {
        rows.iter()
            .map(|row| row.iter().map(|cell| Some(cell.to_string())).collect())
            .collect()
    }

    #[test]
    fn clean_html_like_the_script() {
        assert_eq!(clean_html("<code>23 21</code>"), "23 21");
        assert_eq!(
            clean_html("{{show file signature|a1 b2}}\n{{show file signature|d4 c3}}"),
            "a1 b2 d4 c3"
        );
        assert_eq!(
            clean_html("[[Shebang (Unix)|shebang]] (#!)\u{1f} "),
            "Shebang (Unix)shebang (#!)"
        );
        assert_eq!(clean_html("a <b\nc> d"), "a b c d");
    }

    #[test]
    fn signatures_of_rows() {
        let (entries, printed) = signatures(&rows(&[
            &["Hex", "ISO", "Offset", "Extension", "Description"],
            &["<code>23 21</code>", "<code>#!</code>", "0", "", "Script (#!)"],
            &[
                "<pre>a1 b2 c3 d4</pre>",
                "{{show file signature|a1 b2 c3 d4}}",
                "0",
                "pcap",
                "Libpcap File Format<ref>{{cite web |url=https://wiki.wireshark.org/x#y|title=Libpcap|access-date=2018-06-19}}</ref>",
            ],
            &["<code>00</code>", "<code>\u{2400}</code>", "0", "a<br />b", "x {{cite web|url=https://e.org}}"],
        ]))
        .unwrap();
        assert_eq!(
            file(entries),
            r#"[
    {
        "Hexadecimal File Signature": "2321",
        "ISO 8859-1": null,
        "Filename Extension": null,
        "Description": "Script (#!)",
        "Popular": 0
    },
    {
        "Hexadecimal File Signature": "a1b2c3d4",
        "ISO 8859-1": "a1 b2 c3 d4",
        "Filename Extension": "pcap",
        "URL": "https://wiki.wireshark.org/x#y",
        "Description": "Libpcap File Format",
        "Popular": 0
    },
    {
        "Hexadecimal File Signature": "00",
        "ISO 8859-1": null,
        "Filename Extension": "ab",
        "URL": "https://e.org}}",
        "Description": "x  weburl",
        "Popular": 0
    }
]"#
        );
        assert_eq!(printed, ["['https://wiki.wireshark.org/x#y', 'title']"]);
    }

    #[test]
    fn rows_without_some_cells() {
        let mut table = rows(&[&["Hex", "ISO", "Offset", "Extension", "Description"]]);
        table.push(vec![
            Some("<code>00 01</code>".into()),
            Some("x".into()),
            None,
            None,
            None,
        ]);
        let (entries, _) = signatures(&table).unwrap();
        assert_eq!(entries[0]["Filename Extension"], Value::Null);
        assert_eq!(entries[0]["Description"], "");
    }

    #[test]
    fn revisions() {
        let args = |args: &[&str]| -> Vec<String> { args.iter().map(|a| a.to_string()).collect() };
        assert_eq!(parse_args(&[]).unwrap(), Some(None));
        assert_eq!(
            parse_args(&args(&["--revision", "1021969603"])).unwrap(),
            Some(Some(1021969603))
        );
        assert_eq!(parse_args(&args(&["-h"])).unwrap(), None);
        assert_eq!(parse_args(&args(&["--revision", "x"])).unwrap_err().code, 2);
        assert_eq!(parse_args(&args(&["x"])).unwrap_err().code, 2);
    }
}

//! JSON as Python's `json.dumps()` writes it, with `indent` or without: every character
//! outside printable ASCII escaped (`ensure_ascii`), floats like `repr()`, keys in their
//! order.

use serde_json::Value;
use std::fmt::Write;

/// `json.dumps(value, indent=indent)`: with an indent, items are on lines of their own
/// and separated by `,`; without, by `, `.
pub(crate) fn dumps(value: &Value, indent: Option<usize>) -> String {
    let mut out = String::new();
    write_value(&mut out, value, indent, 0);
    out
}

fn newline(out: &mut String, indent: Option<usize>, level: usize) {
    if let Some(indent) = indent {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', indent * level));
    }
}

fn write_value(out: &mut String, value: &Value, indent: Option<usize>, level: usize) {
    let separator = if indent.is_some() { "," } else { ", " };
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => match number.as_f64() {
            Some(float) if number.is_f64() => write_float(out, float),
            _ => {
                let _ = write!(out, "{number}");
            }
        },
        Value::String(text) => write_str(out, text),
        Value::Array(values) if values.is_empty() => out.push_str("[]"),
        Value::Array(values) => {
            out.push('[');
            for (i, value) in values.iter().enumerate() {
                if i > 0 {
                    out.push_str(separator);
                }
                newline(out, indent, level + 1);
                write_value(out, value, indent, level + 1);
            }
            newline(out, indent, level);
            out.push(']');
        }
        Value::Object(map) if map.is_empty() => out.push_str("{}"),
        Value::Object(map) => {
            out.push('{');
            for (i, (key, value)) in map.iter().enumerate() {
                if i > 0 {
                    out.push_str(separator);
                }
                newline(out, indent, level + 1);
                write_str(out, key);
                out.push_str(": ");
                write_value(out, value, indent, level + 1);
            }
            newline(out, indent, level);
            out.push('}');
        }
    }
}

/// A float like Python's `repr()`: the shortest form that reads back the same, with at
/// least one decimal (`1.0`), and exponents like `1e-05` and `1e+16`.
pub(crate) fn write_float(out: &mut String, float: f64) {
    if float.is_nan() {
        out.push_str("NaN");
        return;
    }
    if float.is_infinite() {
        out.push_str(if float > 0.0 { "Infinity" } else { "-Infinity" });
        return;
    }
    let abs = float.abs();
    if abs != 0.0 && !(1e-4..1e16).contains(&abs) {
        let formatted = format!("{float:e}");
        let (mantissa, exponent) = formatted.split_once('e').unwrap_or((&formatted, "0"));
        let exponent: i32 = exponent.parse().unwrap_or(0);
        let sign = if exponent < 0 { '-' } else { '+' };
        let _ = write!(out, "{mantissa}e{sign}{:02}", exponent.abs());
    } else {
        let _ = write!(out, "{float:?}");
    }
}

/// A string as `json.dumps()` writes it with `ensure_ascii=True`.
pub(crate) fn write_str(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
        }
    }
    out.push('"');
}

/// `repr()` of a str: in single quotes, or double quotes if it has single quotes and no
/// double quotes, with the control characters escaped.
pub(crate) fn repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            '\0'..='\u{1f}' | '\u{7f}'..='\u{a0}' | '\u{ad}' => {
                let _ = write!(out, "\\x{:02x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// `repr()` of a list of strs: `['a', 'b']`.
pub(crate) fn repr_list(items: &[&str]) -> String {
    let items: Vec<String> = items.iter().map(|item| repr(item)).collect();
    format!("[{}]", items.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn like_json_dumps() {
        let value: Value = serde_json::from_str(
            r#"{"a": [1, 0.5, null, true, [], {}], "b": "\u00e9\u20bf\ud83d\ude02\n\u007f\"\\/", "c": 1e-05}"#,
        )
        .unwrap();
        assert_eq!(
            dumps(&value, None),
            r#"{"a": [1, 0.5, null, true, [], {}], "b": "\u00e9\u20bf\ud83d\ude02\n\u007f\"\\/", "c": 1e-05}"#
        );
        assert_eq!(
            dumps(&json!({"a": [1, {"b": 2.0}], "c": []}), Some(3)),
            "{\n   \"a\": [\n      1,\n      {\n         \"b\": 2.0\n      }\n   ],\n   \"c\": []\n}"
        );
        assert_eq!(dumps(&json!([]), Some(4)), "[]");
    }

    #[test]
    fn repr_like_python() {
        assert_eq!(
            repr_list(&["https://wiki.wireshark.org/x#y", "title"]),
            "['https://wiki.wireshark.org/x#y', 'title']"
        );
        assert_eq!(repr("it's"), "\"it's\"");
        assert_eq!(repr("both'\""), "'both\\'\"'");
        assert_eq!(repr("a\\b\n\u{1}\u{e9}"), "'a\\\\b\\n\\x01\u{e9}'");
    }

    #[test]
    fn floats_like_repr() {
        for (float, python) in [
            (0.1, "0.1"),
            (1.0, "1.0"),
            (1e-5, "1e-05"),
            (1e16, "1e+16"),
            (123456789012345.6, "123456789012345.6"),
            (0.0001, "0.0001"),
            (-2.5e-7, "-2.5e-07"),
        ] {
            let mut out = String::new();
            write_float(&mut out, float);
            assert_eq!(out, python, "{float}");
        }
    }
}

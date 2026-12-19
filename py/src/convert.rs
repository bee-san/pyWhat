//! Conversions between the crate's data and the Python objects of the API: JSON values,
//! regex dicts and match dicts.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyList, PyString};
use pywhat::{Extension, Match, RegexEntry};
use serde_json::Value;
use std::sync::Arc;

/// A JSON value as Python's `json.loads()` makes it: integers stay `int`.
pub fn to_python<'py>(py: Python<'py>, value: &Value) -> PyResult<Bound<'py, PyAny>> {
    Ok(match value {
        Value::Null => py.None().into_bound(py),
        Value::Bool(b) => PyBool::new(py, *b).to_owned().into_any(),
        Value::Number(number) => {
            if let Some(i) = number.as_i64() {
                i.into_pyobject(py)?.into_any()
            } else if let Some(u) = number.as_u64() {
                u.into_pyobject(py)?.into_any()
            } else {
                number
                    .as_f64()
                    .unwrap_or(f64::NAN)
                    .into_pyobject(py)?
                    .into_any()
            }
        }
        Value::String(text) => PyString::new(py, text).into_any(),
        Value::Array(items) => {
            let list = PyList::empty(py);
            for item in items {
                list.append(to_python(py, item)?)?;
            }
            list.into_any()
        }
        Value::Object(map) => to_dict(py, map)?.into_any(),
    })
}

/// A JSON object as a dict, its keys in order.
pub fn to_dict<'py>(
    py: Python<'py>,
    map: &serde_json::Map<String, Value>,
) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new(py);
    for (key, value) in map {
        dict.set_item(key, to_python(py, value)?)?;
    }
    Ok(dict)
}

/// The dict of every regex, made once: the regex dicts of matches are copies of them, which
/// share their strings, as the matches of pyWhat 5 shared them with `load_regexes()`.
fn pattern_bases(py: Python<'_>) -> PyResult<&'static Vec<Py<PyDict>>> {
    static BASES: PyOnceLock<Vec<Py<PyDict>>> = PyOnceLock::new();
    BASES.get_or_try_init(py, || {
        pywhat::regexes()
            .iter()
            .map(|entry| Ok(to_dict(py, entry.to_json_value())?.unbind()))
            .collect()
    })
}

/// A regex as a dict, like an item of `load_regexes()` (without `"Children"`): a new dict,
/// with a list of tags of its own.
pub fn regex_dict<'py>(py: Python<'py>, entry: &RegexEntry) -> PyResult<Bound<'py, PyDict>> {
    let dict = pattern_bases(py)?[entry.index].bind(py).copy()?;
    dict.set_item("Tags", PyList::new(py, &entry.tags)?)?;
    Ok(dict)
}

/// The fields of a match that processors change, and that the match dict shows.
#[derive(Debug, Clone, PartialEq)]
struct Fields {
    matched: String,
    description: Option<String>,
    exploit: Option<String>,
    url: Option<String>,
    link: Option<String>,
    rarity: f64,
    tags: Vec<String>,
}

impl Fields {
    fn of(found: &Match) -> Fields {
        Fields {
            matched: found.matched.clone(),
            description: found.description.clone(),
            exploit: found.exploit.clone(),
            url: found.url.clone(),
            link: found.link.clone(),
            rarity: found.rarity,
            tags: found.tags.clone(),
        }
    }
}

/// What a processor written in Python returned for a match ([`Match::extension`]): the
/// object itself, which is the match from then on, with everything the processor put in
/// it, and the fields of the match as they were read from it.
struct Processed {
    object: Py<PyAny>,
    fields: Fields,
}

/// The `"Matched"` and `"Regex Pattern"` keys of a match dict.
const MATCHED: &str = "Matched";
const PATTERN: &str = "Regex Pattern";

/// A match as a dict: `{"Matched": ..., "Regex Pattern": {...}}`, plus `"Fragment"` if
/// `fragment` is given. A match that a Python processor returned is the object it returned,
/// with what Rust processors changed since then written into it.
pub fn match_dict<'py>(
    py: Python<'py>,
    found: &Match,
    fragment: Option<bool>,
) -> PyResult<Bound<'py, PyAny>> {
    let processed = found
        .extension
        .as_ref()
        .and_then(|extension| extension.0.downcast_ref::<Processed>());
    let object = match processed {
        Some(processed) => {
            let object = processed.object.bind(py).clone();
            write_changes(&object, &processed.fields, &Fields::of(found))?;
            object
        }
        None => new_match_dict(py, found)?.into_any(),
    };
    if let Some(fragment) = fragment {
        object.set_item("Fragment", fragment)?;
    }
    Ok(object)
}

fn new_match_dict<'py>(py: Python<'py>, found: &Match) -> PyResult<Bound<'py, PyDict>> {
    let entry = found.regex;
    let pattern = pattern_bases(py)?[entry.index].bind(py).copy()?;
    // As Match::write_json: the keys that the regex has, and the ones that children or
    // processors added
    let text = |key: &str, value: &Option<String>| -> PyResult<()> {
        if pattern.contains(key)? {
            pattern.set_item(key, value.as_deref())
        } else if let Some(value) = value {
            pattern.set_item(key, value)
        } else {
            Ok(())
        }
    };
    text("Description", &found.description)?;
    text("Exploit", &found.exploit)?;
    text("URL", &found.url)?;
    text("Link", &found.link)?;
    if found.rarity != entry.rarity {
        pattern.set_item("Rarity", found.rarity)?;
    }
    pattern.set_item("Tags", PyList::new(py, &found.tags)?)?;
    let dict = PyDict::new(py);
    dict.set_item(MATCHED, &found.matched)?;
    dict.set_item(PATTERN, pattern)?;
    Ok(dict)
}

/// Writes the fields that changed from `before` to `now` into a match object.
fn write_changes(object: &Bound<'_, PyAny>, before: &Fields, now: &Fields) -> PyResult<()> {
    if before == now {
        return Ok(());
    }
    if before.matched != now.matched {
        object.set_item(MATCHED, &now.matched)?;
    }
    let pattern = object.get_item(PATTERN)?;
    let texts = [
        ("Description", &before.description, &now.description),
        ("Exploit", &before.exploit, &now.exploit),
        ("URL", &before.url, &now.url),
        ("Link", &before.link, &now.link),
    ];
    for (key, before, now) in texts {
        if before != now {
            pattern.set_item(key, now.as_deref())?;
        }
    }
    if before.rarity != now.rarity {
        pattern.set_item("Rarity", now.rarity)?;
    }
    if before.tags != now.tags {
        pattern.set_item("Tags", PyList::new(object.py(), &now.tags)?)?;
    }
    Ok(())
}

/// `mapping.get(key)` as an optional string.
fn optional_text(mapping: &Bound<'_, PyAny>, key: &str) -> PyResult<Option<String>> {
    let value = mapping.call_method1("get", (key,))?;
    if value.is_none() {
        Ok(None)
    } else {
        Ok(Some(value.str()?.to_string()))
    }
}

/// The match after a processor written in Python returned `object` for it: its fields are
/// read from the object, which is kept with it.
pub fn read_processed(mut found: Match, object: Bound<'_, PyAny>) -> PyResult<Match> {
    found.matched = object.get_item(MATCHED)?.extract()?;
    let pattern = object.get_item(PATTERN)?;
    found.description = optional_text(&pattern, "Description")?;
    found.exploit = optional_text(&pattern, "Exploit")?;
    found.url = optional_text(&pattern, "URL")?;
    found.link = optional_text(&pattern, "Link")?;
    found.rarity = pattern.get_item("Rarity")?.extract()?;
    found.tags = pattern
        .get_item("Tags")?
        .try_iter()?
        .map(|tag| tag?.extract::<String>())
        .collect::<PyResult<_>>()?;
    let fields = Fields::of(&found);
    found.extension = Some(Extension(Arc::new(Processed {
        object: object.unbind(),
        fields,
    })));
    Ok(found)
}

/// The regex dict of a match dict (`match["Regex Pattern"]`).
pub fn pattern_of<'py>(found: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    found.get_item(PATTERN)
}

/// The matched text of a match dict (`match["Matched"]`).
pub fn matched_of(found: &Bound<'_, PyAny>) -> PyResult<String> {
    found.get_item(MATCHED)?.extract()
}

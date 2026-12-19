//! `Keys` (sorting), `top_matches()` and `get_link()`, on match dicts.

use crate::convert::{matched_of, pattern_of};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList};
use pywhat::Top;

/// The keys to sort matches by: `Keys.NAME`, `Keys.RARITY`, `Keys.MATCHED` and
/// `Keys.LIKELY` are functions of a match, and `Keys.NONE` doesn't sort.
#[pyclass(module = "pywhat.helper", name = "Keys", frozen)]
pub struct Keys;

impl Keys {
    /// `Keys.NONE`.
    pub fn none(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
        static NONE: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        NONE.get_or_try_init(py, || {
            Ok::<_, PyErr>(Bound::new(py, Keys)?.into_any().unbind())
        })
        .map(|none| none.bind(py))
    }
}

#[pymethods]
impl Keys {
    #[classattr]
    #[allow(non_snake_case)]
    fn NAME(py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(wrap_pyfunction!(name_key, py)?.into_any().unbind())
    }

    #[classattr]
    #[allow(non_snake_case)]
    fn RARITY(py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(wrap_pyfunction!(rarity_key, py)?.into_any().unbind())
    }

    #[classattr]
    #[allow(non_snake_case)]
    fn MATCHED(py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(wrap_pyfunction!(matched_key, py)?.into_any().unbind())
    }

    #[classattr]
    #[allow(non_snake_case)]
    fn LIKELY(py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(wrap_pyfunction!(likelihood, py)?.into_any().unbind())
    }

    #[classattr]
    #[allow(non_snake_case)]
    fn NONE(py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Keys::none(py)?.clone().unbind())
    }

    fn __repr__(&self) -> &'static str {
        "Keys.NONE"
    }
}

/// The name of the regex of a match (`Keys.NAME`).
#[pyfunction]
#[pyo3(name = "NAME")]
fn name_key<'py>(found: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    pattern_of(found)?.get_item("Name")
}

/// The rarity of a match (`Keys.RARITY`).
#[pyfunction]
#[pyo3(name = "RARITY")]
fn rarity_key<'py>(found: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    pattern_of(found)?.get_item("Rarity")
}

/// The matched text (`Keys.MATCHED`).
#[pyfunction]
#[pyo3(name = "MATCHED")]
fn matched_key<'py>(found: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    found.get_item("Matched")
}

/// Whether a match is a less likely fragment, and its rarity: what sorts the most likely
/// matches first. A fragment of a longer word or match is less likely unless its rarity is
/// 1, and the higher the rarity, the more likely the match.
fn likely(found: &Bound<'_, PyAny>) -> PyResult<(bool, f64)> {
    let rarity: f64 = pattern_of(found)?.get_item("Rarity")?.extract()?;
    let fragment = found.call_method1("get", ("Fragment",))?.is_truthy()?;
    Ok((fragment && rarity < 1.0, -rarity))
}

/// The key that sorts the most likely matches first (`Keys.LIKELY`): (whether the match is
/// a fragment whose rarity is under 1, minus its rarity).
#[pyfunction]
#[pyo3(name = "LIKELY")]
pub fn likelihood(found: &Bound<'_, PyAny>) -> PyResult<(bool, f64)> {
    likely(found)
}

/// `identified`, a dict that `Identifier.identify()` returns, with only the `top` most
/// likely of its matches: a number such as 10, a percentage such as "5%", or "all". The
/// location of the most likely match comes first, with its matches, then the location of
/// the most likely of the others, and so on. `key` sorts the matches of each location
/// instead, and `start` leaves out the `start` most likely matches.
#[pyfunction]
#[pyo3(signature = (identified, top, *, start = 0, key = None, reverse = false))]
pub fn top_matches<'py>(
    py: Python<'py>,
    identified: &Bound<'py, PyAny>,
    top: &Bound<'py, PyAny>,
    start: usize,
    key: Option<Bound<'py, PyAny>>,
    reverse: bool,
) -> PyResult<Bound<'py, PyDict>> {
    let top = Top::parse(&top.str()?.to_cow()?).map_err(pyo3::exceptions::PyValueError::new_err)?;
    // (location, match) of every match, in the order they were found
    let mut found: Vec<(Bound<'py, PyAny>, Bound<'py, PyAny>)> = Vec::new();
    let regexes = identified.call_method1("get", ("Regexes",))?;
    if regexes.is_truthy()? {
        for item in regexes.call_method0("items")?.try_iter()? {
            let (location, matches): (Bound<'py, PyAny>, Bound<'py, PyAny>) = item?.extract()?;
            for found_match in matches.try_iter()? {
                found.push((location.clone(), found_match?));
            }
        }
    }
    let selected: Vec<(Bound<'py, PyAny>, Bound<'py, PyAny>)> = if top == Top::All {
        found.into_iter().skip(start).collect()
    } else {
        let count = top.of(found.len());
        let mut ranked = found
            .into_iter()
            .map(|pair| Ok((likely(&pair.1)?, pair)))
            .collect::<PyResult<Vec<_>>>()?;
        ranked.sort_by(|(a, _), (b, _)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        ranked
            .into_iter()
            .skip(start)
            .take(count)
            .map(|(_, pair)| pair)
            .collect()
    };
    // The matches of each location, the locations in the order of their first match
    let grouped = PyDict::new(py);
    for (location, found_match) in selected {
        match grouped.get_item(&location)? {
            Some(matches) => matches.cast::<PyList>()?.append(found_match)?,
            None => grouped.set_item(&location, PyList::new(py, [found_match])?)?,
        }
    }
    let key = match key.filter(|key| !key.is_none()) {
        Some(key) => key,
        None => crate::ranking::Keys::none(py)?.clone(),
    };
    if key.ne(Keys::none(py)?)? {
        let kwargs = PyDict::new(py);
        kwargs.set_item("key", &key)?;
        kwargs.set_item("reverse", reverse)?;
        for matches in grouped.values() {
            matches.call_method("sort", (), Some(&kwargs))?;
        }
    }
    // {**identified, "Regexes": ...}
    let result = PyDict::new(py);
    for item in identified.call_method0("items")?.try_iter()? {
        let (name, value): (Bound<'py, PyAny>, Bound<'py, PyAny>) = item?.extract()?;
        result.set_item(name, value)?;
    }
    if grouped.is_empty() {
        result.set_item("Regexes", py.None())?;
    } else {
        result.set_item("Regexes", grouped)?;
    }
    Ok(result)
}

/// The link to analyse a match in the browser, or None: the "Link" that a processor gave
/// it, such as the OpenStreetMap link of coordinates, otherwise the "URL" of its regex
/// followed by the matched text without spaces.
#[pyfunction]
pub fn get_link(found: &Bound<'_, PyAny>) -> PyResult<Option<String>> {
    let pattern = pattern_of(found)?;
    let text = |key: &str| -> PyResult<Option<String>> {
        let value = pattern.call_method1("get", (key,))?;
        if value.is_truthy()? {
            Ok(Some(value.str()?.to_string()))
        } else {
            Ok(None)
        }
    };
    if let Some(link) = text("Link")? {
        return Ok(Some(link));
    }
    Ok(text("URL")?.map(|url| {
        format!(
            "{url}{}",
            matched_of(found).unwrap_or_default().replace(' ', "")
        )
    }))
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Keys>()?;
    module.add_function(wrap_pyfunction!(top_matches, module)?)?;
    module.add_function(wrap_pyfunction!(get_link, module)?)?;
    Ok(())
}

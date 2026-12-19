//! `Processor`, pyWhat's processors, and processors written in Python running in the
//! crate's identification.

use crate::convert::{match_dict, matched_of, pattern_of, read_processed};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFrozenSet, PyList, PyTuple};
use pywhat::cli::verify;
use pywhat::processors::{self as core, append_to_description};
use pywhat::Match;
use std::collections::HashSet;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// The first error that Python code raised during a search, which stops the search and is
/// raised to the caller.
#[derive(Default)]
pub struct ErrorSlot(Mutex<Option<PyErr>>);

impl ErrorSlot {
    pub fn set(&self, error: PyErr) {
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.is_none() {
            *slot = Some(error);
        }
    }

    pub fn is_set(&self) -> bool {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    pub fn take(&self) -> Option<PyErr> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// The names of the regexes that processors written in Python process, kept for the life
/// of the process (the crate's processors name regexes with `&'static str`). There are as
/// many as there are distinct names, usually names of regexes.
fn intern(name: String) -> &'static str {
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut names = NAMES
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(&interned) = names.get(name.as_str()) {
        return interned;
    }
    let interned: &'static str = Box::leak(name.into_boxed_str());
    names.insert(interned);
    interned
}

/// A processor written in Python, in the crate's identification: its `process()` gets the
/// match as a dict.
struct PythonProcessor {
    object: Py<PyAny>,
    names: Vec<&'static str>,
    error: Arc<ErrorSlot>,
}

impl pywhat::Processor for PythonProcessor {
    fn names(&self) -> &[&str] {
        &self.names
    }

    fn process(&self, found: Match) -> Option<Match> {
        if self.error.is_set() {
            return None;
        }
        Python::attach(|py| -> PyResult<Option<Match>> {
            let dict = match_dict(py, &found, None)?;
            let processed = self.object.bind(py).call_method1("process", (dict,))?;
            if processed.is_none() {
                return Ok(None);
            }
            read_processed(found, processed).map(Some)
        })
        .unwrap_or_else(|error| {
            self.error.set(error);
            None
        })
    }
}

/// The crate's processors for Python processor objects: pyWhat's own processors (not their
/// subclasses) run in Rust, the others call their `process()`, and its errors go to
/// `error`.
pub fn core_processors(
    processors: &Bound<'_, PyAny>,
    error: &Arc<ErrorSlot>,
) -> PyResult<Vec<Arc<dyn pywhat::Processor>>> {
    let mut core_processors: Vec<Arc<dyn pywhat::Processor>> = Vec::new();
    for processor in processors.try_iter()? {
        let processor = processor?;
        let native: Option<Arc<dyn pywhat::Processor>> =
            if processor.is_exact_instance_of::<UnixTimestampProcessor>() {
                Some(Arc::new(core::UnixTimestamp))
            } else if processor.is_exact_instance_of::<BitcoinAddressProcessor>() {
                Some(Arc::new(core::BitcoinAddress))
            } else if processor.is_exact_instance_of::<ValidatorProcessor>() {
                Some(Arc::new(core::Validator::new()))
            } else if processor.is_exact_instance_of::<OpenStreetMapProcessor>() {
                Some(Arc::new(core::OpenStreetMap))
            } else {
                // The others, GoogleAPIKeyVerifier too (its `results` are the answers that
                // it has had), run their `process()`
                None
            };
        let core_processor = match native {
            Some(native) => native,
            None => {
                let names = processor
                    .getattr("names")?
                    .try_iter()?
                    .map(|name| Ok(intern(name?.extract()?)))
                    .collect::<PyResult<Vec<_>>>()?;
                Arc::new(PythonProcessor {
                    object: processor.unbind(),
                    names,
                    error: error.clone(),
                })
            }
        };
        core_processors.push(core_processor);
    }
    Ok(core_processors)
}

/// Processes the matches of the regexes named in `names`, one match at a time. Subclass it
/// and override `process()`.
#[pyclass(subclass, module = "pywhat.processors", name = "Processor")]
pub struct Processor;

#[pymethods]
impl Processor {
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn py_new(_args: &Bound<'_, PyTuple>, _kwargs: Option<&Bound<'_, PyDict>>) -> Self {
        Processor
    }

    /// The names of the regexes (their "Name" in the regex files) whose matches to process.
    #[classattr]
    fn names(py: Python<'_>) -> Py<PyTuple> {
        PyTuple::empty(py).unbind()
    }

    /// Processes a match, a dict like the matches that `Identifier.identify()` returns.
    /// Returns the match, which may be changed, or None to filter it out.
    #[pyo3(name = "process")]
    fn process<'py>(&self, found: Bound<'py, PyAny>) -> Bound<'py, PyAny> {
        found
    }
}

/// `description. addition` into the "Description" of a match dict.
fn add_to_description(found: &Bound<'_, PyAny>, addition: &str) -> PyResult<()> {
    let pattern = pattern_of(found)?;
    let description = pattern.call_method1("get", ("Description",))?;
    let description: Option<String> = if description.is_none() {
        None
    } else {
        Some(description.str()?.to_string())
    };
    pattern.set_item(
        "Description",
        append_to_description(description.as_deref(), addition),
    )
}

/// Adds the date and time of a Unix timestamp, in UTC, to its description: "1637093119"
/// gets "Date: November 16, 2021 8:05:19 PM UTC".
#[pyclass(extends = Processor, subclass, module = "pywhat.processors")]
pub struct UnixTimestampProcessor;

#[pymethods]
impl UnixTimestampProcessor {
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn py_new(
        _args: &Bound<'_, PyTuple>,
        _kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Processor).add_subclass(UnixTimestampProcessor)
    }

    #[classattr]
    fn names(py: Python<'_>) -> PyResult<Py<PyTuple>> {
        Ok(PyTuple::new(py, pywhat::Processor::names(&core::UnixTimestamp))?.unbind())
    }

    fn process<'py>(&self, found: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let name: String = pattern_of(&found)?.get_item("Name")?.extract()?;
        if let Some(date) = core::UnixTimestamp::date(&name, &matched_of(&found)?) {
            add_to_description(&found, &date)?;
        }
        Ok(found)
    }
}

/// Filters out the matches of the Bitcoin regex whose checksum is wrong.
#[pyclass(extends = Processor, subclass, module = "pywhat.processors")]
pub struct BitcoinAddressProcessor;

#[pymethods]
impl BitcoinAddressProcessor {
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn py_new(
        _args: &Bound<'_, PyTuple>,
        _kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Processor).add_subclass(BitcoinAddressProcessor)
    }

    #[classattr]
    fn names(py: Python<'_>) -> PyResult<Py<PyTuple>> {
        Ok(PyTuple::new(py, pywhat::Processor::names(&core::BitcoinAddress))?.unbind())
    }

    fn process<'py>(&self, found: Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let valid = pywhat::is_bitcoin_address(&matched_of(&found)?);
        Ok(valid.then_some(found))
    }
}

/// Filters out the matches whose checksum is wrong, for the regexes that name one in their
/// "Validator" (see `pywhat.validators`).
#[pyclass(extends = Processor, subclass, module = "pywhat.processors")]
pub struct ValidatorProcessor;

#[pymethods]
impl ValidatorProcessor {
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn py_new(
        _args: &Bound<'_, PyTuple>,
        _kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Processor).add_subclass(ValidatorProcessor)
    }

    #[getter]
    fn names<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        PyList::new(py, pywhat::Processor::names(&core::Validator::new()))
    }

    fn process<'py>(&self, found: Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let name: String = pattern_of(&found)?.get_item("Validator")?.extract()?;
        let validator = pywhat::validators::validator(&name)
            .ok_or_else(|| pyo3::exceptions::PyKeyError::new_err(name.clone()))?;
        let valid = validator(&matched_of(&found)?);
        Ok(valid.then_some(found))
    }
}

/// Links coordinates to OpenStreetMap instead of Google Maps (`--map osm`): the "Link" of
/// the match is the search of OpenStreetMap for them.
#[pyclass(extends = Processor, subclass, module = "pywhat.processors")]
pub struct OpenStreetMapProcessor;

#[pymethods]
impl OpenStreetMapProcessor {
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn py_new(
        _args: &Bound<'_, PyTuple>,
        _kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyClassInitializer<Self> {
        PyClassInitializer::from(Processor).add_subclass(OpenStreetMapProcessor)
    }

    #[classattr]
    fn names(py: Python<'_>) -> PyResult<Py<PyList>> {
        Ok(PyList::new(py, pywhat::Processor::names(&core::OpenStreetMap))?.unbind())
    }

    #[classattr]
    fn url() -> &'static str {
        core::OpenStreetMap::URL
    }

    /// The text to search OpenStreetMap for: "52.6169586,-1.9779857" for
    /// "52.6169586, -1.9779857".
    #[staticmethod]
    fn query(coordinates: &str) -> String {
        core::OpenStreetMap::query(coordinates)
    }

    fn process<'py>(
        slf: &Bound<'py, Self>,
        found: Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let url: String = slf.getattr("url")?.extract()?;
        let query = core::OpenStreetMap::query(&matched_of(&found)?);
        let pattern = pattern_of(&found)?;
        pattern.set_item("Link", format!("{url}{}", core::quote(&query, b",")))?;
        pattern.set_item("URL", url)?;
        Ok(found)
    }
}

/// Asks Google whether Google API keys are valid, and adds the answer to their description
/// (`--verify`). Every key is sent to Google once.
#[pyclass(extends = Processor, subclass, module = "pywhat.processors")]
pub struct GoogleAPIKeyVerifier {
    inner: Arc<verify::GoogleApiKeyVerifier>,
    #[pyo3(get)]
    timeout: f64,
    /// The answer for each key, when `process()` is called from Python.
    #[pyo3(get)]
    results: Py<PyDict>,
}

#[pymethods]
impl GoogleAPIKeyVerifier {
    #[new]
    #[pyo3(signature = (timeout = 10.0))]
    fn py_new(py: Python<'_>, timeout: f64) -> PyResult<PyClassInitializer<Self>> {
        let duration = std::time::Duration::try_from_secs_f64(timeout)
            .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?;
        Ok(
            PyClassInitializer::from(Processor).add_subclass(GoogleAPIKeyVerifier {
                inner: Arc::new(verify::GoogleApiKeyVerifier::with_timeout(duration)),
                timeout,
                results: PyDict::new(py).unbind(),
            }),
        )
    }

    #[classattr]
    fn names(py: Python<'_>) -> PyResult<Py<PyList>> {
        Ok(PyList::new(py, ["Google API Key"])?.unbind())
    }

    #[classattr]
    fn url() -> &'static str {
        verify::GoogleApiKeyVerifier::URL
    }

    #[classattr]
    fn valid_key_reasons(py: Python<'_>) -> PyResult<Py<PyFrozenSet>> {
        Ok(PyFrozenSet::new(py, verify::GoogleApiKeyVerifier::VALID_KEY_REASONS)?.unbind())
    }

    /// Asks Google whether `key` is valid, and returns the answer, e.g. "valid, Google
    /// accepted the key".
    fn verify(&self, py: Python<'_>, key: &str) -> String {
        py.detach(|| self.inner.verify(key))
    }

    /// The answer for a key that Google answered an HTTP error for.
    fn describe_error(&self, code: u16, body: &[u8]) -> String {
        verify::GoogleApiKeyVerifier::describe_error(code, body)
    }

    fn process<'py>(
        slf: &Bound<'py, Self>,
        found: Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let key = matched_of(&found)?;
        let results = slf.borrow().results.bind(slf.py()).clone();
        let result = match results.get_item(&key)? {
            Some(result) => result,
            None => {
                let result = slf.call_method1("verify", (&key,))?;
                results.set_item(&key, &result)?;
                result
            }
        };
        add_to_description(&found, &format!("Verification: {}", result.str()?))?;
        Ok(found)
    }
}

/// New instances of the processors that pyWhat uses by default.
#[pyfunction]
pub fn default_processors(py: Python<'_>) -> PyResult<Bound<'_, PyList>> {
    PyList::new(
        py,
        [
            Bound::new(
                py,
                UnixTimestampProcessor::py_new(&PyTuple::empty(py), None),
            )?
            .into_any(),
            Bound::new(
                py,
                BitcoinAddressProcessor::py_new(&PyTuple::empty(py), None),
            )?
            .into_any(),
            Bound::new(py, ValidatorProcessor::py_new(&PyTuple::empty(py), None))?.into_any(),
        ],
    )
}

/// New instances of the processors that ask a service whether a key is valid (`--verify`).
/// They send the keys that are found to the service, so they aren't default processors.
#[pyfunction]
pub fn verifiers(py: Python<'_>) -> PyResult<Bound<'_, PyList>> {
    PyList::new(
        py,
        [Bound::new(py, GoogleAPIKeyVerifier::py_new(py, 10.0)?)?],
    )
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Processor>()?;
    module.add_class::<UnixTimestampProcessor>()?;
    module.add_class::<BitcoinAddressProcessor>()?;
    module.add_class::<ValidatorProcessor>()?;
    module.add_class::<OpenStreetMapProcessor>()?;
    module.add_class::<GoogleAPIKeyVerifier>()?;
    module.add_function(wrap_pyfunction!(default_processors, module)?)?;
    module.add_function(wrap_pyfunction!(verifiers, module)?)?;
    Ok(())
}

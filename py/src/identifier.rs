//! `Identifier`, `Progress` and `Keys`: identification of texts, files and directories, on
//! the crate's [`pywhat::Identifier`].

use crate::convert::{match_dict, to_dict};
use crate::filter::{filter_of, Distribution, Filter};
use crate::processors::{core_processors, default_processors, ErrorSlot};
use crate::ranking::Keys;
use pyo3::exceptions::PyOSError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};
use pywhat::{Found, InputOptions, SearchInputs, Unreadable};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// The `Progress` named tuple: (location, files_done, files, regexes_done, regexes, regex).
pub fn progress_type(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static PROGRESS: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    PROGRESS
        .get_or_try_init(py, || -> PyResult<Py<PyAny>> {
            let fields = [
                "location",
                "files_done",
                "files",
                "regexes_done",
                "regexes",
                "regex",
            ];
            let kwargs = PyDict::new(py);
            kwargs.set_item("module", "pywhat.identifier")?;
            let progress = py
                .import("collections")?
                .getattr("namedtuple")?
                .call(("Progress", fields), Some(&kwargs))?;
            progress.setattr(
                "__doc__",
                "How far a search is: the file that is searched (or \"text\"), how many of how \
                 many files have been searched, how many of how many regex searches of the file \
                 are done, and the name of a regex that is searched for now (None once the file \
                 has been searched).",
            )?;
            Ok(progress.unbind())
        })
        .map(|progress| progress.bind(py))
}

/// A search of inputs, which raises the errors of the Python code that it calls.
pub struct Search {
    inputs: SearchInputs<'static>,
    error: Arc<ErrorSlot>,
}

/// What a search finds: (kind, location, value).
type Item<'py> = (&'static str, String, Bound<'py, PyAny>);

impl Search {
    fn next<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Item<'py>>> {
        let inputs = &mut self.inputs;
        let item = py.detach(|| inputs.next());
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        py.check_signals()?;
        Ok(match item {
            None => None,
            Some(Ok(Found::FileSignature {
                location,
                signature,
            })) => Some((
                "File Signatures",
                location,
                to_dict(py, signature)?.into_any(),
            )),
            Some(Ok(Found::Match { location, found })) => {
                let value = match_dict(py, &found, Some(found.fragment))?;
                Some(("Regexes", location, value))
            }
            Some(Err(unreadable)) => return Err(os_error(py, unreadable)),
        })
    }
}

/// The OSError that Python's `open()` raises for a file that can't be read, such as
/// `PermissionError(13, 'Permission denied')` with the path as its `filename`.
fn os_error(py: Python<'_>, unreadable: Unreadable) -> PyErr {
    let Unreadable { path, error, .. } = unreadable;
    let raised = || -> PyResult<PyErr> {
        let Some(code) = error.raw_os_error() else {
            return Ok(PyErr::from(error));
        };
        let text = error.to_string();
        let message = text
            .strip_suffix(&format!(" (os error {code})"))
            .unwrap_or(&text);
        let path = path.to_string_lossy();
        // OSError(errno, ...) makes the subclass of the error, e.g. PermissionError; on
        // Windows from the Windows error code (winerror)
        let os_error = py.get_type::<PyOSError>();
        let value = if cfg!(windows) {
            os_error.call1((code, message, path, code))?
        } else {
            os_error.call1((code, message, path))?
        };
        Ok(PyErr::from_value(value))
    };
    raised().unwrap_or_else(|error| error)
}

/// What `iter_identify()` returns: yields everything as soon as it is found.
#[pyclass(module = "pywhat.identifier", name = "IterIdentify")]
pub struct IterIdentify {
    search: Search,
}

#[pymethods]
impl IterIdentify {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        match self.search.next(py)? {
            Some((kind, location, value)) => Ok(Some(PyTuple::new(
                py,
                [
                    PyString::new(py, kind).into_any(),
                    PyString::new(py, &location).into_any(),
                    value,
                ],
            )?)),
            None => Ok(None),
        }
    }
}

/// Identifies texts, files and directories.
#[pyclass(subclass, module = "pywhat.identifier", name = "Identifier")]
pub struct Identifier {
    /// The regexes to search for, unless a call gives others (a `Distribution`).
    #[pyo3(get, set)]
    distribution: Py<PyAny>,
    /// The regexes to search for without their boundaries (a `Filter`).
    #[pyo3(get, set)]
    boundaryless: Py<PyAny>,
    /// The processors, unless a call gives others.
    #[pyo3(get, set)]
    processors: Py<PyAny>,
    key: Py<PyAny>,
    reverse: bool,
}

/// The options of a search, as `identify()` and the others take them.
struct Options<'a, 'py> {
    only_text: bool,
    dist: Option<&'a Bound<'py, PyAny>>,
    boundaryless: Option<&'a Bound<'py, PyAny>>,
    include_filenames: bool,
    processors: Option<&'a Bound<'py, PyAny>>,
    progress: Option<&'a Bound<'py, PyAny>>,
}

/// `value`, or `default` if it is `None`.
fn given<'a, 'py>(
    value: Option<&'a Bound<'py, PyAny>>,
    default: &'a Bound<'py, PyAny>,
) -> &'a Bound<'py, PyAny> {
    value.filter(|value| !value.is_none()).unwrap_or(default)
}

impl Identifier {
    fn search(
        &self,
        py: Python<'_>,
        inputs: Vec<String>,
        options: Options<'_, '_>,
    ) -> PyResult<Search> {
        let error = Arc::new(ErrorSlot::default());
        let dist = filter_of(given(options.dist, self.distribution.bind(py)))?;
        let boundaryless = filter_of(given(options.boundaryless, self.boundaryless.bind(py)))?;
        let processors =
            core_processors(given(options.processors, self.processors.bind(py)), &error)?;
        let identifier = pywhat::Identifier::new(dist, boundaryless, Vec::new())
            .with_shared_processors(processors);
        let mut inputs = identifier.search_inputs(
            inputs,
            InputOptions {
                only_text: options.only_text,
                include_filenames: options.include_filenames,
            },
        );
        if let Some(progress) = options.progress.filter(|progress| !progress.is_none()) {
            inputs = inputs.with_progress(progress_callback(py, progress, &error)?);
        }
        Ok(Search { inputs, error })
    }

    /// What `identify()` returns, from a search: the matches sorted by `key`.
    fn collect<'py>(
        &self,
        py: Python<'py>,
        mut search: Search,
        key: Option<&Bound<'py, PyAny>>,
        reverse: Option<bool>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let key = given(key, self.key.bind(py)).clone();
        let reverse = reverse.unwrap_or(self.reverse);
        let signatures = PyDict::new(py);
        let regexes = PyDict::new(py);
        while let Some((kind, location, value)) = search.next(py)? {
            if kind == "Regexes" {
                match regexes.get_item(&location)? {
                    Some(matches) => matches.cast::<PyList>()?.append(value)?,
                    None => regexes.set_item(&location, PyList::new(py, [value])?)?,
                }
            } else {
                signatures.set_item(&location, value)?;
            }
        }
        if key.ne(Keys::none(py)?)? {
            let kwargs = PyDict::new(py);
            kwargs.set_item("key", &key)?;
            kwargs.set_item("reverse", reverse)?;
            for matches in regexes.values() {
                matches.call_method("sort", (), Some(&kwargs))?;
            }
        }
        let identified = PyDict::new(py);
        let none = py.None();
        identified.set_item(
            "File Signatures",
            if signatures.is_empty() {
                none.bind(py)
            } else {
                signatures.as_any()
            },
        )?;
        identified.set_item(
            "Regexes",
            if regexes.is_empty() {
                none.bind(py)
            } else {
                regexes.as_any()
            },
        )?;
        Ok(identified)
    }
}

/// The crate's progress callback, calling `progress` with a `Progress` before every regex
/// search, with the number of searches of the file that started before it, and once a file
/// has been searched. (The crate also reports the end of a search while others still run,
/// for a large text whose regexes are searched for in parallel; those calls are left out.)
fn progress_callback(
    py: Python<'_>,
    progress: &Bound<'_, PyAny>,
    error: &Arc<ErrorSlot>,
) -> PyResult<pywhat::ProgressFn<'static>> {
    let callback = progress.clone().unbind();
    let progress_type = progress_type(py)?.clone().unbind();
    let error = error.clone();
    // How many searches of the file have started (the crate makes one call at a time)
    let started = AtomicUsize::new(0);
    Ok(Box::new(move |reported: pywhat::Progress<'_>| {
        if error.is_set() {
            return;
        }
        let (regexes_done, regex) = match (reported.started, reported.regex) {
            (Some(regex), _) => (started.fetch_add(1, Ordering::Relaxed), Some(regex)),
            (None, None) => {
                started.store(0, Ordering::Relaxed);
                (reported.regexes_done, None)
            }
            (None, Some(_)) => return,
        };
        Python::attach(|py| -> PyResult<()> {
            let value = progress_type.bind(py).call1((
                reported.location,
                reported.files_done,
                reported.files,
                regexes_done,
                reported.regexes,
                regex,
            ))?;
            callback.bind(py).call1((value,))?;
            Ok(())
        })
        .unwrap_or_else(|raised| error.set(raised));
    }))
}

/// The inputs of `iter_identify()`: a text (or path), or several.
fn inputs_of(text: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    if let Ok(text) = text.cast::<PyString>() {
        return Ok(vec![text.to_cow()?.into_owned()]);
    }
    text.try_iter()?.map(|input| input?.extract()).collect()
}

#[pymethods]
impl Identifier {
    #[new]
    #[pyo3(signature = (*, dist = None, key = None, reverse = false, boundaryless = None, processors = None))]
    fn py_new(
        py: Python<'_>,
        dist: Option<Bound<'_, PyAny>>,
        key: Option<Bound<'_, PyAny>>,
        reverse: bool,
        boundaryless: Option<Bound<'_, PyAny>>,
        processors: Option<Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let distribution = match dist.filter(|dist| !dist.is_none()) {
            Some(dist) => dist,
            None => py.get_type::<Distribution>().call0()?,
        };
        let boundaryless = match boundaryless.filter(|filter| !filter.is_none()) {
            Some(filter) => filter,
            None => {
                let none = PyDict::new(py);
                none.set_item("Tags", PyList::empty(py))?;
                py.get_type::<Filter>().call1((none,))?
            }
        };
        let processors = match processors.filter(|processors| !processors.is_none()) {
            Some(processors) => {
                PyList::new(py, processors.try_iter()?.collect::<PyResult<Vec<_>>>()?)?
            }
            None => default_processors(py)?,
        };
        let key = match key.filter(|key| !key.is_none()) {
            Some(key) => key,
            None => Keys::none(py)?.clone(),
        };
        Ok(Identifier {
            distribution: distribution.unbind(),
            boundaryless: boundaryless.unbind(),
            processors: processors.into_any().unbind(),
            key: key.unbind(),
            reverse,
        })
    }

    /// Identifies everything in `text`, or in the file or directory (searched recursively)
    /// at the path `text` if `only_text` is false. Returns {"File Signatures": {location:
    /// signature} or None, "Regexes": {location: [match, ...]} or None}, where the location
    /// is "text" or a file. `progress`, if given, is called with a `Progress` as the search
    /// goes on.
    #[pyo3(signature = (
        text, *, only_text = true, dist = None, key = None, reverse = None, boundaryless = None,
        include_filenames = false, processors = None, progress = None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn identify<'py>(
        &self,
        py: Python<'py>,
        text: String,
        only_text: bool,
        dist: Option<Bound<'py, PyAny>>,
        key: Option<Bound<'py, PyAny>>,
        reverse: Option<bool>,
        boundaryless: Option<Bound<'py, PyAny>>,
        include_filenames: bool,
        processors: Option<Bound<'py, PyAny>>,
        progress: Option<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let options = Options {
            only_text,
            dist: dist.as_ref(),
            boundaryless: boundaryless.as_ref(),
            include_filenames,
            processors: processors.as_ref(),
            progress: progress.as_ref(),
        };
        let search = self.search(py, vec![text], options)?;
        self.collect(py, search, key.as_ref(), reverse)
    }

    /// Identifies several inputs, each a file, a directory or text like the text of
    /// `identify()`, which has the same options. For one input, this returns what
    /// `identify()` returns; for several, the matches and file signatures of every file are
    /// under its path, and the matches in texts are under "text".
    #[pyo3(signature = (
        inputs, *, only_text = true, dist = None, key = None, reverse = None, boundaryless = None,
        include_filenames = false, processors = None, progress = None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn identify_inputs<'py>(
        &self,
        py: Python<'py>,
        inputs: Bound<'py, PyAny>,
        only_text: bool,
        dist: Option<Bound<'py, PyAny>>,
        key: Option<Bound<'py, PyAny>>,
        reverse: Option<bool>,
        boundaryless: Option<Bound<'py, PyAny>>,
        include_filenames: bool,
        processors: Option<Bound<'py, PyAny>>,
        progress: Option<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let inputs: Vec<String> = inputs
            .try_iter()?
            .map(|input| input?.extract())
            .collect::<PyResult<_>>()?;
        let options = Options {
            only_text,
            dist: dist.as_ref(),
            boundaryless: boundaryless.as_ref(),
            include_filenames,
            processors: processors.as_ref(),
            progress: progress.as_ref(),
        };
        let search = self.search(py, inputs, options)?;
        self.collect(py, search, key.as_ref(), reverse)
    }

    /// Like `identify()`, or `identify_inputs()` if `text` is a list of inputs, but yields
    /// everything as soon as it is found, as (kind, location, value): ("File Signatures",
    /// location, signature) for a file with a signature, before its matches, and
    /// ("Regexes", location, match) for every match. The matches are in the order they are
    /// found, unsorted.
    #[pyo3(signature = (
        text, *, only_text = true, dist = None, boundaryless = None, include_filenames = false,
        processors = None, progress = None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn iter_identify(
        &self,
        py: Python<'_>,
        text: Bound<'_, PyAny>,
        only_text: bool,
        dist: Option<Bound<'_, PyAny>>,
        boundaryless: Option<Bound<'_, PyAny>>,
        include_filenames: bool,
        processors: Option<Bound<'_, PyAny>>,
        progress: Option<Bound<'_, PyAny>>,
    ) -> PyResult<IterIdentify> {
        let options = Options {
            only_text,
            dist: dist.as_ref(),
            boundaryless: boundaryless.as_ref(),
            include_filenames,
            processors: processors.as_ref(),
            progress: progress.as_ref(),
        };
        let search = self.search(py, inputs_of(&text)?, options)?;
        Ok(IterIdentify { search })
    }
}

pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Identifier>()?;
    module.add_class::<IterIdentify>()?;
    module.add("Progress", progress_type(module.py())?)?;
    Ok(())
}

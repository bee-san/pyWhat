//! The module `pywhat._pywhat`: pyWhat's Python API, on the pywhat crate.
//!
//! The Python package `pywhat` is this module: its modules (`pywhat.identifier`,
//! `pywhat.filter`, `pywhat.processors`, ...) re-export what is defined here, so that
//! `from pywhat import Identifier` and the other imports of pyWhat 5 keep working. The
//! identification, the filters, the processors, the sorting and the `pywhat`/`what`
//! commands are the crate's; this module converts its matches to and from the dicts of the
//! API, and runs processors, sort keys and progress callbacks written in Python.

mod convert;
mod filter;
mod identifier;
mod processors;
mod ranking;

use pyo3::prelude::*;
use pyo3::types::{PyCFunction, PyDict, PyList, PySet, PyTuple};
use std::ffi::{CString, OsString};

/// Every regex as a dict, in the order they are searched for (the highest rarity first).
#[pyfunction]
fn load_regexes(py: Python<'_>) -> PyResult<Bound<'_, PyList>> {
    let regexes = pywhat::regexes()
        .iter()
        .map(|entry| convert::regex_dict(py, entry))
        .collect::<PyResult<Vec<_>>>()?;
    PyList::new(py, regexes)
}

/// The tags of the regexes: `AvailableTags().get_tags()`.
#[pyclass(module = "pywhat.helper", name = "AvailableTags")]
struct AvailableTags {
    #[pyo3(get)]
    tags: Py<PySet>,
}

#[pymethods]
impl AvailableTags {
    #[new]
    fn py_new(py: Python<'_>) -> PyResult<Self> {
        Ok(AvailableTags {
            tags: PySet::new(py, pywhat::tags())?.unbind(),
        })
    }

    fn get_tags(&self, py: Python<'_>) -> Py<PySet> {
        self.tags.clone_ref(py)
    }
}

/// The version of the package for Python (PEP 440): the version of the crate, with
/// `6.0.0-alpha.1` written `6.0.0a1`, as maturin writes it.
fn python_version(version: &str) -> String {
    let Some((release, pre)) = version.split_once('-') else {
        return version.to_string();
    };
    let (kind, number) = pre.split_once('.').unwrap_or((pre, "0"));
    let kind = match kind {
        "alpha" => "a",
        "beta" => "b",
        other => other,
    };
    format!("{release}{kind}{number}")
}

/// Runs the `pywhat`/`what` command with `argv` (the program name, then the arguments),
/// reading the process's stdin and printing to its stdout and stderr, and returns its exit
/// code. `--interactive` runs the crate's interactive mode, which reads its commands from
/// stdin. Releases the GIL while it runs.
#[pyfunction]
fn cli_main(py: Python<'_>, argv: Vec<OsString>) -> i32 {
    py.detach(|| pywhat::cli::main_python(argv))
}

/// The `pywhat` and `what` commands: runs the command with `args` (`sys.argv[1:]` by
/// default) and returns its exit code. `prog_name` is the name in the help, the file name of
/// `sys.argv[0]` by default. Ctrl-C stops the command at once.
#[pyfunction]
#[pyo3(signature = (args = None, prog_name = None))]
fn main(py: Python<'_>, args: Option<Vec<OsString>>, prog_name: Option<OsString>) -> PyResult<i32> {
    let sys_argv: Vec<OsString> = py.import("sys")?.getattr("argv")?.extract()?;
    let args = args.unwrap_or_else(|| sys_argv.iter().skip(1).cloned().collect());
    let program = prog_name
        .or_else(|| sys_argv.first().cloned())
        .unwrap_or_else(|| "pywhat".into());
    let argv: Vec<OsString> = std::iter::once(program).chain(args).collect();
    // Python only handles Ctrl-C once the command returns: let it stop the process, as it
    // stops the `what` binary (signal.signal() only works in the main thread). Interactive
    // mode handles Ctrl-C itself, to cancel a command.
    let signal = py.import("signal")?;
    let sigint = signal.getattr("SIGINT")?;
    let previous = signal
        .call_method1("signal", (&sigint, signal.getattr("SIG_DFL")?))
        .ok();
    let code = cli_main(py, argv);
    if let Some(previous) = previous {
        signal.call_method1("signal", (&sigint, previous))?;
    }
    Ok(code)
}

/// `pywhat.validators`: the checksums that matches of some regexes must pass, by the name a
/// regex gives in its "Validator" (`VALIDATORS`), and as functions (`luhn`, ...).
fn add_validators(module: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = module.py();
    let validators = PyDict::new(py);
    for (name, function) in pywhat::validators::validators() {
        let function_name = name.replace('-', "_");
        // One name per validator, kept for the life of the process
        let c_name: &'static std::ffi::CStr = Box::leak(
            CString::new(function_name.clone())
                .expect("validator names have no NUL")
                .into_boxed_c_str(),
        );
        let validator = PyCFunction::new_closure(
            py,
            Some(c_name),
            Some(c"Whether the text passes the checksum."),
            move |args: &Bound<'_, PyTuple>,
                  _kwargs: Option<&Bound<'_, PyDict>>|
                  -> PyResult<bool> {
                let text: String = args.get_item(0)?.extract()?;
                Ok(function(&text))
            },
        )?;
        validators.set_item(name, &validator)?;
        module.add(function_name.as_str(), validator)?;
    }
    module.add("VALIDATORS", validators)
}

#[pymodule]
fn _pywhat(module: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = module.py();
    module.add("__version__", python_version(env!("CARGO_PKG_VERSION")))?;
    filter::register(module)?;
    processors::register(module)?;
    ranking::register(module)?;
    identifier::register(module)?;
    module.add_class::<AvailableTags>()?;
    module.add_function(wrap_pyfunction!(load_regexes, module)?)?;
    module.add_function(wrap_pyfunction!(cli_main, module)?)?;
    module.add_function(wrap_pyfunction!(main, module)?)?;
    module.add("tags", PySet::new(py, pywhat::tags())?)?;
    add_validators(module)?;
    Ok(())
}

//! `Filter`, `Distribution` and `CaseInsensitiveSet`, on the crate's [`pywhat::Filter`].

use crate::convert::regex_dict;
use pyo3::basic::CompareOp;
use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyKeyError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet, PyString, PyTuple};

create_exception!(
    pywhat.helper,
    InvalidTag,
    PyException,
    "A filter contains tags or names that no regex has."
);

/// The keys of a filter, in their order.
const KEYS: [&str; 4] = ["Tags", "ExcludeTags", "MinRarity", "MaxRarity"];

/// A set of strings that compares case-insensitively (its strings are in lower case).
#[pyclass(
    module = "pywhat.helper",
    name = "CaseInsensitiveSet",
    skip_from_py_object
)]
#[derive(Clone, Default)]
pub struct CaseInsensitiveSet {
    items: Vec<String>,
}

impl CaseInsensitiveSet {
    fn new<I: IntoIterator<Item = S>, S: AsRef<str>>(values: I) -> CaseInsensitiveSet {
        let mut items: Vec<String> = values
            .into_iter()
            .map(|value| value.as_ref().to_lowercase())
            .collect();
        items.sort();
        items.dedup();
        CaseInsensitiveSet { items }
    }

    fn has(&self, value: &Bound<'_, PyAny>) -> bool {
        match value.cast::<PyString>() {
            Ok(text) => text
                .to_cow()
                .map(|text| self.items.binary_search(&text.to_lowercase()).is_ok())
                .unwrap_or(false),
            Err(_) => false,
        }
    }

    /// The strings of an iterable.
    fn strings(values: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
        values
            .try_iter()?
            .map(|value| value?.extract::<String>())
            .collect()
    }
}

#[pymethods]
impl CaseInsensitiveSet {
    #[new]
    #[pyo3(signature = (iterable = None))]
    fn py_new(iterable: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        Ok(match iterable {
            Some(values) if !values.is_none() => CaseInsensitiveSet::new(Self::strings(values)?),
            _ => CaseInsensitiveSet::default(),
        })
    }

    fn __contains__(&self, value: &Bound<'_, PyAny>) -> bool {
        self.has(value)
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(PyList::new(py, &self.items)?.try_iter()?.into_any())
    }

    fn __len__(&self) -> usize {
        self.items.len()
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        Ok(PySet::new(py, &self.items)?.repr()?.to_string())
    }

    fn issubset(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        for item in &self.items {
            if !other.contains(item)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn isdisjoint(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        for value in other.try_iter()? {
            if self.has(&value?) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn __or__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        let mut items = self.items.clone();
        items.extend(Self::strings(other)?);
        Ok(CaseInsensitiveSet::new(items))
    }

    fn __and__(&self, other: &Bound<'_, PyAny>) -> PyResult<Self> {
        let other = CaseInsensitiveSet::new(Self::strings(other)?);
        Ok(CaseInsensitiveSet {
            items: self
                .items
                .iter()
                .filter(|item| other.items.binary_search(item).is_ok())
                .cloned()
                .collect(),
        })
    }

    fn __richcmp__(
        &self,
        other: &Bound<'_, PyAny>,
        op: CompareOp,
        py: Python<'_>,
    ) -> PyResult<Py<PyAny>> {
        let set_abc = py.import("collections.abc")?.getattr("Set")?;
        if !other.is_instance(&set_abc)? {
            return Ok(py.NotImplemented());
        }
        let other_items = CaseInsensitiveSet::new(Self::strings(other)?);
        let equal = other_items.items == self.items && other.len()? == self.items.len();
        Ok(match op {
            CompareOp::Eq => equal.into_pyobject(py)?.to_owned().into_any().unbind(),
            CompareOp::Ne => (!equal).into_pyobject(py)?.to_owned().into_any().unbind(),
            _ => py.NotImplemented(),
        })
    }
}

/// What selects regexes: tags and names to include and exclude, and a rarity range.
#[pyclass(
    subclass,
    module = "pywhat.filter",
    name = "Filter",
    skip_from_py_object
)]
#[derive(Clone)]
pub struct Filter {
    pub inner: pywhat::Filter,
}

/// A rarity as Python gets it: 0 and 1 as `int`, like the defaults of pyWhat 5's filters
/// (`{"MinRarity": 0.1, "MaxRarity": 1}`), others as `float`.
fn rarity(py: Python<'_>, value: f64) -> PyResult<Bound<'_, PyAny>> {
    if value == 0.0 || value == 1.0 {
        Ok((value as i64).into_pyobject(py)?.into_any())
    } else {
        Ok(value.into_pyobject(py)?.into_any())
    }
}

/// `value` as a list of tags and names: `None` is no tags, as in pyWhat 5.
fn labels(value: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    if value.is_none() {
        return Ok(Vec::new());
    }
    CaseInsensitiveSet::strings(value)
}

impl Filter {
    /// The crate's filter of a `Filter` or of a filter dict (`{"Tags": [...], ...}`), the
    /// default filter for `None`.
    pub fn from_python(value: Option<&Bound<'_, PyAny>>) -> PyResult<pywhat::Filter> {
        let Some(value) = value.filter(|value| !value.is_none()) else {
            return Ok(pywhat::Filter::default());
        };
        if let Ok(filter) = value.cast::<Filter>() {
            return Ok(filter.borrow().inner.clone());
        }
        let get = |key: &str| -> PyResult<Option<Bound<'_, PyAny>>> {
            if value.contains(key)? {
                Ok(Some(value.get_item(key)?))
            } else {
                Ok(None)
            }
        };
        let tags = get("Tags")?.map(|tags| labels(&tags)).transpose()?;
        let exclude_tags = match get("ExcludeTags")? {
            Some(tags) => labels(&tags)?,
            None => Vec::new(),
        };
        let min_rarity = match get("MinRarity")? {
            Some(rarity) => rarity.extract()?,
            None => 0.1,
        };
        let max_rarity = match get("MaxRarity")? {
            Some(rarity) => rarity.extract()?,
            None => 1.0,
        };
        pywhat::Filter::new(tags.as_deref(), &exclude_tags, min_rarity, max_rarity)
            .map_err(|error| InvalidTag::new_err(error.to_string()))
    }

    fn value<'py>(&self, py: Python<'py>, key: &str) -> PyResult<Bound<'py, PyAny>> {
        Ok(match key {
            "Tags" => {
                let tags = match self.inner.included_tags() {
                    Some(tags) => CaseInsensitiveSet::new(tags),
                    None => CaseInsensitiveSet::new(pywhat::tags()),
                };
                Bound::new(py, tags)?.into_any()
            }
            "ExcludeTags" => {
                Bound::new(py, CaseInsensitiveSet::new(self.inner.excluded_tags()))?.into_any()
            }
            "MinRarity" => rarity(py, self.inner.min_rarity())?,
            "MaxRarity" => rarity(py, self.inner.max_rarity())?,
            _ => return Err(PyKeyError::new_err(key.to_string())),
        })
    }

    /// The filter as a filter dict.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let dict = PyDict::new(py);
        for key in KEYS {
            dict.set_item(key, self.value(py, key)?)?;
        }
        Ok(dict)
    }

    /// `type(slf)(filter)`, for `&` and `|`: a `Distribution` for distributions.
    fn combine<'py>(
        slf: &Bound<'py, Self>,
        other: &Bound<'py, PyAny>,
        and: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = slf.py();
        if !slf.get_type().is(other.get_type()) {
            return Ok(py.NotImplemented().into_bound(py));
        }
        let other = other.cast::<Filter>()?.borrow().inner.clone();
        let own = slf.borrow().inner.clone();
        let combined = if and { own.and(&other) } else { own.or(&other) };
        let dict = PyDict::new(py);
        if let Some(tags) = combined.included_tags() {
            dict.set_item("Tags", PyList::new(py, tags)?)?;
        }
        dict.set_item("ExcludeTags", PyList::new(py, combined.excluded_tags())?)?;
        dict.set_item("MinRarity", combined.min_rarity())?;
        dict.set_item("MaxRarity", combined.max_rarity())?;
        slf.get_type().call1((dict,))
    }
}

/// Whether a regex dict is in a filter.
pub fn contains_regex(filter: &pywhat::Filter, regex: &Bound<'_, PyAny>) -> PyResult<bool> {
    let rarity: f64 = regex.get_item("Rarity")?.extract()?;
    let tags = CaseInsensitiveSet::strings(&regex.get_item("Tags")?)?;
    let mut names: Vec<String> = Vec::new();
    if regex.contains("Name")? {
        names.push(regex.get_item("Name")?.extract()?);
    }
    let alternative =
        regex.call_method1("get", ("Alternative Names", PyTuple::empty(regex.py())))?;
    names.extend(CaseInsensitiveSet::strings(&alternative)?);
    let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    Ok(filter.contains_labels(rarity, &tags, &names))
}

#[pymethods]
impl Filter {
    #[new]
    #[pyo3(signature = (filters_dict = None))]
    fn py_new(filters_dict: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        Ok(Filter {
            inner: Filter::from_python(filters_dict)?,
        })
    }

    /// The filter as a dict: `{"Tags": ..., "ExcludeTags": ..., "MinRarity": ...,
    /// "MaxRarity": ...}`.
    fn get_filter<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        self.to_dict(py)
    }

    /// The filter as a dict, the attribute that pyWhat 5's `Filter` kept it in.
    #[getter]
    fn _dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        self.to_dict(py)
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        let name = slf.get_type().name()?;
        let dict = slf.borrow().to_dict(slf.py())?;
        Ok(format!("{name}({})", dict.repr()?))
    }

    fn __and__<'py>(
        slf: &Bound<'py, Self>,
        other: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Filter::combine(slf, other, true)
    }

    fn __or__<'py>(
        slf: &Bound<'py, Self>,
        other: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        Filter::combine(slf, other, false)
    }

    fn __getitem__<'py>(&self, py: Python<'py>, key: &str) -> PyResult<Bound<'py, PyAny>> {
        self.value(py, key)
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(PyList::new(py, KEYS)?.try_iter()?.into_any())
    }

    fn __len__(&self) -> usize {
        KEYS.len()
    }

    /// Whether a regex dict (an item of `load_regexes()`, or the `"Regex Pattern"` of a
    /// match) is in the filter.
    fn __contains__(&self, regex: &Bound<'_, PyAny>) -> PyResult<bool> {
        contains_regex(&self.inner, regex)
    }

    fn keys<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.to_dict(py)?.call_method0("keys")
    }

    fn values<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.to_dict(py)?.call_method0("values")
    }

    fn items<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.to_dict(py)?.call_method0("items")
    }

    #[pyo3(signature = (key, default = None))]
    fn get<'py>(
        &self,
        py: Python<'py>,
        key: &str,
        default: Option<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match self.value(py, key) {
            Ok(value) => Ok(value),
            Err(error) if error.is_instance_of::<PyKeyError>(py) => {
                Ok(default.unwrap_or_else(|| py.None().into_bound(py)))
            }
            Err(error) => Err(error),
        }
    }

    #[pyo3(signature = (key, default = None))]
    fn setdefault<'py>(
        &self,
        py: Python<'py>,
        key: &str,
        default: Option<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.get(py, key, default)
    }

    fn __richcmp__(
        slf: &Bound<'_, Self>,
        other: &Bound<'_, PyAny>,
        op: CompareOp,
    ) -> PyResult<Py<PyAny>> {
        let py = slf.py();
        let mapping = py.import("collections.abc")?.getattr("Mapping")?;
        if !matches!(op, CompareOp::Eq | CompareOp::Ne) || !other.is_instance(&mapping)? {
            return Ok(py.NotImplemented());
        }
        let own = slf.borrow().to_dict(py)?;
        let other = PyDict::from_sequence(&other.call_method0("items")?)?;
        let equal = own.eq(other)?;
        let result = if matches!(op, CompareOp::Eq) {
            equal
        } else {
            !equal
        };
        Ok(result.into_pyobject(py)?.to_owned().into_any().unbind())
    }
}

/// A filter with the regexes in it.
#[pyclass(extends = Filter, subclass, module = "pywhat.filter", name = "Distribution")]
pub struct Distribution;

#[pymethods]
impl Distribution {
    #[new]
    #[pyo3(signature = (filter = None))]
    fn py_new(filter: Option<&Bound<'_, PyAny>>) -> PyResult<PyClassInitializer<Self>> {
        let filter = Filter {
            inner: Filter::from_python(filter)?,
        };
        Ok(PyClassInitializer::from(filter).add_subclass(Distribution))
    }

    /// The regexes in the distribution, as dicts, in the order they are searched for.
    fn get_regexes<'py>(slf: PyRef<'py, Self>, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let filter = &slf.as_super().inner;
        let regexes = filter
            .regexes()
            .into_iter()
            .map(|entry| regex_dict(py, entry))
            .collect::<PyResult<Vec<_>>>()?;
        PyList::new(py, regexes)
    }
}

/// The filter of a `Filter` (or `Distribution`), or of a filter dict.
pub fn filter_of(value: &Bound<'_, PyAny>) -> PyResult<pywhat::Filter> {
    Filter::from_python(Some(value))
}

/// Registers the classes as a Mapping and a Set, like their Python predecessors.
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = module.py();
    module.add_class::<CaseInsensitiveSet>()?;
    module.add_class::<Filter>()?;
    module.add_class::<Distribution>()?;
    module.add("InvalidTag", py.get_type::<InvalidTag>())?;
    let abc = py.import("collections.abc")?;
    abc.getattr("Set")?
        .call_method1("register", (py.get_type::<CaseInsensitiveSet>(),))?;
    abc.getattr("Mapping")?
        .call_method1("register", (py.get_type::<Filter>(),))?;
    Ok(())
}

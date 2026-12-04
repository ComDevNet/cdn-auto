//! Python bindings for `scripts/data/process/lib/`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

#![allow(clippy::too_many_arguments)]
// Without the module (a front door links the crate as a plain library) nothing calls these.
#![cfg_attr(not(feature = "python-module"), allow(dead_code, unused_imports))]

use pyo3::prelude::*;

pub mod js;
pub mod port;
pub mod pyconv;
pub mod pynum;

#[allow(unused_imports)]
use pynum::Num;

fn error(message: String) -> PyErr {
    use pyo3::exceptions as e;
    const ORIGINAL_PACKAGES: &[&str] = &[
        "castle_parse",
        "dhub_parse",
        "log_parse",
        "logv2_parse",
        "logv6_parse",
        "modulegaze_parse",
    ];
    /// The subclass that prints the message, made once per original class and kept, so every raise
    /// of the class gives the same type. It pickles through `_unpickled_error`, since pickle looks the
    /// name up and finds the original.
    fn printing<'py>(
        py: Python<'py>,
        class: &Bound<'py, pyo3::types::PyType>,
        base_str: &Bound<'py, PyAny>,
    ) -> Option<Bound<'py, pyo3::types::PyType>> {
        static MADE: pyo3::sync::PyOnceLock<Py<pyo3::types::PyDict>> =
            pyo3::sync::PyOnceLock::new();
        let made = MADE
            .get_or_init(py, || pyo3::types::PyDict::new(py).unbind())
            .bind(py);
        if let Ok(Some(found)) = made.get_item(class) {
            return found.cast_into().ok();
        }
        let attrs = pyo3::types::PyDict::new(py);
        attrs.set_item("__str__", base_str).ok()?;
        for key in ["__module__", "__qualname__", "__doc__"] {
            attrs.set_item(key, class.getattr(key).ok()?).ok()?;
        }
        static REDUCE: pyo3::sync::PyOnceLock<Option<Py<PyAny>>> = pyo3::sync::PyOnceLock::new();
        let reduce = REDUCE.get_or_init(py, || {
            let rebuild = NATIVE.get(py)?.bind(py).getattr("_unpickled_error").ok()?;
            let globals = pyo3::types::PyDict::new(py);
            py.run(
                cr"
def make(rebuild):
    def __reduce__(self):
        kind = f'{type(self).__module__}.{type(self).__name__}'
        state = getattr(self, '__dict__', None)
        return (rebuild, (kind, str(self)), state) if state else (rebuild, (kind, str(self)))
    return __reduce__
",
                Some(&globals),
                None,
            )
            .ok()?;
            Some(
                globals
                    .get_item("make")
                    .ok()??
                    .call1((rebuild,))
                    .ok()?
                    .unbind(),
            )
        });
        if let Some(reduce) = reduce {
            attrs.set_item("__reduce__", reduce.bind(py)).ok()?;
        }
        let built = py
            .import("builtins")
            .ok()?
            .getattr("type")
            .ok()?
            .call1((class.name().ok()?, (class,), attrs))
            .ok()?;
        let kept = made
            .call_method1("setdefault", (class, &built))
            .unwrap_or(built);
        kept.cast_into().ok()
    }
    /// The class made without running its `__init__`, for a constructor that takes other arguments
    /// than the message (or none): `__new__` keeps the message as the exception's `args`. A class
    /// whose own `__str__` reads what its `__init__` would have set is raised through a subclass of
    /// the same name and module that prints the message, so `except` on the class still catches it.
    fn without_init<'py>(
        py: Python<'py>,
        class: &Bound<'py, pyo3::types::PyType>,
        text: &str,
    ) -> Option<Bound<'py, PyAny>> {
        let builtins = py.import("builtins").ok()?;
        let base_str = builtins
            .getattr("BaseException")
            .ok()?
            .getattr("__str__")
            .ok()?;
        let target = if class.getattr("__str__").ok()?.is(&base_str) {
            class.clone()
        } else {
            printing(py, class, &base_str)?
        };
        let value = target.call_method1("__new__", (&target, text)).ok()?;
        // A `__new__` of the class's own may hand back another object: leave that one alone.
        if !value.is_instance(class).ok()? {
            return None;
        }
        // It may also drop its arguments: the message goes in `args` either way, through
        // `BaseException.args` itself, since the class may override `__setattr__`.
        builtins
            .getattr("BaseException")
            .ok()?
            .getattr("args")
            .ok()?
            .call_method1("__set__", (&value, (text,)))
            .ok()?;
        Some(value)
    }
    /// `Err("Kind: text")` for a `Kind` the match below does not know: a built-in exception's name or
    /// `package.module.Class`, called with the text, or made without its `__init__` when that takes
    /// other arguments. None when it names no `Exception` subclass or no instance can be made.
    fn named_error(kind: &str, text: &str) -> Option<PyErr> {
        Python::attach(|py| {
            // Each dotted part must be a Python identifier, by Python's own rules (`str.isidentifier`).
            let identifier = |part: &str| {
                pyo3::types::PyString::new(py, part)
                    .call_method0("isidentifier")
                    .and_then(|ok| ok.extract::<bool>())
                    .unwrap_or(false)
            };
            if !kind.split('.').all(identifier) {
                return None;
            }
            let (module, name) = kind.rsplit_once('.').unwrap_or(("builtins", kind));
            let target_mod = if module == "builtins" {
                py.import("builtins").ok()?.into_any()
            } else {
                let sys_modules = py.import("sys").ok()?.getattr("modules").ok()?;
                let top = module.split('.').next().unwrap_or(module);
                match sys_modules.get_item(module) {
                    Ok(loaded) => loaded,
                    Err(_) if ORIGINAL_PACKAGES.contains(&top) => {
                        py.import(module).ok()?.into_any()
                    }
                    Err(_) => return None,
                }
            };
            let class = target_mod.getattr(name).ok()?;
            let class = class.cast_into::<pyo3::types::PyType>().ok()?;
            if !class
                .is_subclass_of::<pyo3::exceptions::PyException>()
                .ok()?
            {
                return None;
            }
            let value = match class.call1((text,)) {
                Ok(value) if value.is_instance(&class).ok()? => value,
                _ => without_init(py, &class, text)?,
            };
            Some(PyErr::from_value(value))
        })
    }
    let (kind, text) = message.split_once(": ").unwrap_or(("", message.as_str()));
    let text = text.to_string();
    match kind {
        "TypeError" => e::PyTypeError::new_err(text),
        "KeyError" => e::PyKeyError::new_err(text),
        "IndexError" => e::PyIndexError::new_err(text),
        "OverflowError" => e::PyOverflowError::new_err(text),
        "ZeroDivisionError" => e::PyZeroDivisionError::new_err(text),
        "AttributeError" => e::PyAttributeError::new_err(text),
        "RuntimeError" => e::PyRuntimeError::new_err(text),
        "NotImplementedError" => e::PyNotImplementedError::new_err(text),
        "LookupError" => e::PyLookupError::new_err(text),
        "ArithmeticError" => e::PyArithmeticError::new_err(text),
        "UnicodeError" => e::PyUnicodeError::new_err(text),
        "ValueError" => e::PyValueError::new_err(text),
        _ => named_error(kind, &text).unwrap_or_else(|| e::PyValueError::new_err(message)),
    }
}

/// The native module, kept so `error()` can name `_unpickled_error` for pickle.
static NATIVE: pyo3::sync::PyOnceLock<Py<PyModule>> = pyo3::sync::PyOnceLock::new();

/// What unpickling (or copying) an error of an original class calls: the error `error()` raises
/// for `kind: text`.
#[pyfunction]
#[pyo3(name = "_unpickled_error")]
fn unpickled_error(py: Python<'_>, kind: &str, text: &str) -> Py<PyAny> {
    error(format!("{kind}: {text}"))
        .value(py)
        .clone()
        .into_any()
        .unbind()
}

mod py_str {
    use pyo3::prelude::*;
    use pyo3::types::PyString;

    fn lone(obj: &Bound<'_, PyAny>) -> bool {
        obj.is_instance_of::<PyString>() && obj.extract::<String>().is_err()
    }

    fn refused(name: &str) -> PyErr {
        pyo3::exceptions::PyTypeError::new_err(format!(
            "argument '{name}': str holds a lone surrogate, which a Rust String cannot hold"
        ))
    }

    #[allow(dead_code)]
    fn one(obj: &Bound<'_, PyAny>, name: &str) -> PyResult<String> {
        obj.extract::<String>()
            .map_err(|e| if lone(obj) { refused(name) } else { e })
    }

    #[allow(dead_code)]
    fn optional(obj: &Bound<'_, PyAny>, name: &str) -> PyResult<Option<String>> {
        if obj.is_none() {
            Ok(None)
        } else {
            one(obj, name).map(Some)
        }
    }

    #[allow(dead_code)]
    fn list(obj: &Bound<'_, PyAny>, name: &str) -> PyResult<Vec<String>> {
        obj.extract::<Vec<String>>().map_err(|e| {
            let holds_lone = !obj.is_instance_of::<PyString>()
                && obj
                    .try_iter()
                    .is_ok_and(|items| items.flatten().any(|x| lone(&x)));
            if holds_lone { refused(name) } else { e }
        })
    }

    pub fn list_lines(obj: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
        list(obj, "lines")
    }
}

fn parse_castle_lines_inner(lines: Vec<String>) -> Result<Vec<Vec<serde_json::Value>>, String> {
    let out = port::parse_castle_lines(lines)?;
    Ok(out)
}

/// `parse_castle_lines`.
#[pyfunction]
#[pyo3(name = "parse_castle_lines", signature = (lines))]
fn parse_castle_lines(
    py: Python<'_>,
    #[pyo3(from_py_with = crate::py_str::list_lines)] lines: Vec<String>,
) -> PyResult<Py<PyAny>> {
    parse_castle_lines_inner(lines)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn parse_dhub_lines_inner(lines: Vec<String>) -> Result<Vec<Vec<serde_json::Value>>, String> {
    let out = port::parse_dhub_lines(lines)?;
    Ok(out)
}

/// `parse_dhub_lines`.
#[pyfunction]
#[pyo3(name = "parse_dhub_lines", signature = (lines))]
fn parse_dhub_lines(
    py: Python<'_>,
    #[pyo3(from_py_with = crate::py_str::list_lines)] lines: Vec<String>,
) -> PyResult<Py<PyAny>> {
    parse_dhub_lines_inner(lines)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn parse_access_log_lines_inner(lines: Vec<String>) -> Result<Vec<Vec<serde_json::Value>>, String> {
    let out = port::parse_access_log_lines(lines)?;
    Ok(out)
}

/// `parse_access_log_lines`.
#[pyfunction]
#[pyo3(name = "parse_access_log_lines", signature = (lines))]
fn parse_access_log_lines(
    py: Python<'_>,
    #[pyo3(from_py_with = crate::py_str::list_lines)] lines: Vec<String>,
) -> PyResult<Py<PyAny>> {
    parse_access_log_lines_inner(lines)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn parse_logv2_lines_inner(lines: Vec<String>) -> Result<Vec<Vec<serde_json::Value>>, String> {
    let out = port::parse_logv2_lines(lines)?;
    Ok(out)
}

/// `parse_logv2_lines`.
#[pyfunction]
#[pyo3(name = "parse_logv2_lines", signature = (lines))]
fn parse_logv2_lines(
    py: Python<'_>,
    #[pyo3(from_py_with = crate::py_str::list_lines)] lines: Vec<String>,
) -> PyResult<Py<PyAny>> {
    parse_logv2_lines_inner(lines)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn parse_logv6_lines_inner(lines: Vec<String>) -> Result<Vec<Vec<serde_json::Value>>, String> {
    let out = port::parse_logv6_lines(lines)?;
    Ok(out)
}

/// `parse_logv6_lines`.
#[pyfunction]
#[pyo3(name = "parse_logv6_lines", signature = (lines))]
fn parse_logv6_lines(
    py: Python<'_>,
    #[pyo3(from_py_with = crate::py_str::list_lines)] lines: Vec<String>,
) -> PyResult<Py<PyAny>> {
    parse_logv6_lines_inner(lines)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

fn parse_session_lines_inner(
    lines: Vec<String>,
    module_index: Option<Bound<'_, PyAny>>,
) -> Result<Vec<Vec<serde_json::Value>>, String> {
    let module_index: Option<serde_json::Value> = match &module_index {
        None => None,
        Some(v) => Some(crate::pyconv::FromPy::from_py(v)?),
    };
    let out = port::parse_session_lines(lines, module_index)?;
    Ok(out)
}

/// `parse_session_lines`.
#[pyfunction]
#[pyo3(name = "parse_session_lines", signature = (lines, module_index=None))]
fn parse_session_lines(
    py: Python<'_>,
    #[pyo3(from_py_with = crate::py_str::list_lines)] lines: Vec<String>,
    module_index: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    parse_session_lines_inner(lines, module_index)
        .map_err(error)
        .and_then(|v| crate::pyconv::ToPy::into_py(v, py))
}

#[cfg(feature = "python-module")]
#[pymodule]
#[pyo3(name = "_native")]
fn native_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let _ = crate::NATIVE.set(m.py(), m.clone().unbind());
    m.add_function(wrap_pyfunction!(crate::unpickled_error, m)?)?;
    m.add_function(wrap_pyfunction!(crate::parse_castle_lines, m)?)?;
    m.add_function(wrap_pyfunction!(crate::parse_dhub_lines, m)?)?;
    m.add_function(wrap_pyfunction!(crate::parse_access_log_lines, m)?)?;
    m.add_function(wrap_pyfunction!(crate::parse_logv2_lines, m)?)?;
    m.add_function(wrap_pyfunction!(crate::parse_logv6_lines, m)?)?;
    m.add_function(wrap_pyfunction!(crate::parse_session_lines, m)?)?;
    Ok(())
}

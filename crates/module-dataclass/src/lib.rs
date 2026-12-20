//! Pydantic dataclass codec for generated module declarations.
//! Dataclasses lack BaseModel's fields-set tracker. Record omissions on
//! the model at decode time with Pydantic's own missing-value sentinel.
use ix_trace_rs::implements;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList};

#[implements("FR-155-AC-6")]
fn mark_absent(
    decoded: &Bound<'_, PyAny>,
    wire: &Bound<'_, PyAny>,
    missing: &Bound<'_, PyAny>,
) -> PyResult<()> {
    if let Ok(items) = wire.cast::<PyList>() {
        for (index, item) in items.iter().enumerate() {
            mark_absent(&decoded.get_item(index)?, &item, missing)?;
        }
    } else if let Ok(members) = wire.cast::<PyDict>() {
        if let Ok(dict) = decoded.cast::<PyDict>() {
            for (name, value) in members.iter() {
                mark_absent(&dict.as_any().get_item(name)?, &value, missing)?;
            }
        } else if decoded.hasattr("__pydantic_fields__")? {
            let fields = decoded.getattr("__pydantic_fields__")?;
            for (name, field) in fields.cast::<PyDict>()?.iter() {
                let alias = field.getattr("alias")?;
                let member = if alias.is_none() { &name } else { &alias };
                if let Some(value) = members.get_item(member)? {
                    mark_absent(
                        &decoded.getattr(name.cast::<pyo3::types::PyString>()?)?,
                        &value,
                        missing,
                    )?;
                } else {
                    decoded.setattr(name.cast::<pyo3::types::PyString>()?, missing)?;
                }
            }
        }
    }
    Ok(())
}

/// Validate a JSON document and return its generated dataclass instance.
#[pyfunction]
#[implements("FR-155-AC-6")]
pub fn decode<'py>(model: &Bound<'py, PyAny>, document: &str) -> PyResult<Bound<'py, PyAny>> {
    let py = model.py();
    let core = py.import("pydantic_core")?;
    let decoded = model
        .getattr("__pydantic_validator__")?
        .call_method1("validate_json", (document,))?;
    let wire = core.call_method1("from_json", (document,))?;
    mark_absent(&decoded, &wire, &core.getattr("MISSING")?)?;
    Ok(decoded)
}

/// Construct a generated module dataclass and retain the caller's field presence.
#[pyfunction]
#[implements("FR-183-AC-2")]
pub fn construct<'py>(
    model: &Bound<'py, PyAny>,
    members: &Bound<'py, PyDict>,
) -> PyResult<Bound<'py, PyAny>> {
    let record = model.call((), Some(members))?;
    let missing = model.py().import("pydantic_core")?.getattr("MISSING")?;
    mark_absent(&record, members.as_any(), &missing)?;
    Ok(record)
}

/// Serialize current model values. Pydantic omits MISSING at every depth.
#[pyfunction]
#[implements("FR-155-AC-6")]
pub fn encode<'py>(record: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyBytes>> {
    let options = PyDict::new(record.py());
    options.set_item("by_alias", true)?;
    record
        .getattr("__pydantic_serializer__")?
        .call_method("to_json", (record,), Some(&options))?
        .cast_into::<PyBytes>()
        .map_err(Into::into)
}

#[pymodule]
#[implements("FR-155-AC-6")]
fn module_dataclass(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(decode, module)?)?;
    module.add_function(wrap_pyfunction!(construct, module)?)?;
    module.add_function(wrap_pyfunction!(encode, module)?)?;
    Ok(())
}

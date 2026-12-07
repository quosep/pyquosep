use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use quosep_qexperiment::Experiment as QExperiment;
use serde::Serialize;
use serde_json::Value;

fn experiment_error(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}

fn to_python<T: Serialize>(py: Python<'_>, value: &T) -> PyResult<Py<PyAny>> {
    let encoded = serde_json::to_string(value).map_err(experiment_error)?;
    Ok(py.import("json")?.call_method1("loads", (encoded,))?.unbind())
}

fn from_python(value: &Bound<'_, PyAny>) -> PyResult<Value> {
    let encoded: String = value.py().import("json")?.call_method1("dumps", (value,))?.extract()?;
    serde_json::from_str(&encoded)
        .map_err(|error| PyValueError::new_err(format!("value is not JSON serializable: {error}")))
}

/// Validated QExperiment SemVer-governed document and analysis facade.
#[pyclass(name = "Experiment")]
pub(crate) struct PyExperiment {
    inner: QExperiment,
}

#[pymethods]
impl PyExperiment {
    /// Construct from the experiment object (not the SemVer-governed document envelope).
    #[new]
    fn new(data: &Bound<'_, PyAny>) -> PyResult<Self> {
        let value = from_python(data)?;
        let inner: QExperiment = serde_json::from_value(value).map_err(experiment_error)?;
        inner.validate().map_err(experiment_error)?;
        Ok(Self { inner })
    }

    #[staticmethod]
    fn from_json(document: &str) -> PyResult<Self> {
        let inner = QExperiment::from_json(document).map_err(experiment_error)?;
        Ok(Self { inner })
    }

    #[staticmethod]
    fn from_qdb_payload(payload: &Bound<'_, PyAny>) -> PyResult<Self> {
        let value = from_python(payload)?;
        let inner = QExperiment::from_qdb_payload(&value).map_err(experiment_error)?;
        Ok(Self { inner })
    }

    fn validate(&self) -> PyResult<()> {
        self.inner.validate().map_err(experiment_error)
    }

    fn to_json(&self) -> PyResult<String> {
        self.inner.to_json().map_err(experiment_error)
    }

    fn to_dict(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        to_python(py, &self.inner)
    }

    fn to_qdb_payload(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let payload = self.inner.to_qdb_payload().map_err(experiment_error)?;
        to_python(py, &payload)
    }

    fn summarize(&self, py: Python<'_>, metric_name: &str, arm_id: &str) -> PyResult<Py<PyAny>> {
        let summary = self.inner.summarize(metric_name, arm_id).map_err(experiment_error)?;
        to_python(py, &summary)
    }

    fn paired_summary(
        &self,
        py: Python<'_>,
        comparison_id: &str,
        treatment_arm_id: &str,
        metric_name: &str,
    ) -> PyResult<Py<PyAny>> {
        let summary = self.inner.paired_summary(comparison_id, treatment_arm_id, metric_name)
            .map_err(experiment_error)?;
        to_python(py, &summary)
    }

    #[getter]
    fn id(&self) -> &str { &self.inner.id }

    #[getter]
    fn qexperiment_version(&self) -> &'static str { quosep_qexperiment::QEXPERIMENT_VERSION }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyExperiment>()?;
    module.add("QDB_RESULT_NAME", quosep_qexperiment::QDB_RESULT_NAME)?;
    module.add("QEXPERIMENT_VERSION", quosep_qexperiment::QEXPERIMENT_VERSION)?;
    Ok(())
}

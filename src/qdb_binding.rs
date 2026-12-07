use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use quosep_qdb::{
    ArtifactIntegrity, Database as QdbDatabase, DatabaseConfig, RunStatus, WalCheckpointMode,
};
use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;
use tokio::runtime::{Builder, Runtime};

fn qdb_error(error: impl std::fmt::Display) -> PyErr {
    PyRuntimeError::new_err(error.to_string())
}

fn json_to_python<T: Serialize>(py: Python<'_>, value: &T) -> PyResult<Py<PyAny>> {
    let encoded = serde_json::to_string(value).map_err(qdb_error)?;
    let json = py.import("json")?;
    Ok(json.call_method1("loads", (encoded,))?.unbind())
}

fn python_to_json(value: &Bound<'_, PyAny>) -> PyResult<Value> {
    let py = value.py();
    let json = py.import("json")?;
    let encoded: String = json.call_method1("dumps", (value,))?.extract()?;
    serde_json::from_str(&encoded)
        .map_err(|error| PyValueError::new_err(format!("value is not JSON serializable: {error}")))
}

fn parse_status(status: &str) -> PyResult<RunStatus> {
    match status {
        "running" => Ok(RunStatus::Running),
        "completed" => Ok(RunStatus::Completed),
        "failed" => Ok(RunStatus::Failed),
        "cancelled" => Ok(RunStatus::Cancelled),
        _ => Err(PyValueError::new_err(
            "status must be 'running', 'completed', 'failed', or 'cancelled'",
        )),
    }
}

fn parse_checkpoint_mode(mode: &str) -> PyResult<WalCheckpointMode> {
    match mode {
        "passive" => Ok(WalCheckpointMode::Passive),
        "full" => Ok(WalCheckpointMode::Full),
        "restart" => Ok(WalCheckpointMode::Restart),
        "truncate" => Ok(WalCheckpointMode::Truncate),
        _ => Err(PyValueError::new_err(
            "mode must be 'passive', 'full', 'restart', or 'truncate'",
        )),
    }
}

/// Synchronous Python facade over QDB's asynchronous Rust SQLite API.
#[pyclass(name = "Database")]
pub(crate) struct PyDatabase {
    database: QdbDatabase,
    runtime: Runtime,
}

#[pymethods]
impl PyDatabase {
    #[new]
    #[pyo3(signature = (path, max_connections=5))]
    fn new(py: Python<'_>, path: PathBuf, max_connections: u32) -> PyResult<Self> {
        if max_connections == 0 {
            return Err(PyValueError::new_err("max_connections must be at least 1"));
        }
        let runtime = Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(qdb_error)?;
        let config = DatabaseConfig::sqlite(path).max_connections(max_connections);
        let database = py
            .detach(|| runtime.block_on(QdbDatabase::connect(config)))
            .map_err(qdb_error)?;
        Ok(Self { database, runtime })
    }

    #[staticmethod]
    fn restore_from_backup(
        py: Python<'_>,
        source: PathBuf,
        destination: PathBuf,
    ) -> PyResult<Self> {
        let runtime = Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(qdb_error)?;
        let database = py
            .detach(|| runtime.block_on(QdbDatabase::restore_from_backup(source, destination)))
            .map_err(qdb_error)?;
        Ok(Self { database, runtime })
    }

    fn close(&self, py: Python<'_>) {
        py.detach(|| self.runtime.block_on(self.database.close()));
    }

    fn create_experiment(
        &self,
        py: Python<'_>,
        name: &str,
        description: Option<&str>,
    ) -> PyResult<Py<PyAny>> {
        let result = py
            .detach(|| self.runtime.block_on(self.database.create_experiment(name, description)))
            .map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn experiment(&self, py: Python<'_>, experiment_id: &str) -> PyResult<Py<PyAny>> {
        let result = py
            .detach(|| self.runtime.block_on(self.database.experiment(experiment_id)))
            .map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    #[pyo3(signature = (limit=100, offset=0))]
    fn experiments(&self, py: Python<'_>, limit: u32, offset: u32) -> PyResult<Py<PyAny>> {
        let result = py
            .detach(|| self.runtime.block_on(self.database.experiments(limit, offset)))
            .map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    #[pyo3(signature = (name_query, limit=100, offset=0))]
    fn search_experiments(
        &self,
        py: Python<'_>,
        name_query: &str,
        limit: u32,
        offset: u32,
    ) -> PyResult<Py<PyAny>> {
        let result = py
            .detach(|| self.runtime.block_on(self.database.search_experiments(name_query, limit, offset)))
            .map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    #[pyo3(signature = (experiment_id, config=None))]
    fn create_run(
        &self,
        py: Python<'_>,
        experiment_id: &str,
        config: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let config = config.map(python_to_json).transpose()?;
        let result = py
            .detach(|| self.runtime.block_on(self.database.create_run(experiment_id, config.as_ref())))
            .map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn run(&self, py: Python<'_>, run_id: &str) -> PyResult<Py<PyAny>> {
        let result = py.detach(|| self.runtime.block_on(self.database.run(run_id))).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    #[pyo3(signature = (experiment_id, limit=100, offset=0, status=None))]
    fn runs(
        &self,
        py: Python<'_>,
        experiment_id: &str,
        limit: u32,
        offset: u32,
        status: Option<&str>,
    ) -> PyResult<Py<PyAny>> {
        let status = status.map(parse_status).transpose()?;
        let result = py.detach(|| {
            self.runtime.block_on(self.database.runs_with_status(experiment_id, status, limit, offset))
        }).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    #[pyo3(signature = (run_id, event_type, payload=None))]
    fn append_event(
        &self,
        py: Python<'_>,
        run_id: &str,
        event_type: &str,
        payload: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let payload = payload.map(python_to_json).transpose()?;
        let result = py.detach(|| {
            self.runtime.block_on(self.database.append_event(run_id, event_type, payload.as_ref()))
        }).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn events(&self, py: Python<'_>, run_id: &str) -> PyResult<Py<PyAny>> {
        let result = py.detach(|| self.runtime.block_on(self.database.events(run_id))).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn store_result(
        &self,
        py: Python<'_>,
        run_id: &str,
        name: &str,
        payload: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let payload = python_to_json(payload)?;
        let result = py.detach(|| {
            self.runtime.block_on(self.database.store_result(run_id, name, &payload))
        }).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn results(&self, py: Python<'_>, run_id: &str) -> PyResult<Py<PyAny>> {
        let result = py.detach(|| self.runtime.block_on(self.database.results(run_id))).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn results_named(&self, py: Python<'_>, run_id: &str, name: &str) -> PyResult<Py<PyAny>> {
        let result = py.detach(|| self.runtime.block_on(self.database.results_named(run_id, name))).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn store_report(
        &self,
        py: Python<'_>,
        run_id: &str,
        schema_id: &str,
        component_version: &str,
        format: &str,
        document: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let document = python_to_json(document)?;
        let result = py.detach(|| {
            self.runtime.block_on(self.database.store_report(
                run_id, schema_id, component_version, format, &document,
            ))
        }).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn reports(&self, py: Python<'_>, run_id: &str) -> PyResult<Py<PyAny>> {
        let result = py.detach(|| self.runtime.block_on(self.database.reports(run_id))).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    #[pyo3(signature = (schema_id=None, format=None, limit=100, offset=0))]
    fn search_reports(
        &self,
        py: Python<'_>,
        schema_id: Option<&str>,
        format: Option<&str>,
        limit: u32,
        offset: u32,
    ) -> PyResult<Py<PyAny>> {
        let result = py.detach(|| {
            self.runtime.block_on(self.database.search_reports(schema_id, format, limit, offset))
        }).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn store_artifact(
        &self,
        py: Python<'_>,
        run_id: &str,
        name: &str,
        media_type: &str,
        data: &Bound<'_, PyBytes>,
    ) -> PyResult<Py<PyAny>> {
        let bytes = data.as_bytes().to_vec();
        let result = py.detach(|| {
            self.runtime.block_on(self.database.store_artifact_with_sha256(
                run_id, name, media_type, &bytes,
            ))
        }).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn artifacts(&self, py: Python<'_>, run_id: &str) -> PyResult<Py<PyAny>> {
        let result = py.detach(|| self.runtime.block_on(self.database.artifacts(run_id))).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    #[pyo3(signature = (name_query=None, media_type=None, limit=100, offset=0))]
    fn search_artifacts(
        &self,
        py: Python<'_>,
        name_query: Option<&str>,
        media_type: Option<&str>,
        limit: u32,
        offset: u32,
    ) -> PyResult<Py<PyAny>> {
        let result = py.detach(|| {
            self.runtime.block_on(self.database.search_artifacts(name_query, media_type, limit, offset))
        }).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn artifact_data(&self, py: Python<'_>, artifact_id: &str) -> PyResult<Py<PyAny>> {
        let result = py.detach(|| self.runtime.block_on(self.database.artifact_data(artifact_id))).map_err(qdb_error)?;
        Ok(PyBytes::new(py, &result).into_any().unbind())
    }

    fn verify_artifact(&self, py: Python<'_>, artifact_id: &str) -> PyResult<Py<PyAny>> {
        let result: ArtifactIntegrity = py.detach(|| {
            self.runtime.block_on(self.database.verify_artifact(artifact_id))
        }).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn complete_run(&self, py: Python<'_>, run_id: &str) -> PyResult<()> {
        py.detach(|| self.runtime.block_on(self.database.complete_run(run_id))).map_err(qdb_error)
    }

    fn fail_run(&self, py: Python<'_>, run_id: &str) -> PyResult<()> {
        py.detach(|| self.runtime.block_on(self.database.fail_run(run_id))).map_err(qdb_error)
    }

    fn cancel_run(&self, py: Python<'_>, run_id: &str) -> PyResult<()> {
        py.detach(|| self.runtime.block_on(self.database.cancel_run(run_id))).map_err(qdb_error)
    }

    fn experiment_snapshot(&self, py: Python<'_>, experiment_id: &str) -> PyResult<Py<PyAny>> {
        let result = py.detach(|| {
            self.runtime.block_on(self.database.experiment_snapshot(experiment_id))
        }).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn export_experiment_json(&self, py: Python<'_>, experiment_id: &str) -> PyResult<String> {
        py.detach(|| {
            self.runtime.block_on(self.database.export_experiment_json(experiment_id))
        }).map_err(qdb_error)
    }

    fn import_experiment_json(&self, py: Python<'_>, document: &str) -> PyResult<Py<PyAny>> {
        let result = py.detach(|| {
            self.runtime.block_on(self.database.import_experiment_json(document))
        }).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn health_check(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let result = py.detach(|| self.runtime.block_on(self.database.health_check())).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    #[pyo3(signature = (mode="passive"))]
    fn checkpoint_wal(&self, py: Python<'_>, mode: &str) -> PyResult<Py<PyAny>> {
        let mode = parse_checkpoint_mode(mode)?;
        let result = py.detach(|| self.runtime.block_on(self.database.checkpoint_wal(mode))).map_err(qdb_error)?;
        json_to_python(py, &result)
    }

    fn backup_to(&self, py: Python<'_>, destination: PathBuf) -> PyResult<()> {
        py.detach(|| self.runtime.block_on(self.database.backup_to(destination))).map_err(qdb_error)
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyDatabase>()?;
    module.add("QDB_VERSION", quosep_qdb::QDB_VERSION)?;
    Ok(())
}

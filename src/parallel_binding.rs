use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use quosep_parallel::{
    CancellationToken, ExecutionJob, JobId, JobOutcome, ParallelExecutor,
};
use quosep_qci::Circuit;
use quosep_qsim::{
    ExecutionMode, ExecutionOutput, ExecutionRequest, ShotOutput, SimulationError,
    SimulationResult, StateVectorBackend, StabilizerBackend,
};
use std::sync::Arc;

use crate::PyCircuit;

#[pyclass(name = "CancellationToken")]
pub(crate) struct PyCancellationToken {
    inner: Arc<CancellationToken>,
}

#[pymethods]
impl PyCancellationToken {
    #[new]
    fn new() -> Self {
        Self { inner: Arc::new(CancellationToken::new()) }
    }

    fn cancel(&self) {
        self.inner.cancel();
    }

    #[getter]
    fn is_cancelled(&self) -> bool {
        self.inner.is_cancelled()
    }
}

#[pyclass(name = "ExecutionJob")]
#[derive(Clone)]
pub(crate) struct PyExecutionJob {
    id: u64,
    circuit: Circuit,
    request: ExecutionRequest,
}

#[pymethods]
impl PyExecutionJob {
    #[new]
    #[pyo3(signature = (id, circuit, mode="trajectory", seed=0, shots=None, output="aggregated_counts"))]
    fn new(
        id: u64,
        circuit: PyRef<'_, PyCircuit>,
        mode: &str,
        seed: u64,
        shots: Option<usize>,
        output: &str,
    ) -> PyResult<Self> {
        let execution_mode = match mode {
            "statevector" => {
                if shots.is_some() || output != "aggregated_counts" {
                    return Err(PyValueError::new_err(
                        "shots and output are only valid when mode='shots'",
                    ));
                }
                ExecutionMode::StateVector
            }
            "trajectory" => {
                if shots.is_some() || output != "aggregated_counts" {
                    return Err(PyValueError::new_err(
                        "shots and output are only valid when mode='shots'",
                    ));
                }
                ExecutionMode::Trajectory
            }
            "shots" => {
                let shots = shots.ok_or_else(|| {
                    PyValueError::new_err("shots is required when mode='shots'")
                })?;
                let output = match output {
                    "detailed" => ShotOutput::Detailed,
                    "aggregated_counts" => ShotOutput::AggregatedCounts,
                    _ => return Err(PyValueError::new_err(
                        "output must be 'detailed' or 'aggregated_counts'",
                    )),
                };
                ExecutionMode::Shots { shots, output }
            }
            _ => return Err(PyValueError::new_err(
                "mode must be 'statevector', 'trajectory', or 'shots'",
            )),
        };
        Ok(Self {
            id,
            circuit: circuit.inner.clone(),
            request: ExecutionRequest::new(execution_mode, seed),
        })
    }

    #[getter]
    fn id(&self) -> u64 { self.id }

    #[getter]
    fn mode(&self) -> &'static str {
        match self.request.mode {
            ExecutionMode::StateVector => "statevector",
            ExecutionMode::Trajectory => "trajectory",
            ExecutionMode::Shots { .. } => "shots",
        }
    }

    #[getter]
    fn seed(&self) -> u64 { self.request.seed }

    #[getter]
    fn shots(&self) -> Option<usize> {
        match self.request.mode {
            ExecutionMode::Shots { shots, .. } => Some(shots),
            _ => None,
        }
    }
}

#[pyclass(name = "JobResult")]
pub(crate) struct PyJobResult {
    id: u64,
    status: String,
    output: Option<Py<PyAny>>,
    error: Option<String>,
}

#[pymethods]
impl PyJobResult {
    #[getter]
    fn id(&self) -> u64 { self.id }

    #[getter]
    fn status(&self) -> &str { &self.status }

    #[getter]
    fn output(&self) -> Option<Py<PyAny>> {
        Python::attach(|py| self.output.as_ref().map(|value| value.clone_ref(py)))
    }

    #[getter]
    fn error(&self) -> Option<&str> { self.error.as_deref() }
}

#[pyclass(name = "ParallelExecutor")]
pub(crate) struct PyParallelExecutor {
    inner: ParallelExecutor,
}

#[pymethods]
impl PyParallelExecutor {
    #[new]
    #[pyo3(signature = (max_parallelism=None))]
    fn new(max_parallelism: Option<usize>) -> PyResult<Self> {
        let inner = match max_parallelism {
            Some(value) => ParallelExecutor::new(value),
            None => ParallelExecutor::with_available_parallelism(),
        }.map_err(|error| PyValueError::new_err(error.to_string()))?;
        Ok(Self { inner })
    }

    #[getter]
    fn max_parallelism(&self) -> usize {
        self.inner.max_parallelism()
    }

    #[pyo3(signature = (jobs, backend, cancellation=None))]
    fn execute(
        &self,
        py: Python<'_>,
        jobs: Vec<Py<PyExecutionJob>>,
        backend: &str,
        cancellation: Option<Py<PyCancellationToken>>,
    ) -> PyResult<Vec<PyJobResult>> {
        let mut circuits = Vec::with_capacity(jobs.len());
        let mut requests = Vec::with_capacity(jobs.len());
        let mut ids = Vec::with_capacity(jobs.len());
        for job in &jobs {
            let job = job.borrow(py);
            ids.push(job.id);
            circuits.push(job.circuit.clone());
            requests.push(job.request);
        }
        let borrowed_jobs: Vec<_> = circuits.iter()
            .zip(requests.iter())
            .zip(ids.iter())
            .map(|((circuit, request), id)| {
                ExecutionJob::new(JobId::new(*id), circuit, *request)
            })
            .collect();
        let cancellation = cancellation.map(|token| token.borrow(py).inner.clone());
        let cancellation_ref = cancellation.as_deref();

        let results = match backend {
            "cpu.statevector" => py.detach(|| {
                self.inner.execute_qsim(&borrowed_jobs, &StateVectorBackend, cancellation_ref)
            }),
            "cpu.stabilizer" => py.detach(|| {
                self.inner.execute_qsim(&borrowed_jobs, &StabilizerBackend, cancellation_ref)
            }),
            _ => return Err(PyValueError::new_err(
                "backend must be 'cpu.statevector' or 'cpu.stabilizer'",
            )),
        }.map_err(|error| PyValueError::new_err(error.to_string()))?;

        results.into_iter().map(|result| {
            let (status, output, error) = match result.outcome {
                JobOutcome::Completed(Ok(output)) => (
                    "completed".to_owned(),
                    Some(output_to_python(py, output)?),
                    None,
                ),
                JobOutcome::Completed(Err(error)) => (
                    "error".to_owned(),
                    None,
                    Some(error.to_string()),
                ),
                JobOutcome::Panicked => ("panicked".to_owned(), None, None),
                JobOutcome::Cancelled => ("cancelled".to_owned(), None, None),
            };
            Ok(PyJobResult { id: result.id.get(), status, output, error })
        }).collect()
    }
}

fn measurements_to_tuples(
    measurements: Vec<quosep_qsim::MeasurementResult>,
) -> Vec<(usize, u32, u32, bool)> {
    measurements.into_iter().map(|item| {
        (item.operation_index, item.qubit, item.target, item.value)
    }).collect()
}

fn simulation_result_to_python(
    py: Python<'_>,
    result: SimulationResult,
) -> PyResult<Py<PyAny>> {
    let value = PyDict::new(py);
    value.set_item("classical_bits", result.classical_bits)?;
    value.set_item("measurements", measurements_to_tuples(result.measurements))?;
    value.set_item("stabilizer_generators", result.stabilizer_generators)?;
    Ok(value.into_any().unbind())
}

fn output_to_python(py: Python<'_>, output: ExecutionOutput) -> PyResult<Py<PyAny>> {
    let value = PyDict::new(py);
    match output {
        ExecutionOutput::StateVector(state) => {
            value.set_item("kind", "statevector")?;
            value.set_item("data", state.into_iter().map(|item| (item.re, item.im)).collect::<Vec<_>>())?;
        }
        ExecutionOutput::Trajectory(result) => {
            value.set_item("kind", "trajectory")?;
            let data = PyDict::new(py);
            data.set_item("state", result.state.into_iter().map(|item| (item.re, item.im)).collect::<Vec<_>>())?;
            data.set_item("classical_bits", result.classical_bits)?;
            data.set_item("measurements", measurements_to_tuples(result.measurements))?;
            value.set_item("data", data)?;
        }
        ExecutionOutput::Stabilizer(result) => {
            value.set_item("kind", "stabilizer")?;
            value.set_item("data", simulation_result_to_python(py, result)?)?;
        }
        ExecutionOutput::ShotResults(results) => {
            value.set_item("kind", "shot_results")?;
            let data = results.into_iter()
                .map(|result| simulation_result_to_python(py, result))
                .collect::<PyResult<Vec<_>>>()?;
            value.set_item("data", data)?;
        }
        ExecutionOutput::ShotCounts(counts) => {
            value.set_item("kind", "shot_counts")?;
            let data = PyDict::new(py);
            data.set_item("shots", counts.shots)?;
            data.set_item("counts", counts.counts.into_iter().collect::<Vec<_>>())?;
            value.set_item("data", data)?;
        }
    }
    Ok(value.into_any().unbind())
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyCancellationToken>()?;
    module.add_class::<PyExecutionJob>()?;
    module.add_class::<PyJobResult>()?;
    module.add_class::<PyParallelExecutor>()?;
    Ok(())
}

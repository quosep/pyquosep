use std::time::Duration;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use quosep_qshrink::{
    CompletionStatus, OracleOutcome, ReductionOperators, ShrinkConfig, ShrinkRequest,
    TerminationReason, TraceMode,
};

use crate::PyCircuit;

#[pyclass(name = "ShrinkResult")]
#[derive(Clone)]
pub(crate) struct PyShrinkResult {
    circuit: PyCircuit,
    status: String,
    termination_reason: String,
    baseline_outcome: Option<String>,
    final_outcome: Option<String>,
    original_fingerprint: String,
    final_fingerprint: String,
    original_num_qubits: u32,
    final_num_qubits: u32,
    original_operation_count: usize,
    final_operation_count: usize,
    oracle_calls: usize,
    accepted_candidates: usize,
    rejected_candidates: usize,
    inconclusive_candidates: usize,
    elapsed_seconds: f64,
    algorithm_version: u32,
    fingerprint_version: u32,
}

#[pymethods]
impl PyShrinkResult {
    #[getter]
    fn circuit(&self) -> PyCircuit { self.circuit.clone() }
    #[getter]
    fn status(&self) -> &str { &self.status }
    #[getter]
    fn termination_reason(&self) -> &str { &self.termination_reason }
    #[getter]
    fn baseline_outcome(&self) -> Option<&str> { self.baseline_outcome.as_deref() }
    #[getter]
    fn final_outcome(&self) -> Option<&str> { self.final_outcome.as_deref() }
    #[getter]
    fn original_fingerprint(&self) -> &str { &self.original_fingerprint }
    #[getter]
    fn final_fingerprint(&self) -> &str { &self.final_fingerprint }
    #[getter]
    fn original_num_qubits(&self) -> u32 { self.original_num_qubits }
    #[getter]
    fn final_num_qubits(&self) -> u32 { self.final_num_qubits }
    #[getter]
    fn original_operation_count(&self) -> usize { self.original_operation_count }
    #[getter]
    fn final_operation_count(&self) -> usize { self.final_operation_count }
    #[getter]
    fn oracle_calls(&self) -> usize { self.oracle_calls }
    #[getter]
    fn accepted_candidates(&self) -> usize { self.accepted_candidates }
    #[getter]
    fn rejected_candidates(&self) -> usize { self.rejected_candidates }
    #[getter]
    fn inconclusive_candidates(&self) -> usize { self.inconclusive_candidates }
    #[getter]
    fn elapsed_seconds(&self) -> f64 { self.elapsed_seconds }
    #[getter]
    fn algorithm_version(&self) -> u32 { self.algorithm_version }
    #[getter]
    fn fingerprint_version(&self) -> u32 { self.fingerprint_version }
}

fn completion_status_name(status: CompletionStatus) -> &'static str {
    match status {
        CompletionStatus::OneMinimal => "one_minimal",
        CompletionStatus::Incomplete => "incomplete",
        CompletionStatus::BaselineNotFailing => "baseline_not_failing",
        CompletionStatus::BaselineInconclusive => "baseline_inconclusive",
    }
}

fn termination_reason_name(reason: TerminationReason) -> &'static str {
    match reason {
        TerminationReason::Completed => "completed",
        TerminationReason::OracleCallBudget => "oracle_call_budget",
        TerminationReason::WallTimeBudget => "wall_time_budget",
        TerminationReason::Cancelled => "cancelled",
        TerminationReason::BaselineNotFailing => "baseline_not_failing",
        TerminationReason::BaselineInconclusive => "baseline_inconclusive",
        TerminationReason::InconclusiveDuringFinalCheck => "inconclusive_during_final_check",
    }
}

fn outcome_name(outcome: &OracleOutcome) -> String {
    match outcome {
        OracleOutcome::Fail => "fail".to_owned(),
        OracleOutcome::Pass => "pass".to_owned(),
        OracleOutcome::Inconclusive { reason } => format!("inconclusive: {reason}"),
    }
}

fn fingerprint_hex(fingerprint: &[u8; 32]) -> String {
    fingerprint.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[pyfunction]
#[pyo3(signature = (
    circuit,
    oracle,
    max_oracle_calls=10000,
    wall_time_limit_seconds=None,
    inconclusive_retries=0,
    operation_deletion=true,
    unused_qubit_removal=true,
    proof_rewrites=false,
    trace=true
))]
fn shrink(
    py: Python<'_>,
    circuit: PyRef<'_, PyCircuit>,
    oracle: Py<PyAny>,
    max_oracle_calls: usize,
    wall_time_limit_seconds: Option<f64>,
    inconclusive_retries: usize,
    operation_deletion: bool,
    unused_qubit_removal: bool,
    proof_rewrites: bool,
    trace: bool,
) -> PyResult<PyShrinkResult> {
    let wall_time_limit = match wall_time_limit_seconds {
        Some(seconds) if !seconds.is_finite() || seconds < 0.0 => {
            return Err(PyValueError::new_err(
                "wall_time_limit_seconds must be finite and non-negative",
            ));
        }
        Some(seconds) => Some(Duration::try_from_secs_f64(seconds).map_err(|_| {
            PyValueError::new_err("wall_time_limit_seconds is out of range")
        })?),
        None => None,
    };

    let config = ShrinkConfig {
        operators: ReductionOperators {
            operation_deletion,
            unused_qubit_removal,
            proof_rewrites,
        },
        max_oracle_calls: Some(max_oracle_calls),
        wall_time_limit,
        inconclusive_retries,
        trace_mode: if trace { TraceMode::Full } else { TraceMode::None },
        oracle_metadata: None,
    };

    let mut oracle_error: Option<PyErr> = None;
    let mut callback = |candidate: &quosep_qci::Circuit| {
        if oracle_error.is_some() {
            return OracleOutcome::Inconclusive {
                reason: "Python oracle previously raised an exception".to_owned(),
            };
        }

        let py_candidate = match Py::new(py, PyCircuit { inner: candidate.clone() }) {
            Ok(candidate) => candidate,
            Err(error) => {
                oracle_error = Some(error);
                return OracleOutcome::Inconclusive {
                    reason: "failed to create Python candidate circuit".to_owned(),
                };
            }
        };

        let returned = match oracle.call1(py, (py_candidate,)) {
            Ok(value) => value,
            Err(error) => {
                oracle_error = Some(error);
                return OracleOutcome::Inconclusive {
                    reason: "Python oracle raised an exception".to_owned(),
                };
            }
        };

        if let Ok(value) = returned.bind(py).extract::<String>() {
            return match value.as_str() {
                "fail" => OracleOutcome::Fail,
                "pass" => OracleOutcome::Pass,
                _ => {
                    oracle_error = Some(PyValueError::new_err(
                        "oracle must return 'fail', 'pass', or ('inconclusive', reason)",
                    ));
                    OracleOutcome::Inconclusive {
                        reason: "invalid Python oracle return value".to_owned(),
                    }
                }
            };
        }

        if let Ok((status, reason)) = returned.bind(py).extract::<(String, String)>() {
            if status == "inconclusive" {
                return OracleOutcome::Inconclusive { reason };
            }
        }

        oracle_error = Some(PyValueError::new_err(
            "oracle must return 'fail', 'pass', or ('inconclusive', reason)",
        ));
        OracleOutcome::Inconclusive {
            reason: "invalid Python oracle return value".to_owned(),
        }
    };

    let result = quosep_qshrink::shrink(ShrinkRequest {
        circuit: &circuit.inner,
        oracle: &mut callback,
        config,
        cancellation: None,
    })
    .map_err(|error| PyValueError::new_err(error.to_string()))?;

    if let Some(error) = oracle_error {
        return Err(error);
    }

    Ok(PyShrinkResult {
        circuit: PyCircuit { inner: result.circuit },
        status: completion_status_name(result.status).to_owned(),
        termination_reason: termination_reason_name(result.termination_reason).to_owned(),
        baseline_outcome: result.baseline_outcome.as_ref().map(outcome_name),
        final_outcome: result.final_outcome.as_ref().map(outcome_name),
        original_fingerprint: fingerprint_hex(&result.original_fingerprint),
        final_fingerprint: fingerprint_hex(&result.final_fingerprint),
        original_num_qubits: result.original_num_qubits,
        final_num_qubits: result.final_num_qubits,
        original_operation_count: result.original_operation_count,
        final_operation_count: result.final_operation_count,
        oracle_calls: result.oracle_calls,
        accepted_candidates: result.accepted_candidates,
        rejected_candidates: result.rejected_candidates,
        inconclusive_candidates: result.inconclusive_candidates,
        elapsed_seconds: result.elapsed.as_secs_f64(),
        algorithm_version: result.algorithm_version,
        fingerprint_version: result.fingerprint_version,
    })
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyShrinkResult>()?;
    module.add_function(wrap_pyfunction!(shrink, module)?)?;
    Ok(())
}

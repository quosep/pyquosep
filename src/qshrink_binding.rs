use std::time::Duration;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use quosep_qci::{Circuit as QciCircuit, Operation};
use quosep_qshrink::{
    CandidateOutcome, CompletionStatus, OracleOutcome, ProofContextStatus, ReductionKind,
    OracleMetadata as QShrinkOracleMetadata, ReductionOperators, ShrinkConfig, ShrinkRequest, TerminationReason, TraceEntry, TraceMode,
};

use crate::PyCircuit;


#[pyclass(name = "OracleMetadata")]
#[derive(Clone)]
pub(crate) struct PyOracleMetadata {
    inner: QShrinkOracleMetadata,
}

#[pymethods]
impl PyOracleMetadata {
    #[new]
    #[pyo3(signature = (id, version, configuration_fingerprint=None))]
    fn new(id: String, version: String, configuration_fingerprint: Option<Vec<u8>>) -> PyResult<Self> {
        let configuration_fingerprint = configuration_fingerprint
            .map(|bytes| {
                <[u8; 32]>::try_from(bytes).map_err(|_| {
                    PyValueError::new_err("configuration_fingerprint must contain exactly 32 bytes")
                })
            })
            .transpose()?;
        Ok(Self {
            inner: QShrinkOracleMetadata { id, version, configuration_fingerprint },
        })
    }

    #[getter]
    fn id(&self) -> &str { &self.inner.id }

    #[getter]
    fn version(&self) -> &str { &self.inner.version }

    #[getter]
    fn configuration_fingerprint(&self) -> Option<Vec<u8>> {
        self.inner.configuration_fingerprint.map(|value| value.to_vec())
    }
}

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
    proof_context_status: Option<String>,
    proof_catalog_revision: Option<String>,
    proof_catalog_source_revision: Option<String>,
    trace: Vec<PyShrinkTraceEntry>,
    oracle_metadata: Option<PyOracleMetadata>,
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
    #[getter]
    fn proof_context_status(&self) -> Option<&str> { self.proof_context_status.as_deref() }
    #[getter]
    fn proof_catalog_revision(&self) -> Option<&str> { self.proof_catalog_revision.as_deref() }
    #[getter]
    fn proof_catalog_source_revision(&self) -> Option<&str> {
        self.proof_catalog_source_revision.as_deref()
    }
    #[getter]
    fn trace(&self) -> Vec<PyShrinkTraceEntry> { self.trace.clone() }
    #[getter]
    fn oracle_metadata(&self) -> Option<PyOracleMetadata> { self.oracle_metadata.clone() }
}



#[pyclass(name = "ShrinkTraceEntry")]
#[derive(Clone)]
pub(crate) struct PyShrinkTraceEntry {
    candidate_fingerprint: String,
    reduction: String,
    reduction_detail: String,
    outcome: String,
    accepted: bool,
}

#[pymethods]
impl PyShrinkTraceEntry {
    #[getter]
    fn candidate_fingerprint(&self) -> &str { &self.candidate_fingerprint }
    #[getter]
    fn reduction(&self) -> &str { &self.reduction }
    #[getter]
    fn reduction_detail(&self) -> &str { &self.reduction_detail }
    #[getter]
    fn outcome(&self) -> &str { &self.outcome }
    #[getter]
    fn accepted(&self) -> bool { self.accepted }
}

fn trace_entry_from_qshrink(entry: &TraceEntry) -> PyShrinkTraceEntry {
    let (reduction, reduction_detail) = match &entry.reduction {
        ReductionKind::Baseline => ("baseline".to_owned(), String::new()),
        ReductionKind::CausalCone { output_qubits, output_clbits } => (
            "causal_cone".to_owned(),
            format!("qubits={output_qubits:?};clbits={output_clbits:?}"),
        ),
        ReductionKind::DeleteRange { start, end } => (
            "delete_range".to_owned(),
            format!("start={start};end={end}"),
        ),
        ReductionKind::DeleteOperation { index } => (
            "delete_operation".to_owned(),
            format!("index={index}"),
        ),
        ReductionKind::RemoveUnusedQubit { qubit } => (
            "remove_unused_qubit".to_owned(),
            format!("qubit={qubit}"),
        ),
        ReductionKind::ProofRewrite { source_indices, rule_id, rule_version, .. } => (
            "proof_rewrite".to_owned(),
            format!("source_indices={source_indices:?};rule_id={rule_id:?};rule_version={rule_version}"),
        ),
    };
    let outcome = match &entry.outcome {
        CandidateOutcome::Oracle(outcome) => outcome_name(outcome),
        CandidateOutcome::Invalid(reason) => format!("invalid:{reason}"),
    };
    PyShrinkTraceEntry {
        candidate_fingerprint: fingerprint_hex(&entry.candidate_fingerprint),
        reduction,
        reduction_detail,
        outcome,
        accepted: entry.accepted,
    }
}

fn proof_context_status_name(status: ProofContextStatus) -> &'static str {
    match status {
        ProofContextStatus::Verified => "verified",
        ProofContextStatus::Unavailable => "unavailable",
    }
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
        OracleOutcome::Inconclusive { reason } => format!("inconclusive:{reason}"),
    }
}

fn fingerprint_hex(fingerprint: &[u8; 32]) -> String {
    fingerprint.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn run_shrink(
    py: Python<'_>,
    circuit: &QciCircuit,
    oracle: Py<PyAny>,
    max_oracle_calls: Option<usize>,
    wall_time_limit_seconds: Option<f64>,
    inconclusive_retries: usize,
    operation_deletion: bool,
    unused_qubit_removal: bool,
    proof_rewrites: bool,
    trace: bool,
    oracle_metadata: Option<QShrinkOracleMetadata>,
    causal_outputs: Option<&quosep_qshrink::causal::CausalConeOutputs>,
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
        max_oracle_calls,
        wall_time_limit,
        inconclusive_retries,
        trace_mode: if trace { TraceMode::Full } else { TraceMode::None },
        oracle_metadata,
    };

    let mut oracle_error: Option<PyErr> = None;
    let mut callback = |candidate: &QciCircuit| {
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

    let request = ShrinkRequest {
        circuit,
        oracle: &mut callback,
        config,
        cancellation: None,
    };
    let result = match causal_outputs {
        Some(outputs) => quosep_qshrink::shrink_with_causal_cone(request, outputs),
        None => quosep_qshrink::shrink(request),
    }
    .map_err(|error| PyValueError::new_err(error.to_string()))?;

    if let Some(error) = oracle_error {
        return Err(error);
    }

    let trace = result.trace.iter().map(trace_entry_from_qshrink).collect();
    let oracle_metadata = result.config.oracle_metadata.map(|inner| PyOracleMetadata { inner });
    let proof_context_status = result.proof_context_status.map(proof_context_status_name).map(str::to_owned);
    let proof_catalog_revision = result.proof_catalog_revision.map(str::to_owned);
    let proof_catalog_source_revision = result.proof_catalog_source_revision.map(str::to_owned);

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
        proof_context_status,
        proof_catalog_revision,
        proof_catalog_source_revision,
        trace,
        oracle_metadata,
    })
}

#[pyfunction]
#[pyo3(signature = (
    circuit,
    oracle,
    max_oracle_calls=Some(10000),
    wall_time_limit_seconds=None,
    inconclusive_retries=0,
    operation_deletion=true,
    unused_qubit_removal=true,
    proof_rewrites=false,
    trace=true,
    oracle_metadata=None
))]
fn shrink(
    py: Python<'_>,
    circuit: PyRef<'_, PyCircuit>,
    oracle: Py<PyAny>,
    max_oracle_calls: Option<usize>,
    wall_time_limit_seconds: Option<f64>,
    inconclusive_retries: usize,
    operation_deletion: bool,
    unused_qubit_removal: bool,
    proof_rewrites: bool,
    trace: bool,
    oracle_metadata: Option<PyRef<'_, PyOracleMetadata>>,
) -> PyResult<PyShrinkResult> {
    run_shrink(
        py, &(*circuit).inner, oracle, max_oracle_calls, wall_time_limit_seconds,
        inconclusive_retries, operation_deletion, unused_qubit_removal,
        proof_rewrites, trace, oracle_metadata.as_ref().map(|metadata| (**metadata).inner.clone()), None,
    )
}

#[pyfunction]
#[pyo3(signature = (
    circuit,
    outputs,
    oracle,
    max_oracle_calls=Some(10000),
    wall_time_limit_seconds=None,
    inconclusive_retries=0,
    operation_deletion=true,
    unused_qubit_removal=true,
    proof_rewrites=false,
    trace=true,
    oracle_metadata=None
))]
fn shrink_with_causal_cone(
    py: Python<'_>,
    circuit: PyRef<'_, PyCircuit>,
    outputs: PyRef<'_, PyCausalConeOutputs>,
    oracle: Py<PyAny>,
    max_oracle_calls: Option<usize>,
    wall_time_limit_seconds: Option<f64>,
    inconclusive_retries: usize,
    operation_deletion: bool,
    unused_qubit_removal: bool,
    proof_rewrites: bool,
    trace: bool,
    oracle_metadata: Option<PyRef<'_, PyOracleMetadata>>,
) -> PyResult<PyShrinkResult> {
    run_shrink(
        py, &(*circuit).inner, oracle, max_oracle_calls, wall_time_limit_seconds,
        inconclusive_retries, operation_deletion, unused_qubit_removal,
        proof_rewrites, trace, oracle_metadata.as_ref().map(|metadata| (**metadata).inner.clone()), Some(&(*outputs).inner),
    )
}



#[pyclass(name = "CausalConeOutputs")]
#[derive(Clone)]
pub(crate) struct PyCausalConeOutputs {
    inner: quosep_qshrink::causal::CausalConeOutputs,
}

#[pymethods]
impl PyCausalConeOutputs {
    #[new]
    #[pyo3(signature = (qubits=None, clbits=None))]
    fn new(qubits: Option<Vec<u32>>, clbits: Option<Vec<u32>>) -> Self {
        Self {
            inner: quosep_qshrink::causal::CausalConeOutputs {
                qubits: qubits.unwrap_or_default(),
                clbits: clbits.unwrap_or_default(),
            },
        }
    }

    #[getter]
    fn qubits(&self) -> Vec<u32> { self.inner.qubits.clone() }

    #[getter]
    fn clbits(&self) -> Vec<u32> { self.inner.clbits.clone() }
}

#[pyclass(name = "CausalCone")]
#[derive(Clone)]
pub(crate) struct PyCausalCone {
    inner: quosep_qshrink::causal::CausalCone,
}

#[pymethods]
impl PyCausalCone {
    #[getter]
    fn operations(&self) -> Vec<usize> { self.inner.operations.clone() }

    #[getter]
    fn qubits(&self) -> Vec<u32> { self.inner.qubits.clone() }

    #[getter]
    fn clbits(&self) -> Vec<u32> { self.inner.clbits.clone() }

    #[getter]
    fn complete(&self) -> bool { self.inner.complete }

    #[getter]
    fn limitations(&self) -> Vec<String> {
        self.inner.limitations.iter().map(|item| format!("{item:?}")).collect()
    }

    fn contains_operation(&self, index: usize) -> bool {
        self.inner.contains_operation(index)
    }

    fn shared_operations(&self, other: PyRef<'_, PyCausalCone>) -> Vec<usize> {
        self.inner.shared_operations(&(*other).inner)
    }

    fn intersects(&self, other: PyRef<'_, PyCausalCone>) -> bool {
        self.inner.intersects(&(*other).inner)
    }

    fn union(&self, other: PyRef<'_, PyCausalCone>) -> Self {
        Self { inner: self.inner.union(&(*other).inner) }
    }

    fn reduced_circuit(&self, circuit: PyRef<'_, PyCircuit>) -> PyResult<PyCircuit> {
        Ok(PyCircuit { inner: self.inner.reduced_circuit(&(*circuit).inner) })
    }
}

#[pyclass(name = "ProofRewriteCandidate")]
#[derive(Clone)]
pub(crate) struct PyProofRewriteCandidate {
    source_indices: Vec<usize>,
    rule_id: String,
    rule_version: u32,
    catalog_revision: String,
    source_revision: String,
    theorem_ref: String,
    context_theorem_ref: String,
    replacement: PyCircuit,
}

#[pymethods]
impl PyProofRewriteCandidate {
    #[getter]
    fn source_indices(&self) -> Vec<usize> { self.source_indices.clone() }
    #[getter]
    fn rule_id(&self) -> &str { &self.rule_id }
    #[getter]
    fn rule_version(&self) -> u32 { self.rule_version }
    #[getter]
    fn catalog_revision(&self) -> &str { &self.catalog_revision }
    #[getter]
    fn source_revision(&self) -> &str { &self.source_revision }
    #[getter]
    fn theorem_ref(&self) -> &str { &self.theorem_ref }
    #[getter]
    fn context_theorem_ref(&self) -> &str { &self.context_theorem_ref }
    #[getter]
    fn replacement(&self) -> PyCircuit { self.replacement.clone() }
}

#[pyclass(name = "ProofRewriteScan")]
#[derive(Clone)]
pub(crate) struct PyProofRewriteScan {
    context_status: String,
    candidates: Vec<PyProofRewriteCandidate>,
}

#[pymethods]
impl PyProofRewriteScan {
    #[getter]
    fn context_status(&self) -> &str { &self.context_status }
    #[getter]
    fn candidates(&self) -> Vec<PyProofRewriteCandidate> { self.candidates.clone() }
}

#[pyfunction]
fn circuit_fingerprint(circuit: PyRef<'_, PyCircuit>) -> String {
    fingerprint_hex(&quosep_qshrink::circuit_fingerprint(&(*circuit).inner))
}

#[pyfunction]
fn analyze_causal_cone(
    circuit: PyRef<'_, PyCircuit>,
    outputs: PyRef<'_, PyCausalConeOutputs>,
) -> PyResult<PyCausalCone> {
    let cone = quosep_qshrink::causal::analyze_causal_cone(
        &(*circuit).inner,
        &(*outputs).inner,
    )
    .map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok(PyCausalCone { inner: cone })
}

#[pyfunction]
fn proof_rewrite_candidates(
    circuit: PyRef<'_, PyCircuit>,
) -> PyResult<PyProofRewriteScan> {
    let scan = quosep_qshrink::proof_rewrite_candidates(&(*circuit).inner)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;

    let candidates = scan.candidates.into_iter().map(|candidate| {
        let mut replacement = QciCircuit::new((*circuit).inner.num_qubits);
        replacement.operations = candidate.replacement.into_iter()
            .map(Operation::Gate)
            .collect();
        PyProofRewriteCandidate {
            source_indices: candidate.source_indices.to_vec(),
            rule_id: format!("{:?}", candidate.rule_id),
            rule_version: candidate.rule_version,
            catalog_revision: candidate.catalog_revision.to_owned(),
            source_revision: candidate.source_revision.to_owned(),
            theorem_ref: candidate.theorem_ref.to_owned(),
            context_theorem_ref: candidate.context_theorem_ref.to_owned(),
            replacement: PyCircuit { inner: replacement },
        }
    }).collect();

    Ok(PyProofRewriteScan {
        context_status: match scan.context_status {
            quosep_qshrink::ProofContextStatus::Verified => "verified",
            quosep_qshrink::ProofContextStatus::Unavailable => "unavailable",
        }.to_owned(),
        candidates,
    })
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyOracleMetadata>()?;
    module.add_class::<PyShrinkResult>()?;
    module.add_class::<PyShrinkTraceEntry>()?;
    module.add_class::<PyCausalConeOutputs>()?;
    module.add_class::<PyCausalCone>()?;
    module.add_class::<PyProofRewriteCandidate>()?;
    module.add_class::<PyProofRewriteScan>()?;
    module.add("FINGERPRINT_VERSION", quosep_qshrink::FINGERPRINT_VERSION)?;
    module.add("SHRINK_ALGORITHM_VERSION", quosep_qshrink::SHRINK_ALGORITHM_VERSION)?;
    module.add("QPROOF_CATALOG_SOURCE_REVISION", quosep_qshrink::QPROOF_CATALOG_SOURCE_REVISION)?;
    module.add_function(wrap_pyfunction!(shrink, module)?)?;
    module.add_function(wrap_pyfunction!(circuit_fingerprint, module)?)?;
    module.add_function(wrap_pyfunction!(shrink_with_causal_cone, module)?)?;
    module.add_function(wrap_pyfunction!(analyze_causal_cone, module)?)?;
    module.add_function(wrap_pyfunction!(proof_rewrite_candidates, module)?)?;
    Ok(())
}

mod parallel_binding;
mod qreport_binding;
mod qshrink_binding;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use quosep_qci::{
    Circuit as QciCircuit, Control, Gate, GateOperation, Operation, Parameter,
};
use quosep_qsim::{run_statevector as qsim_run_statevector, run_trajectory as qsim_run_trajectory, StabilizerSimulator, ExecutionMode, ExecutionRequest, ShotOutput};
use quosep_qplanner::{BackendSelection, CircuitProfile as QPlannerCircuitProfile, Planner, SelectionKind, SelectionReason};

#[pyclass(name = "Circuit")]
#[derive(Clone)]
struct PyCircuit {
    inner: QciCircuit,
}

#[pymethods]
impl PyCircuit {
    #[new]
    #[pyo3(signature = (num_qubits, num_clbits=0))]
    fn new(num_qubits: u32, num_clbits: u32) -> Self {
        let mut inner = QciCircuit::new(num_qubits);
        inner.num_clbits = num_clbits;
        Self { inner }
    }

    #[getter]
    fn num_qubits(&self) -> u32 {
        self.inner.num_qubits
    }

    #[getter]
    fn num_clbits(&self) -> u32 {
        self.inner.num_clbits
    }

    #[getter]
    fn operation_count(&self) -> usize {
        self.inner.operations.len()
    }

    #[pyo3(signature = (gate, targets, params=None, controls=None, op_id=None))]
    fn add_gate(
        &mut self,
        gate: &str,
        targets: Vec<u32>,
        params: Option<Vec<f64>>,
        controls: Option<Vec<(u32, bool)>>,
        op_id: Option<String>,
    ) -> PyResult<()> {
        let gate = parse_gate(gate)?;
        let mut operation = GateOperation::new(gate, targets);
        operation.params = params
            .unwrap_or_default()
            .into_iter()
            .map(Parameter::angle_radians)
            .collect();
        operation.controls = controls
            .unwrap_or_default()
            .into_iter()
            .map(|(qubit, value)| Control { qubit, value })
            .collect();
        operation.op_id = op_id;
        self.inner.operations.push(Operation::Gate(operation));
        Ok(())
    }

    #[pyo3(signature = (qubit, target, op_id=None))]
    fn measure(&mut self, qubit: u32, target: u32, op_id: Option<String>) {
        self.inner.operations.push(Operation::Measure { qubit, target, op_id });
    }

    #[pyo3(signature = (qubit, op_id=None))]
    fn reset(&mut self, qubit: u32, op_id: Option<String>) {
        self.inner.operations.push(Operation::Reset { qubit, op_id });
    }

    #[pyo3(signature = (qubits=None, op_id=None))]
    fn barrier(&mut self, qubits: Option<Vec<u32>>, op_id: Option<String>) {
        self.inner.operations.push(Operation::Barrier {
            qubits: qubits.unwrap_or_default(),
            op_id,
        });
    }

    fn validate(&self) -> PyResult<()> {
        self.inner.validate().map_err(|error| PyValueError::new_err(error.to_string()))
    }
}

fn parse_gate(name: &str) -> PyResult<Gate> {
    match name {
        "I" => Ok(Gate::I),
        "X" => Ok(Gate::X),
        "Y" => Ok(Gate::Y),
        "Z" => Ok(Gate::Z),
        "H" => Ok(Gate::H),
        "S" => Ok(Gate::S),
        "Sdg" => Ok(Gate::Sdg),
        "T" => Ok(Gate::T),
        "Tdg" => Ok(Gate::Tdg),
        "RX" => Ok(Gate::Rx),
        "RY" => Ok(Gate::Ry),
        "RZ" => Ok(Gate::Rz),
        "CZ" => Ok(Gate::Cz),
        "SWAP" => Ok(Gate::Swap),
        _ => Err(PyValueError::new_err(format!("unknown QCI gate: {name}"))),
    }
}

#[pyfunction]
fn run_statevector(circuit: PyRef<'_, PyCircuit>) -> PyResult<Vec<(f64, f64)>> {
    let state = qsim_run_statevector(&circuit.inner)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok(state.into_iter().map(|value| (value.re, value.im)).collect())
}

#[pyfunction]
fn run_trajectory(circuit: PyRef<'_, PyCircuit>, seed: u64) -> PyResult<(Vec<(f64, f64)>, Vec<bool>, Vec<(usize, u32, u32, bool)>)> {
    let result = qsim_run_trajectory(&circuit.inner, seed)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    let state = result.state.into_iter().map(|value| (value.re, value.im)).collect();
    let measurements = result.measurements.into_iter()
        .map(|item| (item.operation_index, item.qubit, item.target, item.value))
        .collect();
    Ok((state, result.classical_bits, measurements))
}

#[pyfunction]
fn run_stabilizer(circuit: PyRef<'_, PyCircuit>, seed: u64) -> PyResult<(Vec<bool>, Vec<(usize, u32, u32, bool)>, Vec<String>)> {
    let result = StabilizerSimulator::run(&circuit.inner, seed)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    let measurements = result.measurements.into_iter()
        .map(|item| (item.operation_index, item.qubit, item.target, item.value))
        .collect();
    Ok((result.classical_bits, measurements, result.stabilizer_generators))
}


#[pyclass(name = "CircuitProfile")]
#[derive(Clone)]
struct PyCircuitProfile {
    num_qubits: u32,
    num_clbits: u32,
    operation_count: usize,
    gate_count: usize,
    measurement_count: usize,
    reset_count: usize,
    barrier_count: usize,
    max_gate_arity: usize,
    max_control_count: usize,
    has_negative_controls: bool,
    is_clifford: bool,
    gate_counts: Vec<(String, usize)>,
    required_features: Vec<String>,
}

#[pymethods]
impl PyCircuitProfile {
    #[getter]
    fn num_qubits(&self) -> u32 { self.num_qubits }
    #[getter]
    fn num_clbits(&self) -> u32 { self.num_clbits }
    #[getter]
    fn operation_count(&self) -> usize { self.operation_count }
    #[getter]
    fn gate_count(&self) -> usize { self.gate_count }
    #[getter]
    fn measurement_count(&self) -> usize { self.measurement_count }
    #[getter]
    fn reset_count(&self) -> usize { self.reset_count }
    #[getter]
    fn barrier_count(&self) -> usize { self.barrier_count }
    #[getter]
    fn max_gate_arity(&self) -> usize { self.max_gate_arity }
    #[getter]
    fn max_control_count(&self) -> usize { self.max_control_count }
    #[getter]
    fn has_negative_controls(&self) -> bool { self.has_negative_controls }
    #[getter]
    fn is_clifford(&self) -> bool { self.is_clifford }
    #[getter]
    fn gate_counts(&self) -> Vec<(String, usize)> { self.gate_counts.clone() }
    #[getter]
    fn required_features(&self) -> Vec<String> { self.required_features.clone() }
}

#[pyclass(name = "ExecutionPlan")]
#[derive(Clone)]
struct PyExecutionPlan {
    backend: String,
    mode: String,
    seed: u64,
    shots: Option<usize>,
    shot_output: Option<String>,
    selection: String,
    reason: String,
    rejected_candidates: Vec<(String, String, String)>,
    profile: PyCircuitProfile,
}

#[pymethods]
impl PyExecutionPlan {
    #[getter]
    fn backend(&self) -> &str { &self.backend }
    #[getter]
    fn mode(&self) -> &str { &self.mode }
    #[getter]
    fn seed(&self) -> u64 { self.seed }
    #[getter]
    fn shots(&self) -> Option<usize> { self.shots }
    #[getter]
    fn shot_output(&self) -> Option<&str> { self.shot_output.as_deref() }
    #[getter]
    fn selection(&self) -> &str { &self.selection }
    #[getter]
    fn reason(&self) -> &str { &self.reason }
    #[getter]
    fn rejected_candidates(&self) -> Vec<(String, String, String)> {
        self.rejected_candidates.clone()
    }
    #[getter]
    fn profile(&self) -> PyCircuitProfile { self.profile.clone() }
}

fn profile_from_qplanner(profile: QPlannerCircuitProfile) -> PyCircuitProfile {
    PyCircuitProfile {
        num_qubits: profile.num_qubits,
        num_clbits: profile.num_clbits,
        operation_count: profile.operation_count,
        gate_count: profile.gate_count,
        measurement_count: profile.measurement_count,
        reset_count: profile.reset_count,
        barrier_count: profile.barrier_count,
        max_gate_arity: profile.max_gate_arity,
        max_control_count: profile.max_control_count,
        has_negative_controls: profile.has_negative_controls,
        is_clifford: profile.is_clifford,
        gate_counts: profile.gate_counts.into_iter()
            .map(|entry| (format!("{:?}", entry.gate), entry.count))
            .collect(),
        required_features: profile.required_features,
    }
}

fn selection_reason_name(reason: SelectionReason) -> &'static str {
    match reason {
        SelectionReason::ExplicitBackend => "explicit_backend",
        SelectionReason::StateVectorMode => "statevector_mode",
        SelectionReason::StabilizerPreferredForTrajectory => "stabilizer_preferred_for_trajectory",
        SelectionReason::StateVectorTrajectoryFallback => "statevector_trajectory_fallback",
        SelectionReason::StabilizerShots => "stabilizer_shots",
    }
}

#[pyfunction]
#[pyo3(signature = (circuit, mode="trajectory", seed=0, backend="auto", shots=None, output="aggregated_counts"))]
fn plan_execution(
    circuit: PyRef<'_, PyCircuit>,
    mode: &str,
    seed: u64,
    backend: &str,
    shots: Option<usize>,
    output: &str,
) -> PyResult<PyExecutionPlan> {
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

    let selection = if backend == "auto" {
        BackendSelection::Auto
    } else {
        let id = quosep_qsim::BackendId::new(backend.to_owned())
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
        BackendSelection::Explicit(id)
    };

    let request = ExecutionRequest::new(execution_mode, seed);
    let plan = Planner::new()
        .plan(&circuit.inner, request, selection)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;

    let (mode_name, shots_count, shot_output) = match plan.request.mode {
        ExecutionMode::StateVector => ("statevector", None, None),
        ExecutionMode::Trajectory => ("trajectory", None, None),
        ExecutionMode::Shots { shots, output } => (
            "shots",
            Some(shots),
            Some(match output {
                ShotOutput::Detailed => "detailed",
                ShotOutput::AggregatedCounts => "aggregated_counts",
            }.to_owned()),
        ),
    };
    let rejected_candidates = plan.rejected_candidates.into_iter()
        .map(|candidate| (
            candidate.backend.to_string(),
            format!("{:?}", candidate.code),
            candidate.detail,
        ))
        .collect();

    Ok(PyExecutionPlan {
        backend: plan.backend.to_string(),
        mode: mode_name.to_owned(),
        seed: plan.request.seed,
        shots: shots_count,
        shot_output,
        selection: match plan.selection {
            SelectionKind::Automatic => "automatic",
            SelectionKind::Explicit => "explicit",
        }.to_owned(),
        reason: selection_reason_name(plan.reason).to_owned(),
        rejected_candidates,
        profile: profile_from_qplanner(plan.profile),
    })
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyCircuit>()?;
    module.add_class::<PyCircuitProfile>()?;
    module.add_class::<PyExecutionPlan>()?;
    module.add_function(wrap_pyfunction!(plan_execution, module)?)?;
    module.add_function(wrap_pyfunction!(run_statevector, module)?)?;
    module.add_function(wrap_pyfunction!(run_trajectory, module)?)?;
    module.add_function(wrap_pyfunction!(run_stabilizer, module)?)?;
    qshrink_binding::register(module)?;
    qreport_binding::register(module)?;
    parallel_binding::register(module)?;
    Ok(())
}

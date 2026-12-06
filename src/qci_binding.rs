use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use quosep_qci::{Circuit as QciCircuit, Control, Gate, GateOperation, Operation, Parameter};

#[pyclass(name = "Circuit")]
#[derive(Clone)]
pub(crate) struct PyCircuit {
    pub(crate) inner: QciCircuit,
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


pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyCircuit>()?;
    Ok(())
}

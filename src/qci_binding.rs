use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use quosep_qci::{Circuit as QciCircuit, Control, Gate, GateOperation, Operation, Parameter};
use quosep_openqasm3_layer::{from_openqasm, to_openqasm};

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

    /// Return a stable, JSON-compatible representation of this QCI circuit.
    fn to_dict(&self, py: Python<'_>) -> PyResult<Py<PyDict>> {
        if !self.inner.blocks.is_empty() {
            return Err(PyValueError::new_err(
                "Python QCI serialization does not yet support dynamic classical-control blocks",
            ));
        }
        let result = PyDict::new(py);
        result.set_item("qci_version", &self.inner.qci_version)?;
        result.set_item("num_qubits", self.inner.num_qubits)?;
        result.set_item("num_clbits", self.inner.num_clbits)?;
        result.set_item("required_features", &self.inner.required_features)?;
        result.set_item("optional_features", &self.inner.optional_features)?;
        let operations = PyList::empty(py);
        for operation in &self.inner.operations {
            let item = PyDict::new(py);
            match operation {
                Operation::Gate(gate) => {
                    item.set_item("kind", "gate")?;
                    item.set_item("gate", gate_name(gate.gate))?;
                    item.set_item("targets", &gate.targets)?;
                    item.set_item("params", gate.params.iter().map(|parameter| parameter.value).collect::<Vec<_>>())?;
                    item.set_item("controls", gate.controls.iter().map(|control| (control.qubit, control.value)).collect::<Vec<_>>())?;
                    item.set_item("op_id", gate.op_id.as_deref())?;
                }
                Operation::Measure { qubit, target, op_id } => {
                    item.set_item("kind", "measure")?;
                    item.set_item("qubit", qubit)?;
                    item.set_item("target", target)?;
                    item.set_item("op_id", op_id.as_deref())?;
                }
                Operation::Reset { qubit, op_id } => {
                    item.set_item("kind", "reset")?;
                    item.set_item("qubit", qubit)?;
                    item.set_item("op_id", op_id.as_deref())?;
                }
                Operation::Barrier { qubits, op_id } => {
                    item.set_item("kind", "barrier")?;
                    item.set_item("qubits", qubits)?;
                    item.set_item("op_id", op_id.as_deref())?;
                }
                Operation::IfElse { .. } => {
                    return Err(PyValueError::new_err(
                        "Python QCI serialization does not yet support dynamic classical control",
                    ));
                }
            }
            operations.append(item)?;
        }
        result.set_item("operations", operations)?;
        Ok(result.unbind())
    }
}

fn gate_name(gate: Gate) -> &'static str {
    match gate {
        Gate::I => "I",
        Gate::X => "X",
        Gate::Y => "Y",
        Gate::Z => "Z",
        Gate::H => "H",
        Gate::S => "S",
        Gate::Sdg => "Sdg",
        Gate::T => "T",
        Gate::Tdg => "Tdg",
        Gate::Rx => "RX",
        Gate::Ry => "RY",
        Gate::Rz => "RZ",
        Gate::Cz => "CZ",
        Gate::Swap => "SWAP",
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
fn circuit_from_dict(data: &Bound<'_, PyDict>) -> PyResult<PyCircuit> {
    let num_qubits: u32 = data
        .get_item("num_qubits")?
        .ok_or_else(|| PyValueError::new_err("missing required field: num_qubits"))?
        .extract()?;
    let num_clbits: u32 = match data.get_item("num_clbits")? {
        Some(value) => value.extract()?,
        None => 0,
    };
    let qci_version: String = match data.get_item("qci_version")? {
        Some(value) => value.extract()?,
        None => quosep_qci::QCI_VERSION.to_owned(),
    };
    let required_features: Vec<String> = match data.get_item("required_features")? {
        Some(value) => value.extract()?,
        None => Vec::new(),
    };
    let optional_features: Vec<String> = match data.get_item("optional_features")? {
        Some(value) => value.extract()?,
        None => Vec::new(),
    };

    let mut inner = QciCircuit::new(num_qubits);
    inner.qci_version = qci_version;
    inner.num_clbits = num_clbits;
    inner.required_features = required_features;
    inner.optional_features = optional_features;

    if let Some(operations) = data.get_item("operations")? {
        let operations = operations.cast::<PyList>()?;
        for operation in operations.iter() {
            let operation = operation.cast::<PyDict>()?;
            let kind: String = operation
                .get_item("kind")?
                .ok_or_else(|| PyValueError::new_err("operation is missing required field: kind"))?
                .extract()?;
            let op_id: Option<String> = match operation.get_item("op_id")? {
                Some(value) => value.extract()?,
                None => None,
            };

            match kind.as_str() {
                "gate" => {
                    let name: String = operation
                        .get_item("gate")?
                        .ok_or_else(|| PyValueError::new_err("gate operation is missing required field: gate"))?
                        .extract()?;
                    let targets: Vec<u32> = operation
                        .get_item("targets")?
                        .ok_or_else(|| PyValueError::new_err("gate operation is missing required field: targets"))?
                        .extract()?;
                    let params: Vec<f64> = match operation.get_item("params")? {
                        Some(value) => value.extract()?,
                        None => Vec::new(),
                    };
                    let controls: Vec<(u32, bool)> = match operation.get_item("controls")? {
                        Some(value) => value.extract()?,
                        None => Vec::new(),
                    };
                    let mut gate = GateOperation::new(parse_gate(&name)?, targets);
                    gate.params = params.into_iter().map(Parameter::angle_radians).collect();
                    gate.controls = controls
                        .into_iter()
                        .map(|(qubit, value)| Control { qubit, value })
                        .collect();
                    gate.op_id = op_id;
                    inner.operations.push(Operation::Gate(gate));
                }
                "measure" => {
                    let qubit: u32 = operation
                        .get_item("qubit")?
                        .ok_or_else(|| PyValueError::new_err("measure operation is missing required field: qubit"))?
                        .extract()?;
                    let target: u32 = operation
                        .get_item("target")?
                        .ok_or_else(|| PyValueError::new_err("measure operation is missing required field: target"))?
                        .extract()?;
                    inner.operations.push(Operation::Measure { qubit, target, op_id });
                }
                "reset" => {
                    let qubit: u32 = operation
                        .get_item("qubit")?
                        .ok_or_else(|| PyValueError::new_err("reset operation is missing required field: qubit"))?
                        .extract()?;
                    inner.operations.push(Operation::Reset { qubit, op_id });
                }
                "barrier" => {
                    let qubits: Vec<u32> = match operation.get_item("qubits")? {
                        Some(value) => value.extract()?,
                        None => Vec::new(),
                    };
                    inner.operations.push(Operation::Barrier { qubits, op_id });
                }
                _ => return Err(PyValueError::new_err(format!("unknown serialized operation kind: {kind}"))),
            }
        }
    }

    inner.validate().map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok(PyCircuit { inner })
}

#[pyfunction]
fn from_openqasm3(source: &str) -> PyResult<PyCircuit> {
    let inner = from_openqasm(source)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok(PyCircuit { inner })
}

#[pyfunction]
fn to_openqasm3(circuit: PyRef<'_, PyCircuit>) -> PyResult<String> {
    to_openqasm(&circuit.inner)
        .map_err(|error| PyValueError::new_err(error.to_string()))
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyCircuit>()?;
    module.add_function(wrap_pyfunction!(from_openqasm3, module)?)?;
    module.add_function(wrap_pyfunction!(circuit_from_dict, module)?)?;
    module.add_function(wrap_pyfunction!(to_openqasm3, module)?)?;
    Ok(())
}

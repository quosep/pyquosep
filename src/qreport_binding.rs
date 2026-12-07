use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use quosep_qreport::{
    Block, CircuitCell, CircuitDiagram, LatexConfig, LatexPackages, NotationPackage,
    Report, ReportProvenance, Section, Table, TrustedLatex,
};

use crate::PyCircuit;

#[pyclass(name = "CircuitCell")]
#[derive(Clone)]
pub(crate) struct PyCircuitCell {
    inner: CircuitCell,
}

#[pymethods]
impl PyCircuitCell {
    #[staticmethod] fn wire() -> Self { Self { inner: CircuitCell::Wire } }
    #[staticmethod] fn gate(label: String) -> Self { Self { inner: CircuitCell::Gate(label) } }
    #[staticmethod] fn control(offset: isize) -> Self { Self { inner: CircuitCell::Control { offset } } }
    #[staticmethod] fn negative_control(offset: isize) -> Self { Self { inner: CircuitCell::NegativeControl { offset } } }
    #[staticmethod] fn target() -> Self { Self { inner: CircuitCell::Target } }
    #[staticmethod] fn control_z(offset: isize) -> Self { Self { inner: CircuitCell::ControlZ { offset } } }
    #[staticmethod] fn control_z_target() -> Self { Self { inner: CircuitCell::ControlZTarget } }
    #[staticmethod] fn measure() -> Self { Self { inner: CircuitCell::Measure } }
    #[staticmethod] fn barrier() -> Self { Self { inner: CircuitCell::Barrier } }
    #[staticmethod] fn swap(offset: isize) -> Self { Self { inner: CircuitCell::Swap { offset } } }
    #[staticmethod] fn swap_target() -> Self { Self { inner: CircuitCell::SwapTarget } }
}

#[pyclass(name = "CircuitDiagram")]
#[derive(Clone)]
pub(crate) struct PyCircuitDiagram {
    inner: CircuitDiagram,
}

#[pymethods]
impl PyCircuitDiagram {
    #[new]
    fn new(py: Python<'_>, wires: Vec<String>, columns: Vec<Vec<Py<PyCircuitCell>>>) -> PyResult<Self> {
        let columns = columns.into_iter().map(|column| {
            column.into_iter().map(|cell| cell.borrow(py).inner.clone()).collect()
        }).collect();
        Ok(Self { inner: CircuitDiagram::new(wires, columns) })
    }
}

#[pyclass(name = "Table")]
#[derive(Clone)]
pub(crate) struct PyTable { inner: Table }

#[pymethods]
impl PyTable {
    #[new]
    fn new(headers: Vec<String>, rows: Vec<Vec<String>>) -> Self {
        Self { inner: Table::new(headers, rows) }
    }
    #[getter] fn headers(&self) -> Vec<String> { self.inner.headers.clone() }
    #[getter] fn rows(&self) -> Vec<Vec<String>> { self.inner.rows.clone() }
}

#[pyclass(name = "Section")]
#[derive(Clone)]
pub(crate) struct PySection { inner: Section }

#[pymethods]
impl PySection {
    #[new]
    fn new(title: String) -> Self { Self { inner: Section::new(title) } }
    fn add_paragraph(&mut self, text: String) { self.inner.blocks.push(Block::Paragraph(text)); }
    fn add_bullet_list(&mut self, items: Vec<String>) { self.inner.blocks.push(Block::BulletList(items)); }
    fn add_table(&mut self, table: PyRef<'_, PyTable>) { self.inner.blocks.push(Block::Table((*table).inner.clone())); }
    fn add_display_math(&mut self, trusted_latex: String) {
        self.inner.blocks.push(Block::DisplayMath(TrustedLatex(trusted_latex)));
    }
    fn add_circuit(&mut self, diagram: PyRef<'_, PyCircuitDiagram>) {
        self.inner.blocks.push(Block::Circuit((*diagram).inner.clone()));
    }
    #[getter] fn title(&self) -> &str { &self.inner.title }
    #[getter] fn block_count(&self) -> usize { self.inner.blocks.len() }
}

#[pyclass(name = "ReportProvenance")]
#[derive(Clone)]
pub(crate) struct PyReportProvenance { inner: ReportProvenance }

#[pymethods]
impl PyReportProvenance {
    #[new]
    #[pyo3(signature = (
        component_versions=None, source_revision=None, component_revisions=None,
        platform=None, architecture=None, compiler=None, input_fingerprint=None,
        random_seed=None, execution_configuration=None
    ))]
    fn new(
        component_versions: Option<Vec<(String, String)>>,
        source_revision: Option<String>,
        component_revisions: Option<Vec<(String, String)>>,
        platform: Option<String>,
        architecture: Option<String>,
        compiler: Option<String>,
        input_fingerprint: Option<String>,
        random_seed: Option<u64>,
        execution_configuration: Option<Vec<(String, String)>>,
    ) -> Self {
        Self { inner: ReportProvenance {
            component_versions: component_versions.unwrap_or_default(),
            source_revision,
            component_revisions: component_revisions.unwrap_or_default(),
            platform, architecture, compiler, input_fingerprint, random_seed,
            execution_configuration: execution_configuration.unwrap_or_default(),
        }}
    }
}

#[pyclass(name = "Report")]
#[derive(Clone)]
pub(crate) struct PyReport { inner: Report }

impl PyReport {
    fn from_report(inner: Report) -> Self { Self { inner } }
}

#[pymethods]
impl PyReport {
    #[new]
    #[pyo3(signature = (title, authors=None, date=None, abstract_text=None))]
    fn new(title: String, authors: Option<Vec<String>>, date: Option<String>, abstract_text: Option<String>) -> Self {
        Self { inner: Report {
            title, authors: authors.unwrap_or_default(), date, abstract_text,
            ..Report::default()
        }}
    }
    fn add_section(&mut self, section: PyRef<'_, PySection>) { self.inner.sections.push((*section).inner.clone()); }
    fn set_provenance(&mut self, provenance: PyRef<'_, PyReportProvenance>) {
        self.inner.provenance = Some((*provenance).inner.clone());
    }
    #[getter] fn title(&self) -> &str { &self.inner.title }
    #[getter] fn authors(&self) -> Vec<String> { self.inner.authors.clone() }
    #[getter] fn section_count(&self) -> usize { self.inner.sections.len() }
    #[getter] fn has_provenance(&self) -> bool { self.inner.provenance.is_some() }
}

#[pyclass(name = "CircuitMetrics")]
#[derive(Clone)]
pub(crate) struct PyCircuitMetrics {
    num_qubits: u32, num_clbits: u32, operation_count: usize, gate_count: usize,
    two_qubit_gate_count: usize, measurement_count: usize, reset_count: usize,
    barrier_count: usize, circuit_depth: usize, critical_path_operation_indices: Vec<usize>,
    per_qubit_operation_counts: Vec<usize>, gate_counts: Vec<(String, usize)>,
}

#[pymethods]
impl PyCircuitMetrics {
    #[getter] fn num_qubits(&self) -> u32 { self.num_qubits }
    #[getter] fn num_clbits(&self) -> u32 { self.num_clbits }
    #[getter] fn operation_count(&self) -> usize { self.operation_count }
    #[getter] fn gate_count(&self) -> usize { self.gate_count }
    #[getter] fn two_qubit_gate_count(&self) -> usize { self.two_qubit_gate_count }
    #[getter] fn measurement_count(&self) -> usize { self.measurement_count }
    #[getter] fn reset_count(&self) -> usize { self.reset_count }
    #[getter] fn barrier_count(&self) -> usize { self.barrier_count }
    #[getter] fn circuit_depth(&self) -> usize { self.circuit_depth }
    #[getter] fn critical_path_operation_indices(&self) -> Vec<usize> { self.critical_path_operation_indices.clone() }
    #[getter] fn per_qubit_operation_counts(&self) -> Vec<usize> { self.per_qubit_operation_counts.clone() }
    #[getter] fn gate_counts(&self) -> Vec<(String, usize)> { self.gate_counts.clone() }
}

#[pyfunction]
#[pyo3(signature = (report, quantikz=true, notation="physics"))]
fn render_latex(report: PyRef<'_, PyReport>, quantikz: bool, notation: &str) -> PyResult<String> {
    let notation = match notation {
        "none" => NotationPackage::None,
        "braket" => NotationPackage::Braket,
        "physics" => NotationPackage::Physics,
        _ => return Err(PyValueError::new_err("notation must be 'none', 'braket', or 'physics'")),
    };
    quosep_qreport::render(&(*report).inner, LatexConfig {
        packages: LatexPackages { quantikz, notation },
    }).map_err(|error| PyValueError::new_err(error.to_string()))
}

#[pyfunction]
fn render_json(report: PyRef<'_, PyReport>) -> PyResult<String> {
    quosep_qreport::render_json(&(*report).inner).map_err(|error| PyValueError::new_err(error.to_string()))
}
#[pyfunction]
fn render_html(report: PyRef<'_, PyReport>) -> String { quosep_qreport::render_html(&(*report).inner) }
#[pyfunction]
fn render_csv(report: PyRef<'_, PyReport>) -> String { quosep_qreport::render_csv(&(*report).inner) }

#[pyfunction]
fn analyze_circuit(circuit: PyRef<'_, PyCircuit>) -> PyResult<PyCircuitMetrics> {
    let m = quosep_qreport::analyze_circuit(&(*circuit).inner)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok(PyCircuitMetrics {
        num_qubits: m.num_qubits, num_clbits: m.num_clbits,
        operation_count: m.operation_count, gate_count: m.gate_count,
        two_qubit_gate_count: m.two_qubit_gate_count, measurement_count: m.measurement_count,
        reset_count: m.reset_count, barrier_count: m.barrier_count,
        circuit_depth: m.circuit_depth,
        critical_path_operation_indices: m.critical_path_operation_indices,
        per_qubit_operation_counts: m.per_qubit_operation_counts, gate_counts: m.gate_counts,
    })
}

#[pyfunction]
fn circuit_report(circuit: PyRef<'_, PyCircuit>) -> PyResult<PyReport> {
    let report = quosep_qreport::circuit_report(&(*circuit).inner)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok(PyReport::from_report(report))
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyCircuitCell>()?;
    module.add_class::<PyCircuitDiagram>()?;
    module.add_class::<PyTable>()?;
    module.add_class::<PySection>()?;
    module.add_class::<PyReportProvenance>()?;
    module.add_class::<PyReport>()?;
    module.add("QREPORT_VERSION", quosep_qreport::QREPORT_VERSION)?;
    module.add("QREPORT_SCHEMA_ID", quosep_qreport::QREPORT_SCHEMA_ID)?;
    module.add_class::<PyCircuitMetrics>()?;
    module.add_function(wrap_pyfunction!(render_latex, module)?)?;
    module.add_function(wrap_pyfunction!(render_json, module)?)?;
    module.add_function(wrap_pyfunction!(render_html, module)?)?;
    module.add_function(wrap_pyfunction!(render_csv, module)?)?;
    module.add_function(wrap_pyfunction!(analyze_circuit, module)?)?;
    module.add_function(wrap_pyfunction!(circuit_report, module)?)?;
    Ok(())
}

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use quosep_qsim::{run_statevector as qsim_run_statevector, run_trajectory as qsim_run_trajectory, StabilizerSimulator};
use crate::PyCircuit;

#[pyfunction]
fn run_statevector(circuit: PyRef<'_, PyCircuit>) -> PyResult<Vec<(f64, f64)>> {
    let state = qsim_run_statevector(&(*circuit).inner)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok(state.into_iter().map(|value| (value.re, value.im)).collect())
}

#[pyfunction]
fn run_trajectory(circuit: PyRef<'_, PyCircuit>, seed: u64) -> PyResult<(Vec<(f64, f64)>, Vec<bool>, Vec<(usize, u32, u32, bool)>)> {
    let result = qsim_run_trajectory(&(*circuit).inner, seed)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    let state = result.state.into_iter().map(|value| (value.re, value.im)).collect();
    let measurements = result.measurements.into_iter()
        .map(|item| (item.operation_index, item.qubit, item.target, item.value))
        .collect();
    Ok((state, result.classical_bits, measurements))
}

#[pyfunction]
fn run_stabilizer(circuit: PyRef<'_, PyCircuit>, seed: u64) -> PyResult<(Vec<bool>, Vec<(usize, u32, u32, bool)>, Vec<String>)> {
    let result = StabilizerSimulator::run(&(*circuit).inner, seed)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    let measurements = result.measurements.into_iter()
        .map(|item| (item.operation_index, item.qubit, item.target, item.value))
        .collect();
    Ok((result.classical_bits, measurements, result.stabilizer_generators))
}



pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(run_statevector, module)?)?;
    module.add_function(wrap_pyfunction!(run_trajectory, module)?)?;
    module.add_function(wrap_pyfunction!(run_stabilizer, module)?)?;
    Ok(())
}

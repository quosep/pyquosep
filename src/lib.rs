mod parallel_binding;
mod qci_binding;
mod qplanner_binding;
mod qreport_binding;
mod qdb_binding;
mod qexperiment_binding;
mod qshrink_binding;
mod qsim_binding;

use pyo3::prelude::*;
pub(crate) use qci_binding::PyCircuit;

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    qci_binding::register(module)?;
    qsim_binding::register(module)?;
    qplanner_binding::register(module)?;
    qshrink_binding::register(module)?;
    qreport_binding::register(module)?;
    parallel_binding::register(module)?;
    qdb_binding::register(module)?;
    qexperiment_binding::register(module)?;
    Ok(())
}

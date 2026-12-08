# PyQuosep

PyQuosep exposes selected Quosep Rust APIs to Python through [PyO3](https://pyo3.rs/) and [maturin](https://www.maturin.rs/).

The initial binding covers:

- **QCI** circuit construction and structural validation.
- **QSim** CPU state-vector, trajectory, and stabilizer execution.
- **QPlanner** backend compatibility checks and deterministic execution planning.
- **QShrink** failure-preserving reduction, causal-cone analysis, and QProof-backed rewrite candidate scanning.
- **QReport** structured reports, circuit metrics, and LaTeX/JSON/HTML/CSV rendering.
- **QDB** SQLite persistence for experiments, runs, events, results, reports, artifacts, snapshots, and portable exports.
- **parallel** bounded parallel execution of independent QSim jobs.
- Explicit seed forwarding for stochastic execution.

It calls the upstream Rust crates directly. It does not implement a second Python-side circuit model or simulator. The package includes PEP 561 type information for the currently exposed native API.

## Requirements

- Python 3.9 or newer
- A Rust stable toolchain
- maturin 1.9 or newer

## Install from a checkout

```bash
python -m pip install maturin
maturin develop --release
```

## Example

```python
from pyquosep.qci import Circuit
from pyquosep.qsim import run_statevector, run_trajectory, run_stabilizer

# Build a Bell circuit using the QCI 1.0 operation model.
circuit = Circuit(num_qubits=2, num_clbits=1)
circuit.add_gate("H", [0])
circuit.add_gate("X", [1], controls=[(0, True)])
circuit.measure(0, 0)
circuit.validate()

# Measurement circuits use a trajectory or stabilizer execution path.
state, classical_bits, measurements = run_trajectory(circuit, seed=42)
print(classical_bits)
print(measurements)

# The stabilizer backend supports its declared Clifford subset.
bits, measurement_records, generators = run_stabilizer(circuit, seed=42)
```

For a unitary-only circuit, use the dense state-vector reference runner:

```python
unitary = Circuit(num_qubits=2)
unitary.add_gate("H", [0])
unitary.add_gate("X", [1], controls=[(0, True)])

# Each amplitude is returned as a (real, imaginary) pair.
state = run_statevector(unitary)
```

## API namespaces

Component APIs are grouped by their owning Quosep subsystem:

- `pyquosep.qci`: circuit representation/validation (`Circuit`) and optional import/export helpers in `pyquosep.qci.importers` (`from_qiskit`, `from_openqasm3`, `to_openqasm3`, `circuit_from_dict`).
- `pyquosep.qsim`: execution functions (`run_statevector`, `run_trajectory`, `run_stabilizer`).
- `pyquosep.qplanner`: execution planning (`plan_execution`, `ExecutionPlan`, `CircuitProfile`).
- `pyquosep.qshrink`: failure-preserving reduction, causal-cone analysis, and proof-backed rewrite candidate scanning.
- `pyquosep.qreport`: structured report models, circuit analysis, and LaTeX/JSON/HTML/CSV renderers.
- `pyquosep.qdb`: synchronous Python facade over QDB's asynchronous SQLite persistence API (`Database`).
- `pyquosep.parallel`: bounded parallel execution of independent QSim jobs (`ParallelExecutor`, `ExecutionJob`, `JobResult`, `CancellationToken`).
- `pyquosep`: package-wide metadata such as `__version__`; component APIs are not re-exported from the root.

## Additional subsystem APIs

### QShrink

`pyquosep.qshrink` exposes the native reduction and analysis surface, including `shrink`, `shrink_with_causal_cone`, `analyze_causal_cone`, `proof_rewrite_candidates`, and version/fingerprint metadata. The caller supplies the failure predicate; proof-backed candidate discovery does not replace the oracle's responsibility for confirming that the target failure remains reproducible.

### QReport

`pyquosep.qreport` exposes `Report`, `Section`, `Table`, `CircuitDiagram`, `CircuitMetrics`, `analyze_circuit`, and `circuit_report`, with `render_latex`, `render_json`, `render_html`, and `render_csv` output functions. Report rendering does not execute circuits or independently verify QProof theorems.

### Parallel

`pyquosep.parallel` exposes `ParallelExecutor`, `ExecutionJob`, `JobResult`, and `CancellationToken` for bounded batches of independent circuit jobs. The caller selects the backend/execution function; synchronous work already running is not forcibly interrupted by cancellation.

## QDB persistence

The `pyquosep.qdb` namespace exposes QDB's Rust persistence implementation
through a synchronous Python facade. The binding releases the Python GIL while
waiting for database operations and does not implement a second persistence
layer.

```python
from pyquosep.qdb import Database

with_database = Database("./quosep.db")
experiment = with_database.create_experiment(
    "Bell-state study",
    description="Compare backend execution results",
)
run = with_database.create_run(
    experiment["id"],
    config={"backend": "cpu.statevector", "seed": 42},
)

with_database.append_event(run["id"], "execution.started")
with_database.store_result(
    run["id"],
    "measurement",
    {"probabilities": {"00": 0.5, "11": 0.5}},
)
artifact = with_database.store_artifact(
    run["id"],
    "trace.bin",
    "application/octet-stream",
    b"example artifact",
)
with_database.complete_run(run["id"])

snapshot = with_database.experiment_snapshot(experiment["id"])
export_json = with_database.export_experiment_json(experiment["id"])
assert with_database.artifact_data(artifact["id"]) == b"example artifact"
with_database.close()
```

The facade also exposes experiment/run listing and search, ordered events,
named results, QReport document storage/search, artifact metadata/search and
SHA-256 integrity verification, run completion/failure/cancellation, versioned
experiment JSON import/export, database health checks, WAL checkpoints,
SQLite backup creation, and validated backup restoration into a new database
file. Record-returning methods produce ordinary Python
dictionaries/lists; JSON payloads accept Python JSON-compatible values.

QDB's public backend is currently SQLite only. PostgreSQL is not selectable
through this API. The `Database` object owns a Tokio runtime and should be
closed explicitly with `close()` when it is no longer needed. The facade is
synchronous; it is intended for ordinary Python application and script code,
not for calling directly from an already-running Tokio runtime.

## QExperiment protocol and QDB snapshots

The `pyquosep.qexperiment` namespace exposes the versioned QExperiment
protocol, validation, descriptive analysis, paired comparisons, and explicit
QDB snapshot helpers. QExperiment remains the source of truth for arms,
workloads, environments, trials, observations, comparisons, and provenance;
QDB stores immutable versioned document payloads in named result records.

```python
from pyquosep.qdb import Database
from pyquosep.qexperiment import Experiment, store_snapshot, load_snapshot

protocol = Experiment({
    # Full QExperiment model fields are supplied as a JSON-compatible mapping.
    "id": "latency-study",
    "protocol_version": 1,
    "question": "Does the candidate reduce latency?",
    "hypothesis": None,
    "arms": [],
    "workloads": [],
    "environments": [],
    "trials": [],
    "observations": [],
    "comparisons": [],
    "analysis_plan": {
        "method": "descriptive-v1",
        "confidence_level_basis_points": 9500,
        "include_warmups": False,
        "excluded_trial_ids": [],
    },
    "provenance": {},
})
protocol.validate()
document = protocol.to_json()
restored = Experiment.from_json(document)

db = Database("./quosep.db")
container = db.create_experiment("Latency study")
run = db.create_run(container["id"])
record = store_snapshot(db, run["id"], protocol)
loaded = load_snapshot(db, run["id"], record["id"])
assert loaded.id == protocol.id
db.close()
```

`store_snapshot` appends a result named `quosep.qexperiment.document` to
an existing QDB run; it does not create the QDB experiment or run. Since a run
may contain multiple snapshots, `load_snapshot` requires the exact QDB result
record ID. `restore_snapshot(payload)` can also validate a payload retrieved
by other means. The Rust QExperiment crate remains independent of QDB.

## API

### Circuit

- `Circuit(num_qubits, num_clbits=0)`
- `add_gate(gate, targets, params=None, controls=None, op_id=None)`
- `measure(qubit, target, op_id=None)`
- `reset(qubit, op_id=None)`
- `barrier(qubits=None, op_id=None)`
- `validate()`
- Read-only properties: `num_qubits`, `num_clbits`, `operation_count`

Gate names follow QCI spelling: `I`, `X`, `Y`, `Z`, `H`, `S`, `Sdg`, `T`, `Tdg`, `RX`, `RY`, `RZ`, `CZ`, and `SWAP`. Rotation parameters are finite angles in radians. Controls are ordered `(qubit_id, required_value)` pairs, where `True` is a positive control and `False` is a negative control.

### Execution functions

- `run_statevector(circuit)` returns complex amplitudes as `(real, imaginary)` pairs. It accepts only circuits supported by QSim's state-vector reference runner.
- `run_trajectory(circuit, seed)` returns `(state, classical_bits, measurements)`.
- `run_stabilizer(circuit, seed)` returns `(classical_bits, measurements, stabilizer_generators)`.

Measurement records are tuples of `(operation_index, qubit, classical_target, value)`. Classical bit index zero is the least-significant bit, as specified by QCI.

Backend choice is explicit in these low-level execution functions. They do not silently switch execution modes or select a backend automatically.

### Execution planning

Use QPlanner when you want Quosep to check compatibility and explain a backend choice before execution:

```python
from pyquosep.qci import Circuit
from pyquosep.qplanner import plan_execution

circuit = Circuit(2, 1)
circuit.add_gate("H", [0])
circuit.add_gate("CZ", [0, 1])
circuit.measure(0, 0)

plan = plan_execution(circuit, mode="trajectory", seed=42)
print(plan.backend)   # e.g. "cpu.stabilizer"
print(plan.reason)    # stable selection reason code
print(plan.profile.is_clifford)
print(plan.rejected_candidates)
```

The `mode` is one of `"statevector"`, `"trajectory"`, or `"shots"`. Shot planning additionally requires `shots=` and accepts `output="detailed"` or `output="aggregated_counts"`. The `seed` and shot output shape are preserved in the plan.

Automatic selection follows QPlanner's documented deterministic built-in policy. You can request a specific backend with `backend="cpu.statevector"` or `backend="cpu.stabilizer"`; an incompatible explicit choice raises `ValueError` and never falls back silently. Other namespaced backend IDs are validated, but this initial Python API does not yet expose external-backend registration.

`ExecutionPlan` is descriptive data only. It does not execute the circuit, reserve resources, or guarantee that a later execution will succeed. The initial binding exposes planning against QSim's built-in registry; execution remains an explicit call through the existing QSim functions.


## Semantics and scope

QCI defines the circuit semantics, including zero-based qubit IDs, operation ordering, angle units, and classical-bit ordering. QSim defines backend capabilities and execution behavior. Consult the [Quosep documentation](https://github.com/quosep/docs) for the normative specifications.

This is an initial Python binding, not a complete Python SDK. QOpt, QProof, and QOrchestrator are not exposed yet. QPlanner's initial planning API is available through `pyquosep.qplanner`. The stabilizer backend supports only its declared Clifford/control subset; unsupported circuits return an error rather than silently changing execution semantics.

## Development

```bash
python -m pip install maturin pytest
maturin develop
pytest -q
```

The Rust dependencies are pinned to specific upstream Quosep commits so builds use a known QCI/QSim API baseline.


## QShrink

QShrink accepts a caller-owned Python failure oracle. The callable receives a
fresh `Circuit` representing each candidate and must return `"fail"`,
`"pass"`, or `("inconclusive", reason)`. Oracle exceptions are propagated
back to the caller rather than being silently converted into an inconclusive
result.

```python
from pyquosep.qci import Circuit
from pyquosep.qshrink import shrink

circuit = Circuit(1)
circuit.add_gate("H", [0])
circuit.add_gate("T", [0])

def failure_oracle(candidate):
    # Replace this with the caller's actual regression/failure check.
    return "fail" if candidate.operation_count >= 1 else "pass"

result = shrink(circuit, failure_oracle)
print(result.status)  # "one_minimal" or another explicit completion status
print(result.circuit.operation_count)
```

The default reduction operators are operation deletion and unused-qubit
removal. QProof-backed rewrites are opt-in with `proof_rewrites=True`.
`one_minimal` means every enabled atomic reduction from the final circuit
was checked and rejected; it does not mean globally minimum. Budget exhaustion
and inconclusive outcomes remain distinguishable.

For output-directed reduction, use the existing Rust
`qshrink::shrink_with_causal_cone` API through its Python binding:

```python
from pyquosep.qshrink import CausalConeOutputs, shrink_with_causal_cone

result = shrink_with_causal_cone(
    circuit,
    CausalConeOutputs(qubits=[0]),
    failure_oracle,
)
```

This performs the baseline oracle check first, then tests the causal-cone
candidate with the same oracle. If the cone candidate does not preserve the
`FAIL` outcome, the Rust implementation continues from the original circuit;
an inconclusive result stops the run. It is not a separate Python-side
shrinking algorithm.


### Causal-cone analysis and proof-rewrite proposals

```python
from pyquosep.qci import Circuit
from pyquosep.qshrink import (
    CausalConeOutputs,
    analyze_causal_cone,
    proof_rewrite_candidates,
)

circuit = Circuit(2)
circuit.add_gate("X", [0])
circuit.add_gate("X", [0])
circuit.add_gate("H", [1])

# Scan for local rewrites covered by the pinned QProof catalog.
scan = proof_rewrite_candidates(circuit)
print(scan.context_status)  # "verified" or "unavailable"
for candidate in scan.candidates:
    print(candidate.rule_id, candidate.source_indices)
    print(candidate.theorem_ref, candidate.context_theorem_ref)

# Analyze dependencies of selected outputs.
cone = analyze_causal_cone(
    circuit,
    CausalConeOutputs(qubits=[0]),
)
candidate_circuit = cone.reduced_circuit(circuit)
```

A proof-rewrite scan returns proposals and theorem/catalog references; it does
not invoke the failure oracle or mutate the input circuit. A candidate still
needs to be checked by the caller's oracle before it is accepted into a
failure-preserving reduction. The scan reports `context_status="unavailable"`
when the whole circuit is outside the currently formalized QProof context.

Causal-cone analysis is conservative and returns the operation indices and
wires in the backward dependency closure. Its reduced circuit is only a
candidate: run the same failure oracle before treating it as a valid reduction.


The result also exposes the optional proof-context metadata
(`proof_context_status`, `qproof_version`,
`qproof_source_revision`) and a `trace` list of
`ShrinkTraceEntry` objects when `trace=True`. Each trace entry records the
candidate fingerprint, reduction kind and details, oracle outcome, and whether
the candidate was accepted. Set `trace=False` to avoid retaining trace entries.


QShrink also exposes its algorithm and fingerprint versions, the pinned QProof
catalog source revision, and `circuit_fingerprint(circuit)` for stable
circuit identity within the declared fingerprint version. The
`max_oracle_calls` argument accepts `None` to disable the oracle-call budget;
a wall-time limit can still be supplied independently.


Oracle provenance can be attached to a shrink run with `OracleMetadata`.
The optional 32-byte configuration fingerprint is caller-supplied and is
recorded by the upstream QShrink result configuration:

```python
from pyquosep.qshrink import OracleMetadata, shrink

metadata = OracleMetadata(
    id="my-regression-suite",
    version="1.2.0",
    configuration_fingerprint=bytes(32),  # optional SHA-256-sized identifier
)
result = shrink(circuit, failure_oracle, oracle_metadata=metadata)
```

The metadata identifies the oracle and its configuration; it does not hash
or inspect the caller's test environment automatically.


## QReport

The `pyquosep.qreport` namespace exposes QReport's structured report model and
its LaTeX, JSON, standalone HTML, and CSV renderers. It also exposes QReport's
read-only QCI circuit metrics and circuit report adapter.

```python
from pyquosep.qci import Circuit
from pyquosep.qreport import (
    Report, Section, Table, ReportProvenance,
    render_latex, render_html, render_json, render_csv,
    analyze_circuit, circuit_report,
)

circuit = Circuit(2)
circuit.add_gate("H", [0])
circuit.add_gate("X", [1], controls=[(0, True)])

metrics = analyze_circuit(circuit)
print(metrics.circuit_depth, metrics.gate_counts)

report = circuit_report(circuit)
latex = render_latex(report)
html = render_html(report)
json_document = render_json(report)
csv_document = render_csv(report)

custom = Report("Experiment results", authors=["Researcher"])
section = Section("Summary")
section.add_paragraph("The circuit completed.")
section.add_table(Table(["Metric", "Value"], [["Depth", str(metrics.circuit_depth)]]))
custom.add_section(section)
custom.set_provenance(ReportProvenance(random_seed=17))
```

For custom reports, use `Section.add_display_math` only with trusted,
caller-authored LaTeX. The renderer escapes ordinary text and does not invoke
a TeX engine. `render_latex` accepts `notation="physics"` (default),
`"braket"`, or `"none"`; `quantikz=False` disables circuit diagrams.


## Parallel execution

The `pyquosep.parallel` namespace exposes the upstream `quosep-parallel`
bounded worker pool. It parallelizes independent circuit jobs, not gates or
operations within one circuit. Each job owns a snapshot of its circuit and
carries its own QSim execution mode and seed.

```python
from pyquosep.qci import Circuit
from pyquosep.parallel import ExecutionJob, ParallelExecutor

circuits = [Circuit(2) for _ in range(4)]
for circuit in circuits:
    circuit.add_gate("H", [0])
    circuit.add_gate("X", [1], controls=[(0, True)])

jobs = [
    ExecutionJob(index, circuit, mode="statevector", seed=index)
    for index, circuit in enumerate(circuits)
]

executor = ParallelExecutor(max_parallelism=2)
results = executor.execute(jobs, backend="cpu.statevector")

for result in results:
    if result.status == "completed":
        print(result.id, result.output["kind"])
    else:
        print(result.id, result.status, result.error)
```

The `backend` argument is explicit and currently accepts
`"cpu.statevector"` or `"cpu.stabilizer"`. Use `pyquosep.qplanner.plan_execution`
to select a compatible backend for each request before grouping jobs; the
parallel executor does not silently choose or switch backends. A batch uses
one backend for all jobs. Results preserve input order. A job-level execution
error or panic does not discard other results. Duplicate job IDs reject the
batch before execution.

Cancellation is cooperative: it prevents jobs that have not started from
being dispatched, but does not interrupt a QSim execution already in progress.
The batch releases Python's GIL while Rust worker threads execute. Python
callbacks are intentionally not accepted by this API.

## External circuit import

OpenQASM 3 support is provided directly by the existing
[`openqasm3-layer`](https://github.com/quosep/openqasm3-layer) Rust crate.
It is part of the native extension and does not require Qiskit:

```python
from pyquosep.qci import from_openqasm3, to_openqasm3

circuit = from_openqasm3("""
OPENQASM 3.0;
include "stdgates.inc";
qubit[2] q;
bit[1] c;
h q[0];
ctrl @ x q[0], q[1];
c[0] = measure q[1];
""")

# Canonical OpenQASM 3 export, also implemented by openqasm3-layer:
source = to_openqasm3(circuit)
```

The adapter supports the lossless QCI-compatible subset: fixed quantum and
classical registers, QCI gates, multiple positive/negative controls, constant
angle expressions (including `pi`), measurement, reset, and barriers. Dynamic
control flow, symbolic/runtime parameters, custom gates, and other constructs
that cannot be represented by QCI are rejected instead of being silently
changed or discarded. The accepted subset and diagnostics are owned by
`openqasm3-layer`, not reimplemented in Python.

Qiskit conversion remains a separate optional adapter:

```bash
python -m pip install "pyquosep[qiskit]"
```

```python
from pyquosep.qci import from_qiskit

qci_circuit = from_qiskit(quantum_circuit)
```

`Circuit.to_dict()` returns a JSON-compatible representation including the QCI
IR version and required/optional feature metadata. `circuit_from_dict()` delegates
deserialization and semantic validation to the native QCI implementation; the
Python layer does not maintain a second operation parser. Qiskit-specific gate
aliases are translated at the adapter boundary, while operand arity, parameter
counts, and circuit invariants are checked by QCI.

## pytest failure shrinking

Install pytest support with:

```bash
python -m pip install "pyquosep[pytest]"
```

Register a circuit and a failure oracle in a test using the
`qci_regression` fixture:

```python
def failure_oracle(candidate):
    # Re-run the condition that distinguishes the original failure.
    return "fail" if reproduces_failure(candidate) else "pass"


def test_backend_regression(qci_regression):
    circuit = make_circuit()
    qci_regression(circuit, failure_oracle, name="backend-regression")
    run_the_tested_workflow(circuit)
```

When the test fails, the plugin runs the existing QShrink implementation
with the registered oracle and writes a versioned `.qci.json` artifact
containing the minimized circuit, fingerprints, shrink status, and oracle
call count. The oracle must be deterministic enough to distinguish
`"fail"`, `"pass"`, and optional inconclusive outcomes. Shrinking is
explicitly opt-in per test; the plugin does not guess how to reconstruct a
test's failure condition.


The Python QCI dictionary serializer currently rejects circuits containing structured classical-control blocks. This is explicit rather than silently dropping branch semantics; native QCI Rust and QSim APIs support the feature.

# PyQuosep

PyQuosep exposes selected Quosep Rust APIs to Python through [PyO3](https://pyo3.rs/) and [maturin](https://www.maturin.rs/).

The initial binding covers:

- **QCI** circuit construction and structural validation.
- **QSim** CPU state-vector, trajectory, and stabilizer execution.
- Explicit seed forwarding for stochastic execution.

It calls the upstream Rust crates directly. It does not implement a second Python-side circuit model or simulator.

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
from pyquosep import Circuit, run_statevector, run_trajectory, run_stabilizer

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

Backend choice is explicit in this low-level API. PyQuosep does not silently switch execution modes or select a backend automatically. The QPlanner integration is a separate follow-up.

## Semantics and scope

QCI defines the circuit semantics, including zero-based qubit IDs, operation ordering, angle units, and classical-bit ordering. QSim defines backend capabilities and execution behavior. Consult the [Quosep documentation](https://github.com/quosep/docs) for the normative specifications.

This is an initial Python binding, not a complete Python SDK. QOpt, QShrink, QProof, QPlanner, QReport, QOrchestrator, shot aggregation, and external backend registration are not exposed yet. The stabilizer backend supports only its declared Clifford/control subset; unsupported circuits return an error rather than silently changing execution semantics.

## Development

```bash
python -m pip install maturin pytest
maturin develop
pytest -q
```

The Rust dependencies are pinned to specific upstream Quosep commits so builds use a known QCI/QSim API baseline.

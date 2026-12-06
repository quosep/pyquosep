"""Optional adapters for importing external circuit formats."""

from __future__ import annotations

from typing import Any, List, Tuple

from .._native import from_openqasm3 as _from_openqasm3
from .._native import to_openqasm3 as _to_openqasm3
from . import Circuit


class CircuitImportError(ValueError):
    """Raised when an external circuit cannot be represented by QCI."""


class CircuitExportError(ValueError):
    """Raised when a QCI circuit cannot be represented by an external format."""


_GATE_NAMES = {
    "id": "I",
    "i": "I",
    "x": "X",
    "y": "Y",
    "z": "Z",
    "h": "H",
    "s": "S",
    "sdg": "Sdg",
    "t": "T",
    "tdg": "Tdg",
    "rx": "RX",
    "ry": "RY",
    "rz": "RZ",
    "cz": "CZ",
    "swap": "SWAP",
}


def _bit_index(circuit: Any, bit: Any) -> int:
    return int(circuit.find_bit(bit).index)


def _controlled_gate(operation: Any, qubits: List[int]) -> Tuple[str, List[int], List[Tuple[int, bool]], List[float]]:
    count = int(getattr(operation, "num_ctrl_qubits", 0) or 0)
    base_gate = getattr(operation, "base_gate", None)
    if not count or base_gate is None:
        raise CircuitImportError("unsupported controlled operation: {}".format(operation.name))
    name = _GATE_NAMES.get(str(base_gate.name).lower())
    if name is None or len(qubits) != count + int(base_gate.num_qubits):
        raise CircuitImportError("unsupported controlled gate: {}".format(operation.name))
    target_count = int(base_gate.num_qubits)
    controls = qubits[:count]
    targets = qubits[count:count + target_count]
    state = int(getattr(operation, "ctrl_state", (1 << count) - 1))
    control_values = [(qubit, bool((state >> index) & 1)) for index, qubit in enumerate(controls)]
    params = [float(value) for value in base_gate.params]
    return name, targets, control_values, params


def from_qiskit(quantum_circuit: Any) -> Circuit:
    """Convert a Qiskit QuantumCircuit into a validated QCI Circuit.

    QCI currently supports a deliberately small gate set. Unsupported
    instructions, classical conditions, and non-zero global phase are rejected.
    """
    if not hasattr(quantum_circuit, "data") or not hasattr(quantum_circuit, "qubits"):
        raise TypeError("quantum_circuit must be a Qiskit QuantumCircuit")

    global_phase = getattr(quantum_circuit, "global_phase", 0)
    try:
        if abs(float(global_phase)) > 1e-12:
            raise CircuitImportError("QCI does not currently represent global phase")
    except (TypeError, ValueError):
        if str(global_phase) not in ("0", "0.0"):
            raise CircuitImportError("symbolic global phase is not supported")

    result = Circuit(len(quantum_circuit.qubits), len(quantum_circuit.clbits))
    for index, instruction in enumerate(quantum_circuit.data):
        operation = instruction.operation if hasattr(instruction, "operation") else instruction[0]
        qargs = instruction.qubits if hasattr(instruction, "qubits") else instruction[1]
        cargs = instruction.clbits if hasattr(instruction, "clbits") else instruction[2]
        name = str(operation.name).lower()

        if getattr(operation, "condition", None) is not None:
            raise CircuitImportError("classically conditioned instruction at index {}".format(index))

        qubits = [_bit_index(quantum_circuit, bit) for bit in qargs]
        clbits = [_bit_index(quantum_circuit, bit) for bit in cargs]

        if name == "measure":
            if len(qubits) != 1 or len(clbits) != 1:
                raise CircuitImportError("measurement at index {} must map one qubit to one classical bit".format(index))
            result.measure(qubits[0], clbits[0])
        elif name == "reset":
            if len(qubits) != 1:
                raise CircuitImportError("reset at index {} must target one qubit".format(index))
            result.reset(qubits[0])
        elif name == "barrier":
            result.barrier(qubits)
        elif name in ("cx", "ccx", "mcx") or int(getattr(operation, "num_ctrl_qubits", 0) or 0):
            gate, targets, controls, params = _controlled_gate(operation, qubits)
            result.add_gate(gate, targets, params=params or None, controls=controls)
        else:
            gate = _GATE_NAMES.get(name)
            if gate is None:
                raise CircuitImportError("unsupported Qiskit instruction {!r} at index {}".format(name, index))
            expected = 2 if gate in ("CZ", "SWAP") else 1
            if len(qubits) != expected:
                raise CircuitImportError("instruction {!r} at index {} has unexpected qubit arity".format(name, index))
            result.add_gate(gate, qubits, params=[float(value) for value in operation.params] or None)

    result.validate()
    return result


def from_openqasm3(source: str) -> Circuit:
    """Import the QCI-compatible OpenQASM 3 subset using openqasm3-layer."""
    if not isinstance(source, str):
        raise TypeError("source must be a string")
    try:
        return _from_openqasm3(source)
    except ValueError as error:
        raise CircuitImportError(str(error)) from error


def to_openqasm3(circuit: Circuit) -> str:
    """Export a QCI Circuit to canonical OpenQASM 3 using openqasm3-layer."""
    if not isinstance(circuit, Circuit):
        raise TypeError("circuit must be a pyquosep.qci.Circuit")
    try:
        return _to_openqasm3(circuit)
    except ValueError as error:
        raise CircuitExportError(str(error)) from error


def circuit_from_dict(data: dict) -> Circuit:
    """Reconstruct a QCI Circuit from the JSON-compatible Circuit.to_dict()."""
    if not isinstance(data, dict):
        raise TypeError("data must be a dictionary")
    result = Circuit(int(data["num_qubits"]), int(data.get("num_clbits", 0)))
    for operation in data.get("operations", []):
        kind = operation["kind"]
        op_id = operation.get("op_id")
        if kind == "gate":
            gate = operation["gate"]
            gate = {"SDG": "Sdg", "TDG": "Tdg"}.get(gate, gate)
            result.add_gate(
                gate,
                [int(value) for value in operation["targets"]],
                params=[float(value) for value in operation.get("params", [])] or None,
                controls=[(int(q), bool(value)) for q, value in operation.get("controls", [])] or None,
                op_id=op_id,
            )
        elif kind == "measure":
            result.measure(int(operation["qubit"]), int(operation["target"]), op_id=op_id)
        elif kind == "reset":
            result.reset(int(operation["qubit"]), op_id=op_id)
        elif kind == "barrier":
            result.barrier([int(value) for value in operation.get("qubits", [])], op_id=op_id)
        else:
            raise CircuitImportError("unknown serialized operation kind: {}".format(kind))
    result.validate()
    return result


__all__ = ["CircuitExportError", "CircuitImportError", "circuit_from_dict", "from_openqasm3", "from_qiskit", "to_openqasm3"]

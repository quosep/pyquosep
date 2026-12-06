import pytest

from pyquosep.qci import Circuit, circuit_from_dict, from_openqasm3, from_qiskit


def test_native_circuit_dictionary_round_trip():
    circuit = Circuit(3, 2)
    circuit.add_gate("RZ", [2], params=[0.25], controls=[(0, False)])
    circuit.measure(2, 1)
    circuit.barrier([0, 1, 2])

    restored = circuit_from_dict(circuit.to_dict())

    assert restored.to_dict() == circuit.to_dict()


def test_from_qiskit_maps_supported_operations_and_classical_bits():
    qiskit = pytest.importorskip("qiskit")
    quantum_circuit = qiskit.QuantumCircuit(2, 1)
    quantum_circuit.h(0)
    quantum_circuit.cx(0, 1)
    quantum_circuit.measure(1, 0)

    circuit = from_qiskit(quantum_circuit)

    assert circuit.num_qubits == 2
    assert circuit.num_clbits == 1
    operations = circuit.to_dict()["operations"]
    assert operations[0]["gate"] == "H"
    assert operations[1]["gate"] == "X"
    assert operations[1]["controls"] == [(0, True)]
    assert operations[2]["kind"] == "measure"
    assert operations[2]["qubit"] == 1
    assert operations[2]["target"] == 0


def test_from_qiskit_preserves_negative_control_state():
    qiskit = pytest.importorskip("qiskit")
    from qiskit.circuit.library import XGate

    quantum_circuit = qiskit.QuantumCircuit(2)
    quantum_circuit.append(XGate().control(1, ctrl_state=0), [0, 1])

    circuit = from_qiskit(quantum_circuit)

    operation = circuit.to_dict()["operations"][0]
    assert operation["gate"] == "X"
    assert operation["targets"] == [1]
    assert operation["controls"] == [(0, False)]


def test_from_qiskit_rejects_unsupported_operations():
    qiskit = pytest.importorskip("qiskit")
    quantum_circuit = qiskit.QuantumCircuit(2)
    quantum_circuit.ccz(0, 1, 0) if hasattr(quantum_circuit, "ccz") else quantum_circuit.rccx(0, 1, 0)

    with pytest.raises(ValueError, match="unsupported"):
        from_qiskit(quantum_circuit)


def test_from_openqasm3_imports_bell_circuit():
    pytest.importorskip("qiskit")
    source = """
    OPENQASM 3.0;
    include "stdgates.inc";
    qubit[2] q;
    bit[2] c;
    h q[0];
    cx q[0], q[1];
    c[0] = measure q[0];
    c[1] = measure q[1];
    """

    circuit = from_openqasm3(source)

    assert circuit.num_qubits == 2
    assert circuit.num_clbits == 2
    assert circuit.operation_count == 4


def test_openqasm3_rejects_non_string_input():
    with pytest.raises(TypeError, match="source must be a string"):
        from_openqasm3(None)

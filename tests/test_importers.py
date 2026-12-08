import pytest

from pyquosep.qci import Circuit, circuit_from_dict, from_openqasm3, from_qiskit, to_openqasm3


def test_native_circuit_dictionary_round_trip():
    circuit = Circuit(3, 2)
    circuit.add_gate("RZ", [2], params=[0.25], controls=[(0, False)])
    circuit.measure(2, 1)
    circuit.barrier([0, 1, 2])

    restored = circuit_from_dict(circuit.to_dict())

    assert restored.to_dict() == circuit.to_dict()



def test_native_dictionary_round_trip_preserves_qci_metadata():
    data = {
        "qci_version": "0.4.0",
        "num_qubits": 2,
        "num_clbits": 1,
        "required_features": ["negative_controls"],
        "optional_features": ["barriers"],
        "operations": [
            {"kind": "gate", "gate": "X", "targets": [1], "params": [], "controls": [(0, False)], "op_id": "x-1"},
            {"kind": "measure", "qubit": 1, "target": 0, "op_id": "m-1"},
        ],
    }

    restored = circuit_from_dict(data)

    assert restored.to_dict() == data


def test_native_dictionary_deserializer_rejects_invalid_qci_circuit():
    with pytest.raises(ValueError, match="outside"):
        circuit_from_dict({
            "num_qubits": 1,
            "operations": [{"kind": "gate", "gate": "X", "targets": [1]}],
        })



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
    quantum_circuit.initialize([1, 0, 0, 0], [0, 1])

    with pytest.raises(ValueError, match="unsupported"):
        from_qiskit(quantum_circuit)


def test_from_openqasm3_imports_bell_circuit():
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


def test_openqasm3_layer_handles_controls_angles_reset_and_barriers():
    source = """
    OPENQASM 3.0;
    include "stdgates.inc";
    qubit[3] q;
    bit[1] c;
    h q[0];
    ctrl(2) @ x q[0], q[1], q[2];
    negctrl @ rz(2 * pi / 3) q[1], q[2];
    c[0] = measure q[2];
    reset q[1];
    barrier q;
    """
    circuit = from_openqasm3(source)
    operations = circuit.to_dict()["operations"]

    assert circuit.num_qubits == 3
    assert circuit.num_clbits == 1
    assert operations[1]["controls"] == [(0, True), (1, True)]
    assert operations[2]["controls"] == [(1, False)]
    assert abs(operations[2]["params"][0] - (2 * 3.141592653589793 / 3)) < 1e-12
    assert operations[4]["kind"] == "reset"
    assert operations[5]["kind"] == "barrier"


def test_openqasm3_export_import_round_trip():
    circuit = Circuit(3, 1)
    circuit.add_gate("H", [0])
    circuit.add_gate("X", [2], controls=[(0, True), (1, False)])
    circuit.add_gate("RZ", [2], params=[0.75], controls=[(1, False)])
    circuit.measure(2, 0)
    circuit.reset(1)
    circuit.barrier([0, 1, 2])

    source = to_openqasm3(circuit)
    restored = from_openqasm3(source)

    assert restored.to_dict() == circuit.to_dict()


def test_openqasm3_rejects_unsupported_dynamic_control_flow():
    source = "OPENQASM 3.0; qubit q; bit c; if (c) { x q; }"
    with pytest.raises(ValueError, match="unsupported"):
        from_openqasm3(source)

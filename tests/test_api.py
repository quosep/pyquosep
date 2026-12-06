import math

import pytest

from pyquosep import Circuit, run_stabilizer, run_statevector, run_trajectory


def test_bell_state_uses_qci_gate_semantics():
    circuit = Circuit(2)
    circuit.add_gate("H", [0])
    circuit.add_gate("X", [1], controls=[(0, True)])

    circuit.validate()
    state = run_statevector(circuit)

    assert len(state) == 4
    assert state[0] == pytest.approx((1 / math.sqrt(2), 0.0))
    assert state[3] == pytest.approx((1 / math.sqrt(2), 0.0))
    assert state[1] == pytest.approx((0.0, 0.0))
    assert state[2] == pytest.approx((0.0, 0.0))


def test_trajectory_returns_measurement_and_classical_register():
    circuit = Circuit(1, 1)
    circuit.add_gate("H", [0])
    circuit.measure(0, 0)

    state, classical_bits, measurements = run_trajectory(circuit, seed=17)

    assert len(state) == 2
    assert len(classical_bits) == 1
    assert len(measurements) == 1
    operation_index, qubit, target, value = measurements[0]
    assert (operation_index, qubit, target) == (1, 0, 0)
    assert classical_bits[0] is value


def test_stabilizer_backend_executes_clifford_circuit():
    circuit = Circuit(2, 1)
    circuit.add_gate("H", [0])
    circuit.add_gate("X", [1], controls=[(0, True)])
    circuit.measure(0, 0)

    classical_bits, measurements, generators = run_stabilizer(circuit, seed=23)

    assert len(classical_bits) == 1
    assert len(measurements) == 1
    assert len(generators) == 2


def test_qci_validation_errors_are_python_value_errors():
    circuit = Circuit(1)
    circuit.add_gate("X", [1])

    with pytest.raises(ValueError, match="outside"):
        circuit.validate()


def test_unknown_gate_is_rejected():
    circuit = Circuit(1)

    with pytest.raises(ValueError, match="unknown QCI gate"):
        circuit.add_gate("TOFFOLI", [0])

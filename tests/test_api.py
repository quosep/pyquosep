import math

import pytest

from pyquosep.qci import Circuit
from pyquosep.qsim import run_stabilizer, run_statevector, run_trajectory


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



def test_planner_selects_statevector_for_statevector_mode():
    from pyquosep.qplanner import plan_execution

    circuit = Circuit(1)
    circuit.add_gate("H", [0])

    plan = plan_execution(circuit, mode="statevector", seed=7)

    assert plan.backend == "cpu.statevector"
    assert plan.mode == "statevector"
    assert plan.seed == 7
    assert plan.selection == "automatic"
    assert plan.reason == "statevector_mode"
    assert plan.rejected_candidates == []
    assert plan.profile.num_qubits == 1
    assert plan.profile.gate_count == 1
    assert plan.profile.gate_counts == [("H", 1)]


def test_planner_prefers_stabilizer_then_falls_back_for_non_clifford():
    from pyquosep.qplanner import plan_execution

    clifford = Circuit(2)
    clifford.add_gate("H", [0])
    clifford.add_gate("CZ", [0, 1])

    stabilizer_plan = plan_execution(clifford, mode="trajectory", seed=9)
    assert stabilizer_plan.backend == "cpu.stabilizer"
    assert stabilizer_plan.reason == "stabilizer_preferred_for_trajectory"
    assert stabilizer_plan.profile.is_clifford is True

    non_clifford = Circuit(1)
    non_clifford.add_gate("T", [0])

    fallback_plan = plan_execution(non_clifford, mode="trajectory", seed=9)
    assert fallback_plan.backend == "cpu.statevector"
    assert fallback_plan.reason == "statevector_trajectory_fallback"
    assert fallback_plan.rejected_candidates[0][0] == "cpu.stabilizer"
    assert fallback_plan.rejected_candidates[0][1] == "UnsupportedGate"


def test_planner_explicit_backend_never_falls_back():
    from pyquosep.qplanner import plan_execution

    circuit = Circuit(1)
    circuit.add_gate("T", [0])

    with pytest.raises(ValueError, match="explicit backend"):
        plan_execution(circuit, mode="trajectory", backend="cpu.stabilizer")


def test_planner_preserves_shot_request_shape_and_seed():
    from pyquosep.qplanner import plan_execution

    circuit = Circuit(1, 1)
    circuit.measure(0, 0)

    plan = plan_execution(
        circuit,
        mode="shots",
        seed=123,
        shots=64,
        output="aggregated_counts",
    )

    assert plan.backend == "cpu.stabilizer"
    assert plan.mode == "shots"
    assert plan.seed == 123
    assert plan.shots == 64
    assert plan.shot_output == "aggregated_counts"
    assert plan.selection == "automatic"


def test_planner_rejects_ambiguous_or_invalid_requests():
    from pyquosep.qplanner import plan_execution

    circuit = Circuit(1)

    with pytest.raises(ValueError, match="shots is required"):
        plan_execution(circuit, mode="shots")

    with pytest.raises(ValueError, match="mode must be"):
        plan_execution(circuit, mode="automatic")

    with pytest.raises(ValueError, match="invalid backend identifier"):
        plan_execution(circuit, backend="not-a-namespaced-id")



def test_component_apis_are_not_reexported_from_package_root():
    import pyquosep

    assert isinstance(pyquosep.__version__, str)
    assert not hasattr(pyquosep, "Circuit")
    assert not hasattr(pyquosep, "run_statevector")
    assert not hasattr(pyquosep, "plan_execution")

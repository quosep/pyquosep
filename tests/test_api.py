import math

import pytest

from pyquosep.qci import Circuit
from pyquosep.qsim import run_stabilizer, run_statevector, run_trajectory
from pyquosep.qplanner import plan_execution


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
    circuit = Circuit(1)
    circuit.add_gate("T", [0])

    with pytest.raises(ValueError, match="explicit backend"):
        plan_execution(circuit, mode="trajectory", backend="cpu.stabilizer")


def test_planner_preserves_shot_request_shape_and_seed():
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



def test_qshrink_reduces_circuit_with_caller_owned_oracle():
    from pyquosep.qshrink import shrink

    circuit = Circuit(1)
    circuit.add_gate("H", [0])
    circuit.add_gate("T", [0])

    calls = []

    def oracle(candidate):
        calls.append(candidate.operation_count)
        return "fail" if candidate.operation_count >= 1 else "pass"

    result = shrink(circuit, oracle)

    assert result.status == "one_minimal"
    assert result.baseline_outcome == "fail"
    assert result.final_outcome == "fail"
    assert result.final_operation_count == 1
    assert result.oracle_calls == len(calls)
    assert result.algorithm_version > 0
    assert len(result.final_fingerprint) == 64


def test_qshrink_preserves_inconclusive_as_distinct_outcome():
    from pyquosep.qshrink import shrink

    circuit = Circuit(1)
    circuit.add_gate("X", [0])

    result = shrink(circuit, lambda candidate: ("inconclusive", "backend unavailable"))

    assert result.status == "baseline_inconclusive"
    assert result.baseline_outcome == "inconclusive:backend unavailable"
    assert result.termination_reason == "baseline_inconclusive"


def test_qshrink_propagates_python_oracle_exception():
    from pyquosep.qshrink import shrink

    circuit = Circuit(1)

    def oracle(candidate):
        raise RuntimeError("oracle failure")

    with pytest.raises(RuntimeError, match="oracle failure"):
        shrink(circuit, oracle)


def test_qshrink_rejects_invalid_time_budget():
    from pyquosep.qshrink import shrink

    with pytest.raises(ValueError, match="finite and non-negative"):
        shrink(Circuit(1), lambda candidate: "fail", wall_time_limit_seconds=-1)


def test_qshrink_proof_rewrite_scan_returns_catalog_candidates():
    from pyquosep.qshrink import proof_rewrite_candidates

    circuit = Circuit(1)
    circuit.add_gate("X", [0])
    circuit.add_gate("X", [0])

    scan = proof_rewrite_candidates(circuit)

    assert scan.context_status == "verified"
    assert len(scan.candidates) == 1
    candidate = scan.candidates[0]
    assert candidate.source_indices == [0, 1]
    assert candidate.rule_id == "PauliXInvolution"
    assert candidate.qproof_version == "0.2.0"
    assert candidate.theorem_ref
    assert candidate.context_theorem_ref
    assert candidate.replacement.operation_count == 1


def test_qshrink_proof_rewrite_scan_reports_unsupported_context():
    from pyquosep.qshrink import proof_rewrite_candidates

    circuit = Circuit(1, 1)
    circuit.measure(0, 0)

    scan = proof_rewrite_candidates(circuit)

    assert scan.context_status == "unavailable"
    assert scan.candidates == []


def test_qshrink_causal_cone_analysis_and_reduction():
    from pyquosep.qshrink import CausalConeOutputs, analyze_causal_cone

    circuit = Circuit(2)
    circuit.add_gate("H", [0])
    circuit.add_gate("X", [1])

    cone = analyze_causal_cone(circuit, CausalConeOutputs(qubits=[0]))

    assert cone.complete is True
    assert cone.operations == [0]
    assert cone.qubits == [0]
    assert cone.clbits == []
    assert cone.contains_operation(0)
    assert not cone.contains_operation(1)
    assert cone.reduced_circuit(circuit).operation_count == 1


def test_qshrink_shrink_with_causal_cone_calls_existing_rust_api():
    from pyquosep.qshrink import CausalConeOutputs, shrink_with_causal_cone

    circuit = Circuit(2)
    circuit.add_gate("H", [0])
    circuit.add_gate("X", [1])

    result = shrink_with_causal_cone(
        circuit,
        CausalConeOutputs(qubits=[0]),
        lambda candidate: "fail" if candidate.operation_count >= 1 else "pass",
    )

    assert result.status == "one_minimal"
    assert result.final_operation_count == 1
    assert result.trace[0].reduction == "baseline"
    assert any(entry.reduction == "causal_cone" and entry.accepted for entry in result.trace)


def test_qshrink_shrink_with_causal_cone_propagates_oracle_exception():
    from pyquosep.qshrink import CausalConeOutputs, shrink_with_causal_cone

    def oracle(candidate):
        raise RuntimeError("cone oracle failure")

    with pytest.raises(RuntimeError, match="cone oracle failure"):
        shrink_with_causal_cone(Circuit(1), CausalConeOutputs(qubits=[0]), oracle)


def test_qshrink_causal_cone_validates_output_indices():
    from pyquosep.qshrink import CausalConeOutputs, analyze_causal_cone

    with pytest.raises(ValueError, match="outside"):
        analyze_causal_cone(Circuit(1), CausalConeOutputs(qubits=[1]))


def test_qshrink_exposes_trace_and_proof_context_metadata():
    from pyquosep.qshrink import shrink

    circuit = Circuit(1)
    circuit.add_gate("X", [0])
    circuit.add_gate("X", [0])

    result = shrink(
        circuit,
        lambda candidate: "fail",
        operation_deletion=False,
        unused_qubit_removal=False,
        proof_rewrites=True,
    )

    assert result.status == "one_minimal"
    assert result.proof_context_status == "verified"
    assert result.qproof_version
    assert result.qproof_source_revision
    assert result.trace
    assert result.trace[0].reduction == "baseline"
    assert result.trace[0].outcome == "fail"
    assert result.trace[0].accepted is True
    assert result.trace[0].candidate_fingerprint == result.original_fingerprint

    no_trace = shrink(circuit, lambda candidate: "fail", trace=False)
    assert no_trace.trace == []



def test_qshrink_exposes_version_constants_and_stable_circuit_fingerprint():
    from pyquosep.qshrink import (
        FINGERPRINT_VERSION,
        QPROOF_SOURCE_REVISION,
        QPROOF_VERSION,
        SHRINK_ALGORITHM_VERSION,
        circuit_fingerprint,
    )

    circuit = Circuit(1)
    circuit.add_gate("H", [0])

    fingerprint = circuit_fingerprint(circuit)
    assert len(fingerprint) == 64
    assert fingerprint == circuit_fingerprint(circuit)
    assert FINGERPRINT_VERSION > 0
    assert SHRINK_ALGORITHM_VERSION > 0
    assert QPROOF_VERSION == "0.2.0"
    assert len(QPROOF_SOURCE_REVISION) == 40


def test_qshrink_allows_unlimited_oracle_call_budget():
    from pyquosep.qshrink import shrink

    circuit = Circuit(1)
    circuit.add_gate("X", [0])
    circuit.add_gate("Z", [0])

    result = shrink(circuit, lambda candidate: "fail", max_oracle_calls=None)

    assert result.status == "one_minimal"
    assert result.oracle_calls > 0



def test_qshrink_accepts_and_validates_oracle_metadata():
    from pyquosep.qshrink import OracleMetadata, shrink

    metadata = OracleMetadata(
        "local-regression-suite",
        "2.4.1",
        configuration_fingerprint=bytes(range(32)),
    )
    assert metadata.id == "local-regression-suite"
    assert metadata.version == "2.4.1"
    assert metadata.configuration_fingerprint == bytes(range(32))

    circuit = Circuit(1)
    result = shrink(
        circuit,
        lambda candidate: "fail",
        oracle_metadata=metadata,
    )
    assert result.status == "one_minimal"
    assert result.oracle_metadata.id == metadata.id
    assert result.oracle_metadata.version == metadata.version
    assert result.oracle_metadata.configuration_fingerprint == bytes(range(32))

    with pytest.raises(ValueError, match="exactly 32 bytes"):
        OracleMetadata("suite", "1", configuration_fingerprint=b"short")


def test_qreport_renders_structured_report_to_all_formats():
    from pyquosep.qreport import (
        Report,
        ReportProvenance,
        Section,
        Table,
        render_csv,
        render_html,
        render_json,
        render_latex,
    )

    report = Report(
        "Experiment & results",
        authors=["Researcher"],
        abstract_text="A reproducible sample.",
    )
    section = Section("Execution summary")
    section.add_paragraph("The circuit completed.")
    section.add_bullet_list(["Statevector", "Seeded trajectory"])
    section.add_table(Table(["Metric", "Value"], [["Qubits", "2"]]))
    report.add_section(section)
    report.set_provenance(
        ReportProvenance(
            quosep_version="0.1.0",
            random_seed=23,
            component_revisions=[("QCI", "revision")],
        )
    )

    latex = render_latex(report)
    html = render_html(report)
    document = render_json(report)
    csv = render_csv(report)

    assert r"Experiment \& results" in latex
    assert "Execution summary" in html
    assert "Experiment &amp; results" in html
    assert '"schema": "quosep.qreport"' in document
    assert '"schema_version": 1' in document
    assert "Statevector" in csv
    assert report.section_count == 1
    assert report.has_provenance


def test_qreport_builds_structural_report_from_qci_circuit():
    from pyquosep.qreport import analyze_circuit, circuit_report, render_latex

    circuit = Circuit(2)
    circuit.add_gate("H", [0])
    circuit.add_gate("X", [1], controls=[(0, True)])

    metrics = analyze_circuit(circuit)
    assert metrics.num_qubits == 2
    assert metrics.operation_count == 2
    assert metrics.gate_count == 2
    assert metrics.circuit_depth == 2
    assert metrics.critical_path_operation_indices == [0, 1]
    assert metrics.per_qubit_operation_counts == [2, 1]

    report = circuit_report(circuit)
    latex = render_latex(report)
    assert report.title == "Quosep circuit structure report"
    assert "Circuit summary" in latex
    assert "Gate distribution" in latex


def test_qreport_validates_latex_configuration_and_circuit_input():
    from pyquosep.qreport import Report, analyze_circuit, render_latex

    with pytest.raises(ValueError, match="notation must be"):
        render_latex(Report("Test"), notation="unsupported")

    invalid = Circuit(1)
    invalid.add_gate("X", [1])
    with pytest.raises(ValueError, match="invalid QCI circuit"):
        analyze_circuit(invalid)


def test_parallel_executes_independent_statevector_jobs_in_input_order():
    from pyquosep.parallel import ExecutionJob, ParallelExecutor

    circuits = [Circuit(1), Circuit(1), Circuit(1)]
    for circuit in circuits:
        circuit.add_gate("H", [0])
    jobs = [
        ExecutionJob(index, circuit, mode="statevector", seed=index)
        for index, circuit in enumerate(circuits)
    ]

    executor = ParallelExecutor(max_parallelism=2)
    results = executor.execute(jobs, backend="cpu.statevector")

    assert executor.max_parallelism == 2
    assert [result.id for result in results] == [0, 1, 2]
    assert [result.status for result in results] == ["completed"] * 3
    assert all(result.output["kind"] == "statevector" for result in results)
    assert results[0].output["data"][0] == pytest.approx((1 / math.sqrt(2), 0.0))


def test_parallel_keeps_job_errors_isolated():
    from pyquosep.parallel import ExecutionJob, ParallelExecutor

    valid = Circuit(1)
    valid.add_gate("H", [0])
    invalid = Circuit(1)
    invalid.add_gate("X", [1])
    results = ParallelExecutor(2).execute(
        [
            ExecutionJob(10, valid, mode="statevector"),
            ExecutionJob(11, invalid, mode="statevector"),
            ExecutionJob(12, valid, mode="statevector"),
        ],
        backend="cpu.statevector",
    )

    assert [result.status for result in results] == ["completed", "error", "completed"]
    assert results[1].output is None
    assert "outside" in results[1].error


def test_parallel_rejects_duplicate_job_ids_before_execution():
    from pyquosep.parallel import ExecutionJob, ParallelExecutor

    circuit = Circuit(1)
    jobs = [
        ExecutionJob(7, circuit, mode="statevector"),
        ExecutionJob(7, circuit, mode="statevector"),
    ]
    with pytest.raises(ValueError, match="duplicate job identifier"):
        ParallelExecutor(2).execute(jobs, backend="cpu.statevector")


def test_parallel_cancellation_is_cooperative_and_shared():
    from pyquosep.parallel import CancellationToken, ExecutionJob, ParallelExecutor

    token = CancellationToken()
    token.cancel()
    assert token.is_cancelled

    circuit = Circuit(1)
    results = ParallelExecutor(2).execute(
        [ExecutionJob(1, circuit, mode="statevector")],
        backend="cpu.statevector",
        cancellation=token,
    )
    assert results[0].status == "cancelled"
    assert results[0].output is None


def test_parallel_validates_worker_count_backend_and_job_request():
    from pyquosep.parallel import ExecutionJob, ParallelExecutor

    with pytest.raises(ValueError, match="greater than zero"):
        ParallelExecutor(0)

    with pytest.raises(ValueError, match="backend must be"):
        ParallelExecutor(1).execute([], backend="auto")

    with pytest.raises(ValueError, match="shots is required"):
        ExecutionJob(1, Circuit(1), mode="shots")



def test_qdb_persists_records_artifacts_and_versioned_exports(tmp_path):
    from pyquosep.qdb import Database

    database = Database(tmp_path / "research.db")
    imported = None
    try:
        experiment = database.create_experiment(
            "Bell-state study",
            description="QDB Python integration",
        )
        run = database.create_run(
            experiment["id"],
            config={"backend": "cpu.statevector", "seed": 17},
        )
        event = database.append_event(
            run["id"],
            "execution.started",
            {"component": "pyquosep"},
        )
        assert event["sequence"] == 1

        result = database.store_result(
            run["id"],
            "measurement",
            {"probabilities": {"00": 0.5, "11": 0.5}},
        )
        assert result["payload"]["probabilities"]["00"] == 0.5

        report = database.store_report(
            run["id"],
            "quosep.qreport",
            1,
            "json",
            {"title": "Bell experiment"},
        )
        assert report["schema_id"] == "quosep.qreport"

        artifact = database.store_artifact(
            run["id"],
            "trace.bin",
            "application/octet-stream",
            b"qdb artifact",
        )
        assert database.artifact_data(artifact["id"]) == b"qdb artifact"
        integrity = database.verify_artifact(artifact["id"])
        assert integrity["size_matches"] is True
        assert integrity["checksum_matches"] is True

        assert len(database.events(run["id"])) == 1
        assert len(database.results_named(run["id"], "measurement")) == 1
        assert len(database.reports(run["id"])) == 1
        assert len(database.artifacts(run["id"])) == 1
        assert database.runs(experiment["id"], status="running")[0]["id"] == run["id"]

        database.complete_run(run["id"])
        snapshot = database.experiment_snapshot(experiment["id"])
        assert snapshot["experiment"]["id"] == experiment["id"]
        assert snapshot["runs"][0]["run"]["status"] == "completed"

        exported = database.export_experiment_json(experiment["id"])
        imported = Database(tmp_path / "imported.db")
        restored = imported.import_experiment_json(exported)
        assert restored["id"] == experiment["id"]
        restored_snapshot = imported.experiment_snapshot(experiment["id"])
        assert restored_snapshot["runs"][0]["artifacts"][0]["name"] == "trace.bin"
        assert imported.artifact_data(artifact["id"]) == b"qdb artifact"

        health = database.health_check()
        assert health["integrity_messages"] == ["ok"]
        assert health["schema_version"] >= 1
    finally:
        if imported is not None:
            imported.close()
        database.close()


def test_qdb_validates_configuration_and_checkpoint_modes(tmp_path):
    from pyquosep.qdb import Database

    with pytest.raises(ValueError, match="max_connections"):
        Database(tmp_path / "invalid.db", max_connections=0)

    database = Database(tmp_path / "valid.db")
    try:
        with pytest.raises(ValueError, match="mode must be"):
            database.checkpoint_wal("invalid")
        checkpoint = database.checkpoint_wal("passive")
        assert "busy" in checkpoint
        assert "log_frames" in checkpoint
        assert "checkpointed_frames" in checkpoint
    finally:
        database.close()



def test_qdb_persists_records_artifacts_and_versioned_exports(tmp_path):
    from pyquosep.qdb import Database

    database = Database(tmp_path / "research.db")
    imported = None
    try:
        experiment = database.create_experiment(
            "Bell-state study",
            description="QDB Python integration",
        )
        run = database.create_run(
            experiment["id"],
            config={"backend": "cpu.statevector", "seed": 17},
        )
        event = database.append_event(
            run["id"],
            "execution.started",
            {"component": "pyquosep"},
        )
        assert event["sequence"] == 1

        result = database.store_result(
            run["id"],
            "measurement",
            {"probabilities": {"00": 0.5, "11": 0.5}},
        )
        assert result["payload"]["probabilities"]["00"] == 0.5

        report = database.store_report(
            run["id"],
            "quosep.qreport",
            1,
            "json",
            {"title": "Bell experiment"},
        )
        assert report["schema_id"] == "quosep.qreport"

        artifact = database.store_artifact(
            run["id"],
            "trace.bin",
            "application/octet-stream",
            b"qdb artifact",
        )
        assert database.artifact_data(artifact["id"]) == b"qdb artifact"
        integrity = database.verify_artifact(artifact["id"])
        assert integrity["size_matches"] is True
        assert integrity["checksum_matches"] is True

        assert len(database.events(run["id"])) == 1
        assert len(database.results_named(run["id"], "measurement")) == 1
        assert len(database.reports(run["id"])) == 1
        assert len(database.artifacts(run["id"])) == 1
        assert database.runs(experiment["id"], status="running")[0]["id"] == run["id"]

        database.complete_run(run["id"])
        snapshot = database.experiment_snapshot(experiment["id"])
        assert snapshot["experiment"]["id"] == experiment["id"]
        assert snapshot["runs"][0]["run"]["status"] == "completed"

        exported = database.export_experiment_json(experiment["id"])
        imported = Database(tmp_path / "imported.db")
        restored = imported.import_experiment_json(exported)
        assert restored["id"] == experiment["id"]
        restored_snapshot = imported.experiment_snapshot(experiment["id"])
        assert restored_snapshot["runs"][0]["artifacts"][0]["name"] == "trace.bin"
        assert imported.artifact_data(artifact["id"]) == b"qdb artifact"

        health = database.health_check()
        assert health["integrity_messages"] == ["ok"]
        assert health["schema_version"] >= 1
    finally:
        if imported is not None:
            imported.close()
        database.close()


def test_qdb_validates_configuration_and_checkpoint_modes(tmp_path):
    from pyquosep.qdb import Database

    with pytest.raises(ValueError, match="max_connections"):
        Database(tmp_path / "invalid.db", max_connections=0)

    database = Database(tmp_path / "valid.db")
    try:
        with pytest.raises(ValueError, match="mode must be"):
            database.checkpoint_wal("invalid")
        checkpoint = database.checkpoint_wal("passive")
        assert "busy" in checkpoint
        assert "log_frames" in checkpoint
        assert "checkpointed_frames" in checkpoint
    finally:
        database.close()

from pyquosep.qdb import Database
from pyquosep.qexperiment import (
    Experiment,
    QDB_RESULT_NAME,
    QEXPERIMENT_VERSION,
    load_snapshot,
    restore_snapshot,
    store_snapshot,
)


def paired_experiment():
    return Experiment({
        "id": "latency-study",
        "question": "Does the candidate reduce latency?",
        "hypothesis": "The candidate is faster.",
        "arms": [
            {"id": "control", "name": "Control", "role": "Control", "configuration": "baseline"},
            {"id": "candidate", "name": "Candidate", "role": "Candidate", "configuration": "optimized"},
        ],
        "workloads": [{"id": "w1", "fingerprint": "sha256:workload", "generator": None, "parameters": {}}],
        "environments": [{
            "id": "env1", "host": "test-host", "operating_system": "Linux",
            "runtime": None, "compiler": None, "device": None,
            "dependency_revisions": {}, "resource_limits": {},
        }],
        "trials": [
            {"id": "control-1", "arm_id": "control", "workload_id": "w1", "environment_id": "env1",
             "seed": 7, "run_order": 1, "replicate": 1, "kind": "Measurement"},
            {"id": "candidate-1", "arm_id": "candidate", "workload_id": "w1", "environment_id": "env1",
             "seed": 7, "run_order": 2, "replicate": 1, "kind": "Measurement"},
        ],
        "observations": [
            {"id": "obs-control", "trial_id": "control-1",
             "metrics": [{"name": "latency", "value": 12.0, "unit": "ms"}],
             "correctness": "Passed", "execution_status": "completed", "artifact_refs": []},
            {"id": "obs-candidate", "trial_id": "candidate-1",
             "metrics": [{"name": "latency", "value": 9.0, "unit": "ms"}],
             "correctness": "Passed", "execution_status": "completed", "artifact_refs": []},
        ],
        "comparisons": [{
            "id": "before-after", "kind": "Paired",
            "arm_ids": ["control", "candidate"], "metric_names": ["latency"],
        }],
        "analysis_plan": {
            "method": "descriptive", "confidence_level_basis_points": 9500,
            "include_warmups": False, "excluded_trial_ids": [],
        },
        "provenance": {"source": "pyquosep-test"},
    })


def test_qexperiment_validation_json_and_analysis():
    experiment = paired_experiment()
    assert experiment.id == "latency-study"
    assert experiment.qexperiment_version == QEXPERIMENT_VERSION
    summary = experiment.summarize("latency", "candidate")
    assert summary["count"] == 1
    assert summary["mean"] == 9.0
    paired = experiment.paired_summary("before-after", "candidate", "latency")
    assert paired["matched_pairs"] == 1
    assert paired["control_minus_treatment"]["mean"] == 3.0

    restored = Experiment.from_json(experiment.to_json())
    assert restored.to_dict() == experiment.to_dict()
    payload = experiment.to_qdb_payload()
    assert payload["format"] == "quosep.qexperiment"
    assert restore_snapshot(payload).to_dict() == experiment.to_dict()


def test_qexperiment_qdb_snapshot_round_trip(tmp_path):
    db = Database(tmp_path / "qexperiment.db")
    try:
        container = db.create_experiment("QExperiment persistence test", "QExperiment QDB snapshot integration test")
        run = db.create_run(container["id"])
        experiment = paired_experiment()
        record = store_snapshot(db, run["id"], experiment)
        assert record["name"] == QDB_RESULT_NAME

        loaded = load_snapshot(db, run["id"], record["id"])
        assert loaded.to_dict() == experiment.to_dict()
    finally:
        db.close()


def test_qexperiment_rejects_invalid_model():
    data = paired_experiment().to_dict()
    data["id"] = ""
    try:
        Experiment(data)
    except ValueError:
        pass
    else:
        raise AssertionError("invalid experiment ID must be rejected")

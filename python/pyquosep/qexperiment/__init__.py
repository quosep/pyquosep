"""QExperiment protocol validation, analysis, and QDB persistence helpers."""

from typing import Any, Dict

from .._native import Experiment, QEXPERIMENT_VERSION, QDB_RESULT_NAME

__all__ = [
    "Experiment",
    "QDB_RESULT_NAME",
    "QEXPERIMENT_VERSION",
    "load_snapshot",
    "restore_snapshot",
    "store_snapshot",
]


def store_snapshot(database: Any, run_id: str, experiment: Experiment) -> Dict[str, Any]:
    """Append a validated QExperiment document to an existing QDB run."""
    if not isinstance(experiment, Experiment):
        raise TypeError("experiment must be a pyquosep.qexperiment.Experiment")
    return database.store_result(run_id, QDB_RESULT_NAME, experiment.to_qdb_payload())


def restore_snapshot(payload: Any) -> Experiment:
    """Restore and validate a QExperiment document payload."""
    return Experiment.from_qdb_payload(payload)


def load_snapshot(database: Any, run_id: str, result_id: str) -> Experiment:
    """Load one exact QExperiment snapshot by its QDB result-record ID."""
    matches = [
        record
        for record in database.results_named(run_id, QDB_RESULT_NAME)
        if record.get("id") == result_id
    ]
    if not matches:
        raise LookupError(f"QExperiment snapshot {result_id!r} was not found in run {run_id!r}")
    return restore_snapshot(matches[0]["payload"])

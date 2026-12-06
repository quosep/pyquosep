"""pytest integration for failure-preserving QShrink regression artifacts."""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional

import pytest

from .qshrink import shrink


def pytest_addoption(parser):
    group = parser.getgroup("pyquosep")
    group.addoption(
        "--qci-regression-dir",
        action="store",
        default="qci-regressions",
        help="directory for minimized QCI regression artifacts",
    )


@pytest.fixture
def qci_regression(request):
    """Register a circuit and failure oracle for shrinking if this test fails.

    Example:
        qci_regression(circuit, lambda candidate: "fail" if reproduces(candidate) else "pass")
    """
    registrations: List[Dict[str, Any]] = getattr(request.node, "_pyquosep_regressions", [])
    request.node._pyquosep_regressions = registrations

    def register(circuit, failure_oracle: Callable, *, name: Optional[str] = None, **shrink_options):
        if not callable(failure_oracle):
            raise TypeError("failure_oracle must be callable")
        if not callable(getattr(circuit, "to_dict", None)):
            raise TypeError("circuit must be a pyquosep Circuit with to_dict() support")
        registrations.append({
            "circuit": circuit,
            "oracle": failure_oracle,
            "name": name,
            "options": dict(shrink_options),
        })
        return circuit

    return register


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_makereport(item, call):
    outcome = yield
    report = outcome.get_result()
    if report.when != "call" or not report.failed:
        return

    registrations = getattr(item, "_pyquosep_regressions", ())
    if not registrations:
        return

    output_dir = Path(item.config.getoption("--qci-regression-dir"))
    output_dir.mkdir(parents=True, exist_ok=True)
    slug = re.sub(r"[^A-Za-z0-9_.-]+", "-", item.nodeid).strip("-") or "failed-test"

    for index, registration in enumerate(registrations, start=1):
        try:
            result = shrink(
                registration["circuit"],
                registration["oracle"],
                **registration["options"]
            )
            payload = {
                "schema": "quosep.pyquosep.regression",
                "schema_version": 1,
                "test_nodeid": item.nodeid,
                "name": registration["name"],
                "shrink": {
                    "status": result.status,
                    "termination_reason": result.termination_reason,
                    "original_fingerprint": result.original_fingerprint,
                    "final_fingerprint": result.final_fingerprint,
                    "original_operation_count": result.original_operation_count,
                    "final_operation_count": result.final_operation_count,
                    "oracle_calls": result.oracle_calls,
                    "algorithm_version": result.algorithm_version,
                    "fingerprint_version": result.fingerprint_version,
                },
                "circuit": result.circuit.to_dict(),
            }
            stem = "{}-{}".format(slug, index)
            artifact = output_dir / (stem + ".qci.json")
            artifact.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
            item.warn(pytest.PytestWarning("QCI minimized regression saved to {}".format(artifact)))
        except Exception as error:
            item.warn(pytest.PytestWarning("QCI regression shrinking failed: {}".format(error)))

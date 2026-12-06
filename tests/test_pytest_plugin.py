import json

import pytest


def test_failed_test_writes_minimized_circuit_and_regression_test(pytester):
    pytester.makepyfile(
        test_example="""
from pyquosep.qci import Circuit


def failure_oracle(candidate):
    return "fail" if candidate.operation_count >= 1 else "pass"


def test_registered_circuit_fails(qci_regression):
    circuit = Circuit(1)
    circuit.add_gate("H", [0])
    circuit.add_gate("T", [0])
    qci_regression(circuit, failure_oracle, name="sample")
    assert False, "intentional failure to exercise the pytest plugin"
"""
    )

    result = pytester.runpytest(
        "-q",
        "--qci-regression-dir=regressions",
        "test_example.py",
    )

    result.assert_outcomes(failed=1)
    output_dir = pytester.path / "regressions"
    artifacts = list(output_dir.glob("*.qci.json"))
    regression_tests = list(output_dir.glob("test_*_regression.py"))

    assert len(artifacts) == 1
    assert len(regression_tests) == 1
    payload = json.loads(artifacts[0].read_text(encoding="utf-8"))
    assert payload["schema"] == "quosep.pyquosep.regression"\n    assert payload["shrink"]["final_outcome"] == "fail"
    assert len(payload["circuit"]["operations"]) == 1

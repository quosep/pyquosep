"""QReport structured report construction and export APIs."""

from .._native import (
    CircuitCell,
    CircuitDiagram,
    CircuitMetrics,
    Report,
    ReportProvenance,
    QREPORT_SCHEMA_ID,
    QREPORT_VERSION,
    Section,
    Table,
    analyze_circuit,
    circuit_report,
    render_csv,
    render_html,
    render_json,
    render_latex,
)

__all__ = [
    "CircuitCell",
    "CircuitDiagram",
    "CircuitMetrics",
    "Report",
    "ReportProvenance",
    "QREPORT_SCHEMA_ID",
    "QREPORT_VERSION",
    "Section",
    "Table",
    "analyze_circuit",
    "circuit_report",
    "render_csv",
    "render_html",
    "render_json",
    "render_latex",
]

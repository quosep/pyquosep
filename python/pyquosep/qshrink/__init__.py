"""QShrink reduction, causal analysis, and proof-backed candidate APIs."""

from .._native import (
    CausalCone,
    CausalConeOutputs,
    ProofRewriteCandidate,
    ProofRewriteScan,
    ShrinkResult,
    ShrinkTraceEntry,
    analyze_causal_cone,
    proof_rewrite_candidates,
    shrink,
)

__all__ = [
    "CausalCone",
    "CausalConeOutputs",
    "ProofRewriteCandidate",
    "ProofRewriteScan",
    "ShrinkResult",
    "ShrinkTraceEntry",
    "analyze_causal_cone",
    "proof_rewrite_candidates",
    "shrink",
]

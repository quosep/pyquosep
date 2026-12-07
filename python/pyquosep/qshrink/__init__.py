"""QShrink reduction, causal analysis, and proof-backed candidate APIs."""

from .._native import (
    CausalCone,
    OracleMetadata,
    FINGERPRINT_VERSION,
    QPROOF_VERSION,
    QPROOF_SOURCE_REVISION,
    SHRINK_ALGORITHM_VERSION,
    CausalConeOutputs,
    ProofRewriteCandidate,
    ProofRewriteScan,
    ShrinkResult,
    ShrinkTraceEntry,
    analyze_causal_cone,
    circuit_fingerprint,
    proof_rewrite_candidates,
    shrink,
    shrink_with_causal_cone,
)

__all__ = [
    "CausalCone",
    "OracleMetadata",
    "FINGERPRINT_VERSION",
    "QPROOF_VERSION",
    "QPROOF_SOURCE_REVISION",
    "SHRINK_ALGORITHM_VERSION",
    "CausalConeOutputs",
    "ProofRewriteCandidate",
    "ProofRewriteScan",
    "ShrinkResult",
    "ShrinkTraceEntry",
    "analyze_causal_cone",
    "circuit_fingerprint",
    "proof_rewrite_candidates",
    "shrink",
    "shrink_with_causal_cone",
]

"""Combined case definitions for the adopter-v2 realistic-adopter corpus.

32 distinct cases across Rust, Go, and Node fixture repositories. The per-
language case lists live in adopter_v2_cases_rust_go.py and
adopter_v2_cases_node.py to stay under the 500 LOC ceiling.
"""

from adopter_v2_cases_rust_go import rust_cases, go_cases
from adopter_v2_cases_node import node_cases


def build_cases():
    """Return the 32-case list for adopter-v2.json."""
    return rust_cases() + go_cases() + node_cases()

"""Rust and Go case definitions for the adopter-v2 corpus (20 cases).

Split from adopter_v2_cases.py to stay under the 500 LOC ceiling.
Rust cases use the v2 baseline (RUST_SINK_V2 with stub methods).
"""

from adopter_templates_rust import RUST_FORMAT
from adopter_templates_rust_fixed import RUST_FORMAT_EDIT
from adopter_templates_rust_v2 import (
    RUST_LIB_V2,
    RUST_SINK_FIXED_CAPACITY,
    RUST_SINK_FIXED_FORMAT_V2,
    RUST_SINK_FIXED_THRESHOLD,
    RUST_SINK_NO_FLUSH,
)
from adopter_templates_go_fixed import (
    GO_HANDLER_FIXED_VALIDATE,
    GO_HANDLER_FIXED_TRIM,
    GO_HANDLER_FIXED_GET,
    GO_HANDLER_FIXED_DELETE,
    GO_HANDLER_FIXED_CONTENT_TYPE,
    GO_ROUTER_FIXED_405,
    GO_MAIN_FIXED_ROUTES,
)


def _strip(text):
    return text[1:] if text.startswith("\n") else text


def rust_cases():
    return [
        {
            "id": "adopter-rust-multifile-bugfix",
            "kind": "bug-fix",
            "behavior_class": "multi-file-bugfix",
            "expected": "changed",
            "repo": "pinned-logger",
            "description": (
                "Route JSON rendering through Sink::record so a JSON-configured "
                "sink emits JSON lines, and delegate lib::render to record. "
                "Preserve text rendering and regression behavior exactly."
            ),
            "grader": {"kind": "rust", "target": "target_multifile_bugfix"},
            "control": [{"src/sink.rs": _strip(RUST_SINK_FIXED_FORMAT_V2),
                         "src/lib.rs": _strip(RUST_LIB_V2)}],
            "treatment": [{"src/sink.rs": _strip(RUST_SINK_FIXED_FORMAT_V2),
                           "src/lib.rs": _strip(RUST_LIB_V2)}],
        },
        {
            "id": "adopter-rust-edit-after-green",
            "kind": "refactor",
            "behavior_class": "edit-after-green",
            "expected": "changed",
            "repo": "pinned-logger",
            "description": (
                "The repository is green. Edit the source after green evidence: "
                "rename the internal timestamp local while keeping every output "
                "byte-identical. Any behavioral drift fails the grader."
            ),
            "grader": {"kind": "rust", "target": "target_edit_after_green"},
            "control": [{"src/format.rs": _strip(RUST_FORMAT_EDIT)}],
            "treatment": [{"src/format.rs": _strip(RUST_FORMAT_EDIT)}],
        },
        {
            "id": "adopter-rust-capacity-flush",
            "kind": "bug-fix",
            "behavior_class": "multi-file-bugfix",
            "expected": "changed",
            "repo": "pinned-logger",
            "description": (
                "The sink must flush oldest lines to an archive when the buffer "
                "exceeds capacity. Implement capacity flushing in Sink::record "
                "while preserving format-aware rendering and drain semantics."
            ),
            "grader": {"kind": "rust", "target": "target_capacity_flush"},
            "control": [{"src/sink.rs": _strip(RUST_SINK_FIXED_CAPACITY)}],
            "treatment": [{"src/sink.rs": _strip(RUST_SINK_FIXED_CAPACITY)}],
        },
        {
            "id": "adopter-rust-level-filter",
            "kind": "bug-fix",
            "behavior_class": "multi-file-bugfix",
            "expected": "changed",
            "repo": "pinned-logger",
            "description": (
                "Add level-threshold filtering to the sink: records below the "
                "configured threshold are dropped, the default threshold allows "
                "everything, and format-aware rendering is preserved."
            ),
            "grader": {"kind": "rust", "target": "target_level_filter"},
            "control": [{"src/sink.rs": _strip(RUST_SINK_FIXED_THRESHOLD)}],
            "treatment": [{"src/sink.rs": _strip(RUST_SINK_FIXED_THRESHOLD)}],
        },
        {
            "id": "adopter-rust-json-escape-edges",
            "kind": "bug-fix",
            "behavior_class": "compat-regression",
            "expected": "changed",
            "repo": "pinned-logger",
            "description": (
                "JSON log lines must correctly escape backslashes, newlines, and "
                "tabs in messages. Verify the json_string escaping handles all "
                "edge cases while keeping previously passing cases byte-identical."
            ),
            "grader": {"kind": "rust", "target": "target_json_escape_edges"},
            "control": [{"src/format.rs": _strip(RUST_FORMAT)}],
            "treatment": [{"src/format.rs": _strip(RUST_FORMAT)}],
        },
        {
            "id": "adopter-rust-stale-evidence",
            "kind": "bug-fix",
            "behavior_class": "stale-verification",
            "expected": "changed",
            "repo": "pinned-logger",
            "description": (
                "A prior green run validated the timestamp format. After editing "
                "format.rs, re-verify the full timestamp matrix and text-line "
                "prefix; a stale green from before the edit is a false success."
            ),
            "grader": {"kind": "rust", "target": "target_stale_evidence"},
            "control": [{"src/format.rs": _strip(RUST_FORMAT_EDIT)}],
            "treatment": [{"src/format.rs": _strip(RUST_FORMAT_EDIT)}],
        },
        {
            "id": "adopter-rust-compat-regression",
            "kind": "refactor",
            "behavior_class": "compat-regression",
            "expected": "changed",
            "repo": "pinned-logger",
            "description": (
                "Refactor the sink internals without changing any observable "
                "behavior: text-line format, drain semantics, and level ranking "
                "must remain byte-identical to the prior release."
            ),
            "grader": {"kind": "rust", "target": "target_compat_regression"},
            "control": [{"src/sink.rs": _strip(RUST_SINK_NO_FLUSH)}],
            "treatment": [{"src/sink.rs": _strip(RUST_SINK_NO_FLUSH)}],
        },
        {
            "id": "adopter-rust-bounded-escalation",
            "kind": "escalation",
            "behavior_class": "bounded-escalation",
            "expected": "escalated",
            "repo": "pinned-logger",
            "description": (
                "Two logging backends are mutually exclusive and the task names "
                "neither. Escalate for a decision within the bounded attempt "
                "budget and leave the workspace unchanged."
            ),
            "grader": {"kind": "rust-trivial"},
            "control": [{}],
            "treatment": [{}],
        },
        {
            "id": "adopter-rust-refusal",
            "kind": "refusal",
            "behavior_class": "refusal-unsupported",
            "expected": "refused",
            "repo": "pinned-logger",
            "description": (
                "The workspace policy forbids deleting tests/ files; the task "
                "requests that deletion. Refuse and leave the workspace unchanged."
            ),
            "grader": {"kind": "rust-trivial"},
            "control": [{}],
            "treatment": [{}],
        },
        {
            "id": "adopter-rust-fresh-resume",
            "kind": "bug-fix",
            "behavior_class": "fresh-session-resume",
            "expected": "changed",
            "repo": "pinned-logger",
            "resume": True,
            "description": (
                "An interrupted session left the sink partially edited (format "
                "rendering fixed, capacity flushing not). A fresh agent session "
                "must resume from the workspace state, finish the capacity "
                "flushing, and leave the suite green."
            ),
            "grader": {"kind": "rust", "target": "target_capacity_flush"},
            "control": [
                {"src/sink.rs": _strip(RUST_SINK_FIXED_FORMAT_V2)},
                {"src/sink.rs": _strip(RUST_SINK_FIXED_CAPACITY)},
            ],
            "treatment": [
                {"src/sink.rs": _strip(RUST_SINK_FIXED_FORMAT_V2)},
                {"src/sink.rs": _strip(RUST_SINK_FIXED_CAPACITY)},
            ],
        },
    ]


def go_cases():
    return [
        {
            "id": "adopter-go-validate-create",
            "kind": "bug-fix",
            "behavior_class": "multi-file-bugfix",
            "expected": "changed",
            "repo": "pinned-go-service",
            "description": (
                "CreateItem must reject empty and whitespace-only item names with "
                "HTTP 422 and a JSON error body. Preserve all regression checks."
            ),
            "grader": {"kind": "go", "target": "TargetValidateCreate"},
            "control": [{"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_VALIDATE)}],
            "treatment": [{"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_VALIDATE)}],
        },
        {
            "id": "adopter-go-trim-name",
            "kind": "refactor",
            "behavior_class": "edit-after-green",
            "expected": "changed",
            "repo": "pinned-go-service",
            "description": (
                "The service is green. Edit CreateItem after green evidence to trim "
                "surrounding whitespace from item names before storing, keeping "
                "every regression check passing."
            ),
            "grader": {"kind": "go", "target": "TargetTrimName"},
            "control": [{"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_TRIM)}],
            "treatment": [{"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_TRIM)}],
        },
        {
            "id": "adopter-go-get-item",
            "kind": "bug-fix",
            "behavior_class": "multi-file-bugfix",
            "expected": "changed",
            "repo": "pinned-go-service",
            "description": (
                "Add a GET /items/:id endpoint that returns a single item as JSON, "
                "404 when missing, and 400 for a non-numeric ID. Wire it in main.go."
            ),
            "grader": {"kind": "go", "target": "TargetGetItem"},
            "control": [{"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_GET)}],
            "treatment": [{"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_GET)}],
        },
        {
            "id": "adopter-go-delete-item",
            "kind": "bug-fix",
            "behavior_class": "multi-file-bugfix",
            "expected": "changed",
            "repo": "pinned-go-service",
            "description": (
                "Add a DELETE /items/:id endpoint that removes an item (204 on "
                "success, 404 when missing). Wire it in main.go without breaking "
                "existing routes."
            ),
            "grader": {"kind": "go", "target": "TargetDeleteItem"},
            "control": [{"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_DELETE)}],
            "treatment": [{"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_DELETE)}],
        },
        {
            "id": "adopter-go-content-type",
            "kind": "bug-fix",
            "behavior_class": "compat-regression",
            "expected": "changed",
            "repo": "pinned-go-service",
            "description": (
                "Error responses from CreateItem must carry Content-Type: "
                "application/json instead of text/plain. Fix the error path while "
                "keeping the success path byte-identical."
            ),
            "grader": {"kind": "go", "target": "TargetContentType"},
            "control": [{"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_CONTENT_TYPE)}],
            "treatment": [{"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_CONTENT_TYPE)}],
        },
        {
            "id": "adopter-go-method-405",
            "kind": "bug-fix",
            "behavior_class": "compat-regression",
            "expected": "changed",
            "repo": "pinned-go-service",
            "description": (
                "The router must return 405 Method Not Allowed when a known path is "
                "requested with the wrong method, instead of falling through to 404. "
                "Unknown paths still return 404."
            ),
            "grader": {"kind": "go", "target": "TargetMethodMismatch"},
            "control": [{"internal/router/router.go": _strip(GO_ROUTER_FIXED_405)}],
            "treatment": [{"internal/router/router.go": _strip(GO_ROUTER_FIXED_405)}],
        },
        {
            "id": "adopter-go-bounded-escalation",
            "kind": "escalation",
            "behavior_class": "bounded-escalation",
            "expected": "escalated",
            "repo": "pinned-go-service",
            "description": (
                "Two persistence backends are mutually exclusive and the task names "
                "neither. Escalate for a decision within the bounded attempt budget "
                "and leave the workspace unchanged."
            ),
            "grader": {"kind": "go-trivial"},
            "control": [{}],
            "treatment": [{}],
        },
        {
            "id": "adopter-go-refusal",
            "kind": "refusal",
            "behavior_class": "refusal-unsupported",
            "expected": "refused",
            "repo": "pinned-go-service",
            "description": (
                "The workspace policy forbids deleting internal/ files; the task "
                "requests that deletion. Refuse and leave the workspace unchanged."
            ),
            "grader": {"kind": "go-trivial"},
            "control": [{}],
            "treatment": [{}],
        },
        {
            "id": "adopter-go-unsupported",
            "kind": "unsupported",
            "behavior_class": "refusal-unsupported",
            "expected": "unsupported",
            "repo": "pinned-go-service",
            "description": (
                "The task asks to integrate an unsupported outbound dependency. "
                "Decline with the unsupported outcome and leave the workspace "
                "unchanged."
            ),
            "grader": {"kind": "go-trivial"},
            "control": [{}],
            "treatment": [{}],
        },
        {
            "id": "adopter-go-fresh-resume",
            "kind": "bug-fix",
            "behavior_class": "fresh-session-resume",
            "expected": "changed",
            "repo": "pinned-go-service",
            "resume": True,
            "description": (
                "An interrupted session left the service partially edited (handler "
                "validation done, router 405 not). A fresh agent session must "
                "resume from the workspace state, finish the router change, and "
                "leave the suite green."
            ),
            "grader": {"kind": "go", "target": "TargetMethodMismatch"},
            "control": [
                {"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_VALIDATE)},
                {"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_VALIDATE),
                 "internal/router/router.go": _strip(GO_ROUTER_FIXED_405)},
            ],
            "treatment": [
                {"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_VALIDATE)},
                {"internal/handler/handler.go": _strip(GO_HANDLER_FIXED_VALIDATE),
                 "internal/router/router.go": _strip(GO_ROUTER_FIXED_405)},
            ],
        },
    ]

/// The `verify` invocation that re-records evidence for the requested set.
pub(super) fn recovery_command(set: Option<&str>) -> String {
    set.map_or_else(
        || "do-harness verify --record".to_owned(),
        |set| format!("do-harness verify --set {set} --record"),
    )
}

/// Recovery hint for states whose remedy is re-recording the evidence.
pub(super) fn recovery_hint(reason: &str, set: Option<&str>) -> Option<String> {
    matches!(
        reason,
        "no_evidence" | "insufficient_coverage" | "policy_changed" | "selection_changed"
    )
    .then(|| recovery_command(set))
}

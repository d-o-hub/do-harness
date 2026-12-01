//! The shell-routed-sensor portability ratchet (#684).
//!
//! Kept out of `doctor/checks.rs` on purpose: that file is a
//! contract-definition path (the doctor's schema-version checks), so any edit
//! there trips the `contract-first` and `artifact-versions` gates. The
//! ratchet is a new fact, not a contract change.

use std::path::Path;

use crate::config;

/// Counts effective sensors still routed through a POSIX-shell or Python
/// wrapper of `scripts/**` — the portability-ratchet quantity that may only
/// shrink. The repository-agnostic contract classifies each of these as a
/// portability defect: a Windows adopter whose only `bash` is the WSL
/// launcher fails before the check measures anything.
///
/// # Errors
///
/// Propagates `config::load` errors as `None`: the doctor report treats an
/// unreadable config as a separate failure already.
pub(super) async fn shell_routed_count(root: &Path) -> usize {
    let cfg = config::load(root, None).await.ok();
    let sensors = cfg
        .as_ref()
        .map_or(&[][..], config::Config::effective_sensors);
    sensors
        .iter()
        .filter(|spec| {
            spec.argv
                .first()
                .is_some_and(|program| matches!(program.as_str(), "bash" | "sh" | "python3"))
                && spec.argv.iter().any(|arg| arg.starts_with("scripts/"))
        })
        .count()
}

/// The recorded shell-routed baseline under the `shell-routed-sensors` entry
/// of `plans/baselines.json`: the count may only shrink, never increase.
pub(super) fn shell_routed_baseline(root: &Path) -> Option<usize> {
    let body = std::fs::read_to_string(root.join("plans").join("baselines.json")).ok()?;
    let value: serde_json::Value = serde_json::from_str(&body).ok()?;
    value
        .get("sensors")?
        .get("shell-routed-sensors")?
        .as_u64()
        .and_then(|count| usize::try_from(count).ok())
}

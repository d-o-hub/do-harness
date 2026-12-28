//! `doctor` facts that are one check each: hook delegation lines, sensor
//! `argv` path resolution, and task-export freshness.
//!
//! Extracted from `doctor.rs` so the report flow stays under the 500-line
//! ceiling; the split is move-only.

use std::path::Path;

use crate::argv_paths::{self, MissingArgvPath};
use crate::config;
use crate::hooks::{HookOwner, HookStatus};

/// Renders one `[OK]`/`[WARN]`/`[FAIL]` line for a hook path.
///
/// A delegated hook is healthy: the pre-commit framework, or the hook manager
/// behind `core.hooksPath`, owns the gate and `doctor --strict` must not call it
/// missing. An absent hook that a pre-commit configuration was meant to own
/// carries the command that installs it. A managed hook whose content drifted
/// from the template is reported as out of date: the file still runs *a* gate,
/// but not the policy this binary ships.
#[allow(clippy::fn_params_excessive_bools)]
pub(super) fn hook_line(
    name: &str,
    owner: HookOwner,
    shadowed: bool,
    stale: bool,
    core_hooks_path: Option<&str>,
    pre_commit_config: bool,
) -> String {
    let configured = core_hooks_path.unwrap_or("configured");
    if stale && owner == HookOwner::Managed {
        return format!(
            "  [FAIL] {name} hook: managed but out of date with the template this binary writes (run: do-harness hook install)"
        );
    }
    if shadowed && owner == HookOwner::Absent {
        return format!(
            "  [FAIL] {name} hook: installed in .git/hooks but shadowed by core.hooksPath={configured}"
        );
    }
    match owner {
        HookOwner::Managed => format!("  [OK] {name} hook: installed"),
        HookOwner::PreCommit => format!("  [OK] {name} hook: delegated to pre-commit"),
        HookOwner::HooksPath => {
            format!("  [OK] {name} hook: delegated to core.hooksPath={configured}")
        }
        HookOwner::Foreign => {
            format!("  [WARN] {name} hook: foreign hook not managed by do-harness")
        }
        HookOwner::Absent if pre_commit_config => format!(
            "  [WARN] {name} hook: absent (pre-commit config present; run: pre-commit install --hook-type {name})"
        ),
        HookOwner::Absent => format!("  [WARN] {name} hook: absent"),
    }
}

/// Failure lines for managed hooks whose installed content no longer matches
/// the body this binary's `hook install` would write.
///
/// A drifted managed hook (template upgrade, config change, hand edit) still
/// runs *some* gate, so marker presence reads it as installed and the live
/// policy silently stays the old one — the state this checkout was found in,
/// with a `pre-commit` that no longer refused protected branches. Content, not
/// the marker, decides: absent and delegated hooks are ownership facts (not
/// drift), and an unreadable config is already reported by
/// [`check_sensor_argv`], so it is not duplicated here.
pub(super) async fn check_hook_drift(root: &Path, status: &HookStatus) -> Vec<String> {
    let Ok((cfg, _)) = config::load_raw(root, None).await else {
        return Vec::new();
    };
    let expected = crate::hook_script::expected_hooks(
        &cfg.hooks.pre_commit,
        &cfg.hooks.pre_push,
        crate::hook_script::pre_push_range_selection(root),
    );
    expected
        .iter()
        .filter(|(name, _)| hook_owner(status, name) == HookOwner::Managed)
        .filter(|(name, body)| {
            std::fs::read_to_string(status.hooks_dir.join(name))
                .is_ok_and(|content| content != body.as_str())
        })
        .map(|(name, _)| {
            format!(
                "managed git hook '{name}' is out of date with the template this binary writes (run: do-harness hook install)"
            )
        })
        .collect()
}

/// The ownership of the named managed hook in `status`.
fn hook_owner(status: &HookStatus, name: &str) -> HookOwner {
    match name {
        "pre-commit" => status.ownership.pre_commit,
        "pre-push" => status.ownership.pre_push,
        "commit-msg" => status.ownership.commit_msg,
        _ => status.ownership.pre_merge_commit,
    }
}

/// Portability status of one shipped helper sensor.
pub struct HelperStatus {
    /// Sensor name (commitlint/deps/audit/loc).
    pub name: String,
    /// Whether a native implementation exists as a subcommand.
    pub native: bool,
    /// Whether the effective sensor argv still routes through the POSIX shell
    /// wrapper (`argv[0] == "bash"`).
    pub shell: bool,
    /// The effective sensor argv (defaults when no config declares the sensor).
    pub argv: Vec<String>,
    /// The native argv that replaces a POSIX shell wrapper, so the warning
    /// names the command to switch to instead of echoing the shell one.
    pub native_argv: Vec<String>,
}

/// The shipped helpers with native implementations.
const NATIVE_HELPERS: [&str; 4] = ["commitlint", "deps", "audit", "loc"];

/// Default native argv for a helper when no config declares it. `loc` is the
/// ceiling gate, so its native form is the strict one: the report-only default
/// would pass an over-limit tree, which is exactly how `main` shipped a
/// 535-line file through every gate.
fn default_native_argv(name: &str) -> Vec<String> {
    if name == "loc" {
        return vec![
            "do-harness".to_owned(),
            "loc".to_owned(),
            "--strict".to_owned(),
        ];
    }
    vec![
        "do-harness".to_owned(),
        "helpers".to_owned(),
        (*name).to_owned(),
    ]
}

/// Reports helper-script portability: which shipped helpers have native
/// implementations and whether the effective configuration still requires a
/// POSIX shell for them.
pub(super) async fn helper_portability(root: &Path) -> Vec<HelperStatus> {
    let cfg = config::load(root, None).await.ok();
    let sensors = cfg
        .as_ref()
        .map_or(&[][..], config::Config::effective_sensors);
    NATIVE_HELPERS
        .iter()
        .map(|name| {
            let spec = sensors.iter().find(|spec| spec.name == *name);
            match spec {
                Some(spec) => HelperStatus {
                    name: (*name).to_owned(),
                    native: true,
                    shell: spec.argv.first().is_some_and(|program| program == "bash"),
                    argv: spec.argv.clone(),
                    native_argv: default_native_argv(name),
                },
                None => HelperStatus {
                    name: (*name).to_owned(),
                    native: true,
                    shell: false,
                    argv: default_native_argv(name),
                    native_argv: default_native_argv(name),
                },
            }
        })
        .collect()
}

/// Resolves path-looking `argv` arguments for the effective sensors. Returns
/// the missing ones and a config-load error, if any.
pub(super) async fn check_sensor_argv(root: &Path) -> (Vec<MissingArgvPath>, Option<String>) {
    match config::load_raw(root, None).await {
        Ok((cfg, _)) => (
            argv_paths::missing_paths_for(root, cfg.effective_sensors()),
            None,
        ),
        Err(err) => (Vec::new(), Some(format!("{err:#}"))),
    }
}

/// Flags `plans/tasks.json` when it predates the newest task update.
///
/// Returns `true` when the export is missing, unreadable, invalid, or stale;
/// failures are also appended to `failures`.
pub(super) async fn check_task_export(
    root: &Path,
    latest_task_update: Option<i64>,
    failures: &mut Vec<String>,
) -> bool {
    let path = root.join("plans/tasks.json");
    if !path.exists() {
        return false;
    }
    let raw = match tokio::fs::read_to_string(&path).await {
        Ok(raw) => raw,
        Err(err) => {
            failures.push(format!("plans/tasks.json unreadable: {err}"));
            return true;
        }
    };
    match serde_json::from_str::<crate::task::TaskSnapshot>(&raw) {
        Ok(snapshot) => {
            if latest_task_update.is_some_and(|updated| updated > snapshot.exported_at) {
                failures.push(
                    "plans/tasks.json export lags the database (run: do-harness task export)"
                        .to_owned(),
                );
                true
            } else {
                false
            }
        }
        Err(err) => {
            failures.push(format!("plans/tasks.json invalid: {err}"));
            true
        }
    }
}

/// The declared configuration schema version, or `None` when there is no file.
///
/// Read from the raw TOML rather than the typed config so a file this binary
/// cannot fully parse (a future schema) still reports its version instead of
/// the unrelated parse error.
pub(super) fn config_schema(root: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(root.join("do-harness.toml")).ok()?;
    let value: toml::Value = toml::from_str(&text).ok()?;
    // Absent means a pre-versioning file this binary still reads. Treating it
    // as skew would fail `doctor` for every existing adopter; `migrate --diff`
    // is the recommendation, and a *declared* older version is the failure.
    match value.get("schema-version") {
        Some(toml::Value::Integer(version)) => u32::try_from(*version).ok(),
        _ => None,
    }
}

/// Whether a readable `do-harness.toml` resolves to a non-empty sensor pack.
///
/// `None` means there is nothing to judge: no config file (the built-in Rust
/// pack applies) or one already reported as unreadable. `Some(false)` is the
/// vacuous-pass state adoption must fail closed on (#919): with zero effective
/// sensors `verify` exits 0 without running a command, which reads as
/// evidence but is none.
pub(super) async fn check_sensor_pack(root: &Path) -> Option<bool> {
    if !root.join("do-harness.toml").exists() {
        return None;
    }
    let Ok((cfg, _)) = config::load_raw(root, None).await else {
        return None;
    };
    Some(!cfg.effective_sensors().is_empty())
}

/// Adoption integrity of `.agents/skills` (#919): every skill directory carries
/// a `SKILL.md`, and every `references/`, `scripts/`, or `evals/` file it
/// names exists on disk, so a scaffolded skill never points at a file an
/// adopter's checkout lost.
///
/// Returns the number of skill directories found and the failure lines.
pub(super) fn check_skills(root: &Path) -> (usize, Vec<String>) {
    let skills_dir = root.join(".agents").join("skills");
    let Ok(entries) = std::fs::read_dir(&skills_dir) else {
        return (0, Vec::new());
    };
    let mut count = 0;
    let mut failures = Vec::new();
    for entry in entries.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        count += 1;
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(body) = std::fs::read_to_string(entry.path().join("SKILL.md")) else {
            failures.push(format!(
                "skill '{name}' has no SKILL.md under .agents/skills/{name}"
            ));
            continue;
        };
        for reference in referenced_files(&body) {
            if !entry.path().join(&reference).exists() {
                failures.push(format!(
                    "skill '{name}' references missing file .agents/skills/{name}/{reference}"
                ));
            }
        }
    }
    (count, failures)
}

/// Relative file paths a `SKILL.md` names under its own skill directory.
///
/// Scaffolded skills load their detail from `references/` files
/// (`references/heuristics.md`), so the scanner collects those tokens. Three
/// kinds of mention are deliberately not references: a directory mention
/// (`references/`) carries no file name; a token that is the tail of a longer
/// path (`../../references/glossary.md`,
/// `.agents/skills/harness/scripts/latest-main.sh`) belongs to another tree;
/// and `scripts/` mentions are often a workflow snippet in the adopting
/// repository rather than a skill file, so that prefix is not scanned.
fn referenced_files(body: &str) -> Vec<String> {
    const PREFIX: &str = "references/";
    let mut found = Vec::new();
    let mut rest = body;
    while let Some(index) = rest.find(PREFIX) {
        let own_mention = rest[..index]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-')));
        if own_mention {
            let path: String = rest[index..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '.'))
                .collect();
            let path = path.trim_end_matches(['.', ',', ';', ':']).to_owned();
            if path.len() > PREFIX.len() {
                found.push(path);
            }
        }
        rest = &rest[index + PREFIX.len()..];
    }
    found.sort();
    found.dedup();
    found
}

/// Both adoption checks' verdict (#919), rendered by `doctor` in either mode.
///
/// The verdict is computed once and rendered twice (text and JSON), so the
/// wiring in `doctor.rs` stays one call per branch and that file stays under
/// its line ceiling.
pub(super) struct AdoptionChecks {
    /// Whether a readable config resolved to a non-empty sensor pack;
    /// `None` when there is no config to judge.
    sensor_pack: Option<bool>,
    /// Skill directories found under `.agents/skills`.
    skill_count: usize,
    /// The skill-integrity failures.
    skill_failures: Vec<String>,
}

impl AdoptionChecks {
    /// Runs the sensor-pack and skill-integrity checks, pushing their
    /// failure lines into the doctor's `failures` vector.
    pub(super) async fn run(root: &Path, failures: &mut Vec<String>) -> Self {
        let verdict = Self {
            sensor_pack: check_sensor_pack(root).await,
            skill_count: 0,
            skill_failures: Vec::new(),
        }
        .with_skills(root);
        failures.extend(verdict.failures());
        verdict
    }

    /// Fills the skill half; a separate step because it is synchronous.
    fn with_skills(mut self, root: &Path) -> Self {
        let (count, failures) = check_skills(root);
        self.skill_count = count;
        self.skill_failures = failures;
        self
    }

    /// The failure lines both checks produced.
    pub(super) fn failures(&self) -> Vec<String> {
        let mut failures = self.skill_failures.clone();
        if self.sensor_pack == Some(false) {
            failures.push(
                "sensor pack is empty: `do-harness verify` exits 0 without running a command — a vacuous pass, not evidence; define sensors in do-harness.toml"
                    .to_owned(),
            );
        }
        failures
    }

    /// Prints the text-mode lines.
    pub(super) fn render_text(&self) {
        match self.sensor_pack {
            Some(true) => println!("  [OK] sensor pack: non-empty; verify runs real commands"),
            Some(false) => println!(
                "  [FAIL] sensor pack: empty — verify exits 0 without running a command (a vacuous pass, not evidence); define sensors in do-harness.toml"
            ),
            None => {}
        }
        if self.skill_count == 0 {
            return;
        }
        if self.skill_failures.is_empty() {
            println!(
                "  [OK] skills: {} skill(s) present with their referenced files",
                self.skill_count
            );
        } else {
            for failure in &self.skill_failures {
                println!("  [FAIL] skills: {failure}");
            }
        }
    }

    /// The JSON-mode object.
    pub(super) fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "sensor_pack_empty": self.sensor_pack == Some(false),
            "skills": self.skill_count,
            "skill_failures": self.skill_failures,
        })
    }
}

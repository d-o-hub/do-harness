//! Parsed `do-harness.toml` configuration and the built-in sensor pack.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

pub mod eval_plan;
pub mod guides;
pub mod loc;
pub mod release;

pub use eval_plan::{EvalPlanConfig, EvalPlanMapping};
pub use guides::GuidesConfig;
pub use loc::LocConfig;
pub use release::ReleaseConfig;

/// Schema version of `do-harness.toml` this binary understands.
///
/// Bumped when a key is renamed, removed, or given new semantics. Absent means
/// version 0 (the pre-versioning schema); `migrate` adds the key, and
/// `doctor` recommends it when the file is older. A *newer* declared version
/// fails closed: the binary cannot know what a future key means.
pub const CONFIG_SCHEMA_VERSION: u32 = 1;
/// Initial adoption-contract version (`contract_version`) written by `init`
/// and shipped in this repository's own `do-harness.toml`.
pub const INITIAL_CONTRACT_VERSION: &str = "0.1.1";
/// `skip_serializing_if` predicate for the schema version (0 means absent).
// serde's predicate takes `&T` by contract, and `u32` is trivially copyable.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn schema_version_is_zero(version: &u32) -> bool {
    *version == 0
}

/// Parsed `do-harness.toml` configuration.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Declared configuration schema version (`schema-version`).
    ///
    /// Serialized by `init` so the key appears in every scaffolded file; a
    /// hand-written file without it is version 0 until `migrate` writes it.
    #[serde(
        default,
        rename = "schema-version",
        skip_serializing_if = "schema_version_is_zero"
    )]
    pub schema_version: u32,
    /// Independent semantic version of the adoption contract (`contract_version`).
    ///
    /// Declared by the repository's `do-harness.toml` and every scaffolded
    /// copy so adopters can pin a contract version independent of the CLI
    /// release. Absent means the pre-versioning contract, read as `0.0.0`
    /// (backward compatible). Bump rules live in `docs/versioning.md`.
    #[serde(
        default,
        rename = "contract_version",
        skip_serializing_if = "Option::is_none"
    )]
    pub contract_version: Option<String>,
    /// Optional host language tag (informational; reserved for language packs).
    pub language: Option<String>,
    /// Environment variables applied to every sensor process (a top-level
    /// `[env]` table). Values here override inherited variables of the same
    /// name; the table is empty (omitted) for configs that set none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// Hook sensor selection.
    #[serde(default)]
    pub hooks: HooksConfig,
    /// Named development signal sets: each maps a decision name (e.g.
    /// `feedback`, `verification`, `main`, `release`) to the ordered sensor names
    /// that provide evidence for it. Sets refer to sensors; they never
    /// contain command lines.
    #[serde(default, rename = "signal-sets")]
    pub signal_sets: BTreeMap<String, Vec<String>>,
    /// Ordered computational sensors; empty means the built-in Rust pack.
    #[serde(default)]
    pub sensors: Vec<SensorSpec>,
    /// Maximum sensors in flight during `verify` (default 1 = sequential).
    /// Higher values run independent sensors concurrently and reassemble
    /// results in config order; `--fail-fast` still stops later work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jobs: Option<usize>,
    /// Deterministic mechanical repairs the unattended job runner may apply.
    /// Empty means no unattended job applies a repair.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repairs: Vec<RepairSpec>,
    /// Pull-request governance: who a sweep may merge (#519).
    #[serde(default)]
    pub pr: crate::pr::author_policy::PrConfig,
    /// Glob patterns (`generated-paths`) matching repository-relative paths
    /// that are generated artifacts (build outputs, generated docs, lock
    /// files). When `verify --changed` selects no sensor and every changed
    /// path matches one of these patterns, the run reports the distinct
    /// `EMPTY (generated)` verdict instead of VACUOUS: the empty selection is
    /// intentional configuration, not a coverage gap (#811). Patterns use the
    /// same glob dialect as `when-changed`.
    #[serde(
        default,
        rename = "generated-paths",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub generated_paths: Vec<String>,
    /// Release preparation: which files a version is written into, and the
    /// steps that refresh a lockfile or a generated artifact.
    ///
    /// Optional and empty by default, so a config written before the table
    /// existed parses unchanged; `release prepare` refuses rather than guessing
    /// a file list when nothing is declared.
    #[serde(default, skip_serializing_if = "release_is_empty")]
    pub release: ReleaseConfig,
    /// Source scope for `do-harness loc`: the roots and extensions this
    /// repository measures, declared once instead of repeated as flags.
    ///
    /// Optional and empty by default, so a config written before the table
    /// existed parses unchanged; the language defaults apply when it is absent.
    #[serde(default, skip_serializing_if = "LocConfig::is_empty")]
    pub loc: LocConfig,
    /// Instruction payload budget for `do-harness lint`: how many UTF-8 bytes
    /// of composed `AGENTS.md` guidance one directory may load.
    ///
    /// Optional and empty by default, so a config written before the table
    /// existed parses unchanged; the lint then reports the measurement without
    /// gating on it.
    #[serde(default, skip_serializing_if = "GuidesConfig::is_empty")]
    pub guides: GuidesConfig,
    /// Eval-planning map (`eval-plan`): which skill evals a changed path
    /// affects (#883).
    ///
    /// Optional and empty by default, so a config written before the table
    /// existed parses unchanged; `eval --plan` then reports every executable
    /// change as unscoped and widens to the full suite instead of claiming no
    /// eval needs to run.
    #[serde(
        default,
        rename = "eval-plan",
        skip_serializing_if = "EvalPlanConfig::is_empty"
    )]
    pub eval_plan: EvalPlanConfig,
}

/// `skip_serializing_if` predicate for an unconfigured `[release]` table.
fn release_is_empty(release: &ReleaseConfig) -> bool {
    release.targets.is_empty() && release.lockfile.is_none() && release.man_page.is_none()
}

/// A mechanical repair declared by project policy.
///
/// The job runner applies it only when its `sensor` failed in the same
/// attempt, and at most once per job. It is deterministic: no model decides
/// whether or how to repair.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RepairSpec {
    /// Sensor whose failure this repair addresses.
    pub sensor: String,
    /// Command line, program first, run in the job workspace.
    pub argv: Vec<String>,
}

/// Which sensors each workflow gate runs, and where a commit is refused.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HooksConfig {
    /// Sensors for pre-commit; empty = full suite.
    #[serde(default, rename = "pre-commit")]
    pub pre_commit: Vec<String>,
    /// Sensors for pre-push; empty = full suite.
    #[serde(default, rename = "pre-push")]
    pub pre_push: Vec<String>,
    /// Branches the pre-commit hook refuses to commit on, exactly matched.
    ///
    /// Defaults to `main`/`master` when the key is absent, and an explicit
    /// empty list disables the guard: git itself has no notion of a protected
    /// local branch, so a commit on `main` only fails later, at push time,
    /// where the message names the remote and not the mistake.
    #[serde(default = "default_protected_branches", rename = "protected-branches")]
    pub protected_branches: Vec<String>,
}

/// The branches [`HooksConfig`] protects when the key is absent.
///
/// Shared by the serde default and [`HooksConfig`]'s `Default` impl, so a
/// config built in code and a config read from a file without the key behave
/// identically; a test double that wants the guard off says so with an empty
/// list.
#[must_use]
pub fn default_protected_branches() -> Vec<String> {
    vec!["main".to_owned(), "master".to_owned()]
}

impl Default for HooksConfig {
    fn default() -> Self {
        Self {
            pre_commit: Vec::new(),
            pre_push: Vec::new(),
            protected_branches: default_protected_branches(),
        }
    }
}

mod sensor;
pub use sensor::{SensorSeverity, SensorSpec};

/// Language pack identifiers accepted in `Config.language`.
pub const SUPPORTED_LANGUAGES: &[&str] = &["rust", "generic", "web", "node", "python", "go"];

/// Deadline for a sensor that declares no `timeout`, in seconds.
///
/// An hour was effectively "no deadline": a sensor blocked on a dead network
/// held the run for 60 minutes with nothing printed (#767). Ten minutes covers
/// the heaviest check in this workspace (`test` finishes in minutes) while
/// keeping a stalled sensor visible; a sensor that genuinely needs longer
/// declares its own `timeout` in `do-harness.toml`.
pub(crate) const DEFAULT_SENSOR_TIMEOUT_SECS: u64 = 600;
pub(crate) const DEFAULT_OUTPUT_BYTES: usize = 1024 * 1024;
pub(crate) const MIN_OUTPUT_BYTES: usize = 1024;
pub(crate) const MAX_OUTPUT_BYTES: usize = 16 * 1024 * 1024;

/// The built-in Rust sensor pack, in canonical order.
static RUST_SENSORS: std::sync::LazyLock<Vec<SensorSpec>> = std::sync::LazyLock::new(rust_pack);

/// Builds a built-in sensor spec with the pack-default execution policy
/// (no retries, default timeout, mandatory pass) and the given `when-changed`
/// applicability globs (empty means always applicable).
fn spec(name: &str, argv: &[&str], when_changed: &[&str]) -> SensorSpec {
    SensorSpec {
        name: name.to_owned(),
        kind: None,
        argv: argv.iter().map(|arg| (*arg).to_owned()).collect(),
        retry: None,
        timeout_justification: None,
        max_output_bytes: None,
        environment_allowlist: None,
        redact_env: Vec::new(),
        timeout: None,
        severity: None,
        fix: None,
        allow_failure: false,
        transient_exit_codes: Vec::new(),
        when_changed: when_changed.iter().map(|glob| (*glob).to_owned()).collect(),
        artifacts: Vec::new(),
        environment_inputs: Vec::new(),
        coverage_inputs: Vec::new(),
        inputs: Vec::new(),
    }
}

/// Builds the built-in Rust sensor pack.
pub fn rust_pack() -> Vec<SensorSpec> {
    // A workspace member manifest is a compilation input: a dependency, a
    // feature, or a lint-policy edit in `crates/db/Cargo.toml` changes what
    // the compiler and the test runner see without touching a `.rs` file or
    // the lockfile. The explicit root pattern stays next to the recursive one
    // so a manifest at the workspace root is still matched by name, the same
    // convention `init.rs::RELEASE_PIN_GLOBS` uses.
    const RUST_INPUTS: &[&str] = &["**/*.rs", "Cargo.toml", "**/Cargo.toml", "Cargo.lock"];
    vec![
        spec(
            "fmt",
            &["cargo", "fmt", "--all", "--", "--check"],
            &[
                "**/*.rs",
                "Cargo.toml",
                "**/Cargo.toml",
                "Cargo.lock",
                "rust-toolchain.toml",
            ],
        ),
        spec("check", &["cargo", "check", "--workspace"], RUST_INPUTS),
        spec(
            "clippy",
            &[
                "cargo",
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
            RUST_INPUTS,
        ),
        // No `--no-tests=pass`: a generated workspace whose suite shrank to
        // zero must fail its `test` sensor rather than pass vacuously.
        spec(
            "test",
            &["cargo", "nextest", "run", "--workspace"],
            RUST_INPUTS,
        ),
        spec(
            "doctest",
            &["cargo", "test", "--doc", "--workspace"],
            RUST_INPUTS,
        ),
        SensorSpec {
            kind: None,
            fix: None,
            name: "coverage".to_owned(),
            argv: vec!["bash".to_owned(), "scripts/check-coverage.sh".to_owned()],
            retry: None,
            timeout_justification: None,
            max_output_bytes: None,
            environment_allowlist: None,
            redact_env: Vec::new(),
            timeout: None,
            severity: Some(SensorSeverity::Warn),
            allow_failure: false,
            transient_exit_codes: Vec::new(),
            when_changed: RUST_INPUTS.iter().map(|glob| (*glob).to_owned()).collect(),
            artifacts: Vec::new(),
            environment_inputs: Vec::new(),
            coverage_inputs: Vec::new(),
            inputs: Vec::new(),
        },
        spec("loc", &["do-harness", "loc"], &["**/*.rs"]),
        spec("deps", &["do-harness", "helpers", "deps"], &[]),
        spec("audit", &["do-harness", "helpers", "audit"], &[]),
        spec("commitlint", &["do-harness", "helpers", "commitlint"], &[]),
    ]
}

/// Loads configuration from `explicit` or from `<root>/do-harness.toml`.
///
/// A missing default file yields the built-in Rust pack; a missing explicit
/// file is an error.
///
/// # Errors
///
/// Returns an error when the selected file cannot be read or parsed.
pub async fn load(root: &Path, explicit: Option<&Path>) -> Result<Config> {
    Ok(load_raw(root, explicit).await?.0)
}

/// Parses configuration text and validates it.
///
/// The single parse entry point: `schema-version` is part of the struct, so a
/// file written by `migrate` and one hand-written before versioning both load
/// through here.
///
/// # Errors
///
/// Returns an error when the text is not valid TOML or fails validation.
pub fn parse_str(text: &str) -> Result<Config> {
    let cfg: Config = toml::from_str(text)?;
    cfg.validate()?;
    Ok(cfg)
}

mod plugins;

pub(crate) fn parse_at(root: &Path, text: &str) -> Result<Config> {
    let original_error = match parse_str(text) {
        Ok(cfg) => return Ok(cfg),
        Err(error) => error,
    };
    let mut document: toml::Value = toml::from_str(text)?;
    if !plugins::resolve(root, &mut document)? {
        return Err(original_error);
    }
    let cfg: Config = document.try_into()?;
    cfg.validate()?;
    Ok(cfg)
}

/// Loads the workspace configuration without entering a runtime.
///
/// `pr` subcommands are dispatched *inside* the async runtime, so a nested
/// `block_on` there would panic. They only need the declaration tables, never a
/// sensor definition, so the file is parsed synchronously and the result is
/// identical to [`load`] for every key they read.
///
/// # Errors
///
/// Returns an error when `do-harness.toml` exists but cannot be read or parsed.
pub fn load_sync(root: &Path) -> Result<Config> {
    let path = root.join("do-harness.toml");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(rust_default());
    };
    parse_at(root, &text).with_context(|| format!("invalid config file {}", path.display()))
}

/// Loads configuration plus the raw file bytes for policy fingerprinting.
///
/// The bytes are `None` when no file exists and the built-in Rust pack is
/// used; otherwise they are the exact bytes parsed into the config.
///
/// # Errors
///
/// Returns an error when the selected file cannot be read or parsed.
pub async fn load_raw(root: &Path, explicit: Option<&Path>) -> Result<(Config, Option<Vec<u8>>)> {
    let path = match explicit {
        Some(path) => path.to_path_buf(),
        None => root.join("do-harness.toml"),
    };
    if !path.exists() {
        if explicit.is_some() {
            anyhow::bail!("config file does not exist: {}", path.display());
        }
        return Ok((rust_default(), None));
    }
    let text = tokio::fs::read_to_string(&path)
        .await
        .with_context(|| format!("failed to read config file {}", path.display()))?;
    let cfg =
        parse_at(root, &text).with_context(|| format!("invalid config file {}", path.display()))?;
    Ok((cfg, Some(text.into_bytes())))
}

mod validate;

pub(crate) use validate::validate_contract_version;

/// Returns the built-in Rust configuration with the full sensor pack and the
/// feedback/verification/main/release signal sets.
pub fn rust_default() -> Config {
    let sensors = RUST_SENSORS.to_vec();
    let names: Vec<String> = sensors.iter().map(|s| s.name.clone()).collect();
    let mut signal_sets = BTreeMap::new();
    signal_sets.insert(
        "feedback".to_owned(),
        vec!["fmt".to_owned(), "check".to_owned(), "clippy".to_owned()],
    );
    let verification_names: Vec<String> =
        names.iter().filter(|n| *n != "coverage").cloned().collect();
    signal_sets.insert("verification".to_owned(), verification_names.clone());
    signal_sets.insert("main".to_owned(), verification_names);
    signal_sets.insert("release".to_owned(), names);
    Config {
        schema_version: crate::config::CONFIG_SCHEMA_VERSION,
        contract_version: None,
        language: None,
        hooks: HooksConfig {
            pre_commit: vec!["fmt".to_owned(), "loc".to_owned()],
            pre_push: vec![],
            protected_branches: Vec::new(),
        },
        env: BTreeMap::new(),
        signal_sets,
        sensors,
        jobs: None,
        repairs: Vec::new(),
        pr: crate::pr::author_policy::PrConfig::default(),
        generated_paths: Vec::new(),
        release: crate::config::ReleaseConfig::default(),
        loc: crate::config::LocConfig::default(),
        guides: crate::config::GuidesConfig::default(),
        eval_plan: EvalPlanConfig::default(),
    }
}

impl Config {
    /// Returns the effective sensor list: configured, the generic pack's
    /// empty list, or the built-in Rust pack.
    pub fn effective_sensors(&self) -> &[SensorSpec] {
        if !self.sensors.is_empty() {
            return &self.sensors;
        }
        if matches!(
            self.language.as_deref(),
            Some("generic" | "web" | "node" | "python" | "go")
        ) {
            return &[];
        }
        &RUST_SENSORS
    }

    /// Names of the effective sensors, in order.
    pub fn sensor_names(&self) -> Vec<String> {
        self.effective_sensors()
            .iter()
            .map(|s| s.name.clone())
            .collect()
    }
}

#[cfg(test)]
mod pack_tests;
#[cfg(test)]
mod tests;

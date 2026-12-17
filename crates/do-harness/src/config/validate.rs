//! Configuration validation and resource policy migration guards.
use super::release::ReleaseTargetKind;
use super::{Config, SUPPORTED_LANGUAGES, SensorSeverity};
use anyhow::{Context, Result};

impl Config {
    /// Rejects unsupported language pack identifiers, malformed signal-set
    /// names, dangling sensor references, duplicate entries in sets, and a
    /// zero `jobs` worker bound.
    pub(crate) fn validate(&self) -> Result<()> {
        if let Some(jobs) = self.jobs {
            if jobs == 0 {
                anyhow::bail!("jobs must be at least 1 (got 0)");
            }
        }
        if let Some(contract_version) = &self.contract_version {
            validate_contract_version(contract_version)?;
        }
        if let Some(language) = &self.language {
            if !SUPPORTED_LANGUAGES.contains(&language.as_str()) {
                anyhow::bail!(
                    "unsupported language pack '{language}' (supported: {})",
                    SUPPORTED_LANGUAGES.join(", ")
                );
            }
        }
        self.validate_release()?;
        self.validate_loc()?;
        self.validate_guides()?;
        let known: Vec<&str> = self
            .effective_sensors()
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        for sensor in &self.sensors {
            if sensor.timeout == Some(0)
                && sensor
                    .timeout_justification
                    .as_deref()
                    .is_none_or(|reason| reason.trim().is_empty())
            {
                anyhow::bail!(
                    "sensor '{}' timeout=0 requires timeout-justification",
                    sensor.name
                );
            }
            if let Some(bytes) = sensor.max_output_bytes {
                if !(super::MIN_OUTPUT_BYTES..=super::MAX_OUTPUT_BYTES).contains(&bytes) {
                    anyhow::bail!(
                        "sensor '{}' max-output-bytes must be between {} and {}",
                        sensor.name,
                        super::MIN_OUTPUT_BYTES,
                        super::MAX_OUTPUT_BYTES
                    );
                }
            }
            for key in sensor
                .redact_env
                .iter()
                .chain(sensor.environment_allowlist.iter().flatten())
                .chain(&sensor.environment_inputs)
            {
                if key.is_empty()
                    || !key.bytes().enumerate().all(|(i, b)| {
                        b == b'_' || b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit())
                    })
                {
                    anyhow::bail!(
                        "sensor '{}' has an invalid environment policy key",
                        sensor.name
                    );
                }
            }
            validate_globs(&sensor.name, "when-changed", &sensor.when_changed)?;
            validate_globs(&sensor.name, "artifacts", &sensor.artifacts)?;
            validate_globs(&sensor.name, "coverage-inputs", &sensor.coverage_inputs)?;
            validate_globs(&sensor.name, "inputs", &sensor.inputs)?;
            if sensor.allow_failure && sensor.severity == Some(SensorSeverity::Error) {
                anyhow::bail!(
                    "sensor '{}' sets both allow_failure = true and severity = \"error\"; \
                     use one severity source",
                    sensor.name
                );
            }
        }
        validate_repairs(&self.repairs, &known)?;
        for (set, names) in &self.signal_sets {
            if !is_valid_set_name(set) {
                anyhow::bail!(
                    "invalid signal set name '{set}' (use letters, digits, '.', '_' or '-')"
                );
            }
            let mut seen = std::collections::HashSet::new();
            for name in names {
                if !seen.insert(name) {
                    anyhow::bail!("duplicate sensor '{name}' in signal set '{set}'");
                }
                if !known.contains(&name.as_str()) {
                    anyhow::bail!(
                        "signal set '{set}' references unknown sensor '{name}' (available: {})",
                        known.join(", ")
                    );
                }
            }
        }
        validate_hook_references("hooks.pre-commit", &self.hooks.pre_commit, &known)?;
        validate_hook_references("hooks.pre-push", &self.hooks.pre_push, &known)?;
        Ok(())
    }
}

/// Rejects a declared `contract_version` that is not a plain
/// `MAJOR.MINOR.PATCH` semver — the same shape the release pipeline accepts.
///
/// Absent is valid (`None` parses as `0.0.0`); present must be well-formed, so
/// an adopter cannot pin a contract version the tool cannot compare.
pub(crate) fn validate_contract_version(version: &str) -> Result<()> {
    let parts: Vec<&str> = version.split('.').collect();
    if parts.len() != 3
        || parts
            .iter()
            .any(|part| part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        anyhow::bail!("contract_version must be MAJOR.MINOR.PATCH (got '{version}')");
    }
    Ok(())
}

/// Validates project-policy mechanical repairs against the known sensors.
fn validate_repairs(repairs: &[super::RepairSpec], known: &[&str]) -> Result<()> {
    for repair in repairs {
        if repair.sensor.trim().is_empty() {
            anyhow::bail!("repair must name the sensor it addresses");
        }
        if !known.contains(&repair.sensor.as_str()) {
            anyhow::bail!(
                "repair targets unknown sensor '{}' (available: {})",
                repair.sensor,
                known.join(", ")
            );
        }
        if repair.argv.is_empty() || repair.argv[0].trim().is_empty() {
            anyhow::bail!("repair for sensor '{}' must declare argv", repair.sensor);
        }
    }
    Ok(())
}

/// Validates that every non-empty hook sensor selection references a sensor
/// present in the effective sensor pack.
fn validate_hook_references(hook_key: &str, names: &[String], known: &[&str]) -> Result<()> {
    for name in names {
        if !known.contains(&name.as_str()) {
            anyhow::bail!(
                "{hook_key} references unknown sensor '{name}' (available: {})",
                known.join(", ")
            );
        }
    }
    Ok(())
}

/// Whether a `[signal-sets]` key is a safe set name and evidence-file stem.
fn is_valid_set_name(set: &str) -> bool {
    !set.is_empty()
        && set
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
}

/// Rejects glob patterns that cannot compile, so a typo fails at config load
/// instead of silently changing applicability or evidence at verify time.
fn validate_globs(sensor: &str, field: &str, patterns: &[String]) -> Result<()> {
    if patterns.is_empty() {
        return Ok(());
    }
    let mut builder = globset::GlobSetBuilder::new();
    for pattern in patterns {
        let path = std::path::Path::new(pattern);
        if path.is_absolute()
            || path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            anyhow::bail!("sensor '{sensor}' {field} patterns must stay workspace-relative");
        }
        let glob = globset::GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .with_context(|| {
                format!("sensor '{sensor}' has an invalid {field} pattern '{pattern}'")
            })?;
        builder.add(glob);
    }
    builder
        .build()
        .with_context(|| format!("sensor '{sensor}' has unusable {field} patterns"))?;
    Ok(())
}

impl Config {
    /// Rejects a `[loc]` scope that cannot be resolved inside the repository.
    ///
    /// The scope reaches the filesystem as `root.join(dir)`, so an absolute
    /// entry or one carrying `..` measures files this repository does not own.
    /// Both are configuration errors, not silent widening of the ceiling.
    fn validate_loc(&self) -> Result<()> {
        for root in &self.loc.roots {
            let candidate = std::path::Path::new(root);
            if root.trim().is_empty() {
                anyhow::bail!("[loc] roots declares an empty directory");
            }
            if candidate.has_root() {
                anyhow::bail!(
                    "[loc] root '{root}' is absolute or rooted; roots are repository-relative"
                );
            }
            if candidate
                .components()
                .any(|component| component == std::path::Component::ParentDir)
            {
                anyhow::bail!("[loc] root '{root}' escapes the repository; use a relative path");
            }
        }
        for ext in &self.loc.exts {
            if ext.trim().trim_start_matches('.').is_empty() {
                anyhow::bail!("[loc] exts declares an empty extension");
            }
        }
        Ok(())
    }

    /// Rejects an instruction budget that cannot express a policy.
    ///
    /// A zero-byte budget forbids every guide, which is a mistake rather than a
    /// strict rule, and a budget under one byte is unreachable for the same
    /// reason. The ceiling is otherwise unbounded: a repository on a large-context
    /// client may legitimately declare far more than the conservative default.
    fn validate_guides(&self) -> Result<()> {
        if let Some(0) = self.guides.budget_bytes {
            anyhow::bail!("[guides] budget-bytes must be at least 1; omit the key for no budget");
        }
        // A pattern the matcher cannot compile would silently widen to "no
        // exclusions", which reads as a budget failure in a scaffolded tree
        // rather than as the typo it is.
        for pattern in &self.guides.exclude {
            if pattern.trim().is_empty() {
                anyhow::bail!("[guides] exclude declares an empty pattern");
            }
            globset::GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()
                .with_context(|| format!("[guides] exclude pattern '{pattern}' is not a glob"))?;
        }
        Ok(())
    }

    /// Rejects a `[release]` table whose targets cannot do what they claim.
    ///
    /// The check is fail-closed in the same spirit as the parser: a target that
    /// names no path, a kind without the field it rewrites, a field its kind
    /// never reads, a rooted or escaping path, and an empty command are all
    /// configuration errors rather than silent no-ops.
    fn validate_release(&self) -> Result<()> {
        for target in &self.release.targets {
            if target.path.is_empty() {
                anyhow::bail!("a [release] target declares no path");
            }
            for path in target.path.iter() {
                let candidate = std::path::Path::new(path);
                if path.trim().is_empty() {
                    anyhow::bail!("a [release] target declares an empty path");
                }
                if candidate.has_root() {
                    anyhow::bail!(
                        "[release] target '{path}' is absolute or rooted; paths are repository-relative"
                    );
                }
                if candidate
                    .components()
                    .any(|component| component == std::path::Component::ParentDir)
                {
                    anyhow::bail!(
                        "[release] target '{path}' escapes the repository; use a relative path"
                    );
                }
            }
            if matches!(target.kind, ReleaseTargetKind::CargoDependencyPin)
                && target.keys.is_empty()
            {
                anyhow::bail!(
                    "[release] target '{}' is cargo-dependency-version without any keys",
                    target.path.iter().next().cloned().unwrap_or_default()
                );
            }
            if matches!(target.kind, ReleaseTargetKind::TextPin) && target.match_prefix.is_none() {
                anyhow::bail!(
                    "[release] target '{}' is text-version without `match`",
                    target.path.iter().next().cloned().unwrap_or_default()
                );
            }
            if !matches!(target.kind, ReleaseTargetKind::CargoDependencyPin)
                && !matches!(target.kind, ReleaseTargetKind::JsonField)
                && !target.keys.is_empty()
            {
                anyhow::bail!(
                    "[release] target '{}' sets `keys`, which kind {} never reads",
                    target.path.iter().next().cloned().unwrap_or_default(),
                    target.kind.as_str()
                );
            }
            if !matches!(target.kind, ReleaseTargetKind::TextPin) && target.match_prefix.is_some() {
                anyhow::bail!(
                    "[release] target '{}' sets `match`, which kind {} never reads",
                    target.path.iter().next().cloned().unwrap_or_default(),
                    target.kind.as_str()
                );
            }
        }
        for (label, step) in [
            ("lockfile", self.release.lockfile.as_ref()),
            ("man-page", self.release.man_page.as_ref()),
        ] {
            let Some(step) = step else {
                continue;
            };
            if step.command.is_empty() || step.command.first().is_some_and(String::is_empty) {
                anyhow::bail!("the [release] {label} command names no program");
            }
        }
        Ok(())
    }
}

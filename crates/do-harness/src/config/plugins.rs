//! Sensor plugin manifests and `[[sensors]] plugin` resolution.
//!
//! A sensor plugin is a reusable check distributed independently of the
//! adoption contract. A repository commits one TOML manifest per plugin under
//! `sensor-plugins/`; a `[[sensors]]` entry references the plugin by name via
//! `plugin = "<name>"` instead of spelling out `argv`. Resolution happens at
//! config load and rewrites the sensor into an ordinary `argv` sensor, so
//! every downstream surface — `verify`, `list`, evidence, provenance,
//! freshness — treats a plugin sensor identically to an inline one.
//!
//! Discovery is repository-relative and committed on purpose: a plugin
//! resolved from untracked local state would make evidence irreproducible
//! across checkouts. Plugins that must participate in evidence freshness
//! declare the manifest itself in `coverage-inputs` (see
//! `docs/sensor-plugins.md`).

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

/// Directory scanned for plugin manifests at the workspace root.
pub const PLUGIN_DIR: &str = "sensor-plugins";

/// Maximum schema version of a plugin manifest this binary understands.
pub const PLUGIN_SCHEMA_VERSION: u32 = 1;

/// A discovered `sensor-plugins/<name>.toml` manifest.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SensorPluginManifest {
    /// Manifest schema version; absent means 0, newer than
    /// [`PLUGIN_SCHEMA_VERSION`] fails closed.
    #[serde(default, rename = "schema-version")]
    pub schema_version: u32,
    /// Unique plugin name referenced by `[[sensors]] plugin`.
    pub name: String,
    /// Command line the CLI runs for the sensor, program first.
    pub argv: Vec<String>,
}

/// Reads every `sensor-plugins/*.toml` manifest under `root`.
///
/// A missing directory yields an empty map: the feature is opt-in, and a
/// repository without plugins behaves exactly as before. Every manifest
/// present must parse and be uniquely named; ambiguity fails closed instead
/// of resolving to an arbitrary winner.
///
/// # Errors
///
/// Returns an error when a manifest cannot be read or parsed, declares an
/// unsupported schema version, has an empty name or `argv`, or duplicates a
/// name already discovered.
pub fn discover(root: &Path) -> Result<BTreeMap<String, SensorPluginManifest>> {
    let dir = root.join(PLUGIN_DIR);
    let mut plugins = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(plugins);
    };
    let mut paths: Vec<_> = entries
        .filter_map(std::io::Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    paths.sort();
    for path in paths {
        let manifest = read_manifest(&path)?;
        if plugins.insert(manifest.name.clone(), manifest).is_some() {
            bail!("duplicate sensor plugin name in {}", path.display());
        }
    }
    Ok(plugins)
}

/// Parses and validates one manifest file, failing closed with its path.
fn read_manifest(path: &Path) -> Result<SensorPluginManifest> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read sensor plugin {}", path.display()))?;
    let manifest: SensorPluginManifest = toml::from_str(&text)
        .with_context(|| format!("invalid sensor plugin {}", path.display()))?;
    if manifest.schema_version > PLUGIN_SCHEMA_VERSION {
        bail!(
            "sensor plugin {} declares schema-version {} (this binary understands <= {})",
            path.display(),
            manifest.schema_version,
            PLUGIN_SCHEMA_VERSION
        );
    }
    if manifest.name.trim().is_empty() {
        bail!("sensor plugin {} has an empty name", path.display());
    }
    if manifest.argv.is_empty() || manifest.argv.first().is_some_and(String::is_empty) {
        bail!("sensor plugin {} has an empty argv", path.display());
    }
    Ok(manifest)
}

impl super::Config {
    /// Expands every `[[sensors]] plugin = "<name>"` reference into the
    /// manifest's `argv`, in place.
    ///
    /// A plugin sensor must not also declare `argv`, and the referenced
    /// plugin must exist: both fail closed rather than silently falling back
    /// to a different command.
    ///
    /// # Errors
    ///
    /// Returns an error when a plugin reference cannot be resolved.
    pub fn resolve_plugins(&mut self, root: &Path) -> Result<()> {
        let referenced: Vec<&str> = self
            .sensors
            .iter()
            .filter_map(|sensor| sensor.plugin.as_deref())
            .collect();
        if referenced.is_empty() {
            return Ok(());
        }
        let plugins = discover(root)?;
        for sensor in &mut self.sensors {
            let Some(name) = sensor.plugin.as_deref() else {
                continue;
            };
            if !sensor.argv.is_empty() {
                bail!(
                    "sensor '{}' declares both plugin '{name}' and argv",
                    sensor.name
                );
            }
            let Some(manifest) = plugins.get(name) else {
                bail!(
                    "sensor '{}' references unknown sensor plugin '{name}' (searched {}/)",
                    sensor.name,
                    PLUGIN_DIR
                );
            };
            sensor.argv = manifest.argv.clone();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn manifest(name: &str, argv: &[&str]) -> String {
        let quoted: Vec<String> = argv.iter().map(|a| format!("\"{a}\"")).collect();
        format!(
            "schema-version = 1\nname = \"{name}\"\nargv = [{}]\n",
            quoted.join(", ")
        )
    }

    #[test]
    fn missing_directory_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert!(discover(dir.path()).unwrap().is_empty());
    }

    #[test]
    fn manifest_roundtrip_and_discovery() {
        let dir = tempfile::tempdir().unwrap();
        let plugins = dir.path().join(PLUGIN_DIR);
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::write(
            plugins.join("ruff.toml"),
            manifest("ruff", &["ruff", "check", "."]),
        )
        .unwrap();
        let discovered = discover(dir.path()).unwrap();
        assert_eq!(discovered["ruff"].argv, ["ruff", "check", "."]);
    }

    #[test]
    fn duplicate_names_fail_closed() {
        let dir = tempfile::tempdir().unwrap();
        let plugins = dir.path().join(PLUGIN_DIR);
        std::fs::create_dir_all(&plugins).unwrap();
        for file in ["a.toml", "b.toml"] {
            std::fs::write(plugins.join(file), manifest("ruff", &["ruff"])).unwrap();
        }
        assert!(discover(dir.path()).is_err());
    }

    #[test]
    fn empty_argv_manifest_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let plugins = dir.path().join(PLUGIN_DIR);
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::write(plugins.join("bad.toml"), manifest("bad", &[])).unwrap();
        assert!(discover(dir.path()).is_err());
    }

    #[test]
    fn newer_schema_version_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let plugins = dir.path().join(PLUGIN_DIR);
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::write(
            plugins.join("future.toml"),
            manifest("future", &["true"]).replace("schema-version = 1", "schema-version = 2"),
        )
        .unwrap();
        assert!(discover(dir.path()).is_err());
    }

    #[test]
    fn plugin_reference_resolves_to_argv() {
        let dir = tempfile::tempdir().unwrap();
        let plugins = dir.path().join(PLUGIN_DIR);
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::write(
            plugins.join("ruff.toml"),
            manifest("ruff", &["ruff", "check", "."]),
        )
        .unwrap();
        let mut cfg = crate::config::parse_str(
            "[[sensors]]\nname = \"lint\"\nplugin = \"ruff\"\nseverity = \"warn\"\n",
        )
        .unwrap();
        cfg.resolve_plugins(dir.path()).unwrap();
        assert_eq!(cfg.sensors[0].argv, ["ruff", "check", "."]);
    }

    #[test]
    fn unknown_plugin_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg =
            crate::config::parse_str("[[sensors]]\nname = \"lint\"\nplugin = \"missing\"\n")
                .unwrap();
        assert!(cfg.resolve_plugins(dir.path()).is_err());
    }

    #[test]
    fn plugin_with_argv_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let plugins = dir.path().join(PLUGIN_DIR);
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::write(plugins.join("ruff.toml"), manifest("ruff", &["ruff"])).unwrap();
        assert!(
            crate::config::parse_str(
                "[[sensors]]\nname = \"lint\"\nplugin = \"ruff\"\nargv = [\"ruff\"]\n"
            )
            .is_err()
        );
    }

    #[test]
    fn config_without_plugins_is_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg =
            crate::config::parse_str("[[sensors]]\nname = \"fmt\"\nargv = [\"true\"]\n").unwrap();
        cfg.resolve_plugins(dir.path()).unwrap();
        assert_eq!(cfg.sensors[0].argv, ["true"]);
    }
}

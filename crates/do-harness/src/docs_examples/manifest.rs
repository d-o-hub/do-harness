//! The fixture manifest: what an `executable` example actually runs.
//!
//! Port of `load_fixture_manifest` in `scripts/doc_tools/examples.py`.
//! `tests/fixtures/docs-examples/manifest.toml` holds one entry per example id
//! (or a `fixture=` override), and each entry is the executable half of the
//! documentation contract: the command as printed, the setup steps needed
//! before it, the argv that runs it, its expected exit code, and the files it
//! must leave behind.
//!
//! A fixture may declare the hosts it can run on. The local installer shells
//! out to `scripts/test-install.sh`, which supports Linux and macOS only, so
//! the manifest names that scope instead of letting the example fail on Windows
//! for a reason that has nothing to do with the documentation.

use std::collections::BTreeMap;

use serde::Deserialize;

/// The hosts a fixture may name.
pub const PLATFORMS: [&str; 3] = ["linux", "darwin", "windows"];

/// This host, spelled the way a fixture's `platforms` list does.
#[must_use]
pub fn host_platform() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    }
}

/// A manifest failure: an unreadable, malformed, or unsupported manifest.
#[derive(Debug)]
pub struct ManifestError(pub String);

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ManifestError {}

#[derive(Debug, Deserialize)]
struct RawManifest {
    version: u32,
    #[serde(default)]
    fixtures: BTreeMap<String, Fixture>,
}

/// One fixture's contract.
#[derive(Debug, Clone, Deserialize)]
pub struct Fixture {
    /// Environment preparation steps, in order.
    #[serde(default)]
    pub setup_steps: Vec<String>,
    /// The command exactly as the document prints it (whitespace-normalized).
    #[serde(default)]
    pub displayed_command: String,
    /// The commands to run, in order.
    #[serde(default)]
    pub commands: Vec<CommandSpec>,
    /// Files the run must create (or leave absent).
    #[serde(default)]
    pub file_assertions: BTreeMap<String, FileAssertion>,
    /// Hosts this fixture can run on; absent means every host.
    #[serde(default)]
    pub platforms: Option<Vec<String>>,
    /// `installer` runs the release-artifact script instead of `commands`.
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
}

/// One command in a fixture.
#[derive(Debug, Clone, Deserialize)]
pub struct CommandSpec {
    /// Arguments after the binary name.
    pub argv: Vec<String>,
    /// The exit code the command must return (default 0).
    #[serde(default)]
    pub expected_exit: i32,
}

/// One file assertion.
#[derive(Debug, Clone, Deserialize)]
pub struct FileAssertion {
    /// Whether the file must exist (default true).
    #[serde(default = "default_true")]
    pub exists: bool,
    /// A substring the file must contain.
    #[serde(default)]
    pub contains: Option<String>,
}

fn default_true() -> bool {
    true
}

/// The fixtures, keyed by id.
#[derive(Debug, Default)]
pub struct Manifest {
    /// Every fixture in the manifest.
    pub fixtures: BTreeMap<String, Fixture>,
}

impl Manifest {
    /// Loads and validates the manifest at `path`.
    ///
    /// # Errors
    ///
    /// A missing file, unparsable TOML, an unsupported `version`, a malformed
    /// `[fixtures]` table, or an unknown host in a `platforms` list.
    pub fn load(path: &std::path::Path) -> Result<Self, ManifestError> {
        let text = std::fs::read_to_string(path).map_err(|error| {
            ManifestError(format!(
                "Fixture manifest not readable at {}: {error}",
                path.display()
            ))
        })?;
        let raw: RawManifest = toml::from_str(&text).map_err(|error| {
            ManifestError(format!(
                "Malformed fixture manifest at {}: {error}",
                path.display()
            ))
        })?;
        if raw.version != 1 {
            return Err(ManifestError(format!(
                "Unsupported fixture manifest version {} in {}",
                raw.version,
                path.display()
            )));
        }
        for (id, fixture) in &raw.fixtures {
            if let Some(platforms) = &fixture.platforms {
                let unknown: Vec<&str> = platforms
                    .iter()
                    .map(String::as_str)
                    .filter(|name| !PLATFORMS.contains(name))
                    .collect();
                if !unknown.is_empty() {
                    return Err(ManifestError(format!(
                        "Fixture '{id}' in {} declares unknown platform(s) {unknown:?}; \
                         allowed: {PLATFORMS:?}",
                        path.display()
                    )));
                }
            }
        }
        Ok(Self {
            fixtures: raw.fixtures,
        })
    }

    /// True when `fixture` is declared for a host other than this one.
    #[must_use]
    pub fn skips_this_host(fixture: &Fixture) -> bool {
        fixture
            .platforms
            .as_ref()
            .is_some_and(|platforms| !platforms.iter().any(|name| name == host_platform()))
    }
}

//! A fixture repository whose `[release]` table covers every target kind.
//!
//! Shaped so the negatives matter as much as the positives: `rust-version` and a
//! nested `"version"` key must survive a bump, the vendored `do-harness-libsql`
//! alias keeps its own version, and a crate that is not a target stays where it
//! is. `scripts/release-manager.sh` rewrites the same files from its hard-coded
//! list, so both implementations can be compared byte for byte.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;
#[cfg(unix)]
use std::process::Command;

use tempfile::{TempDir, tempdir};

use crate::support::{git, harness, run};

/// The version the fixture starts at.
pub const SEED: &str = "1.2.3";

/// A committed repository configured for `release prepare`.
pub struct Fixture {
    _dir: TempDir,
    pub root: PathBuf,
}

impl Fixture {
    /// Seeds the fixture at [`SEED`], committed and configured.
    pub fn new() -> Self {
        let dir = tempdir().unwrap();
        let root = dir.path().to_path_buf();
        git(&root, &["init", "-q", "-b", "main"]);
        let fixture = Self { _dir: dir, root };
        fixture.write("do-harness.toml", CONFIG);
        fixture.write("Cargo.toml", WORKSPACE_MANIFEST);
        fixture.write("crates/types/Cargo.toml", TYPES_MANIFEST);
        fixture.write("crates/app/Cargo.toml", APP_MANIFEST);
        fixture.write("crates/inner/Cargo.toml", INNER_MANIFEST);
        fixture.write("integrations/npm/package.json", PACKAGE_JSON);
        fixture.write(
            "integrations/npm/platforms/linux-x64/package.json",
            PLATFORM_JSON,
        );
        fixture.write("integrations/sdk-ts/package.json", SDK_TS_JSON);
        fixture.write(
            "integrations/sdk-python/do_harness_sdk/_version.py",
            VERSION_PY,
        );
        fixture.write("README.md", README);
        fixture.write("docs/adoption.md", README);
        fixture.commit("chore: seed");
        fixture
    }

    /// Writes `body` to `path`, creating parent directories.
    pub fn write(&self, path: &str, body: &str) {
        let target = self.root.join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(target, body).unwrap();
    }

    /// Reads `path` back.
    pub fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.join(path)).unwrap()
    }

    /// Stages everything and commits `message`.
    pub fn commit(&self, message: &str) {
        git(&self.root, &["add", "-A"]);
        git(
            &self.root,
            &["commit", "-q", "--allow-empty", "-m", message],
        );
    }

    /// Runs `release prepare` with `args`.
    pub fn prepare(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let mut command = harness(&self.root);
        command.arg("release").arg("prepare").args(args);
        run(&mut command)
    }

    /// Runs `release prepare <version>` with the two shell steps skipped.
    pub fn prepare_skipping_steps(&self, version: &str) -> (Option<i32>, String, String) {
        self.prepare(&[version, "--no-lock", "--no-man"])
    }

    /// Every configured file, relative, sorted — the set a comparison iterates.
    #[cfg(unix)]
    pub fn files(&self) -> Vec<String> {
        let mut files = Vec::new();
        collect(&self.root, &self.root, &mut files);
        files.sort();
        files
    }

    /// A copy of this fixture at `path`, so two runs start from one tree.
    #[cfg(unix)]
    pub fn copy_to(&self, path: &Path) {
        std::fs::create_dir_all(path).unwrap();
        for file in self.files() {
            let target = path.join(&file);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::copy(self.root.join(&file), target).unwrap();
        }
    }

    /// Runs the reference script's `prepare` against `root`.
    #[cfg(unix)]
    pub fn script_prepare(root: &Path, version: &str) -> (Option<i32>, String, String) {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/release-manager.sh");
        let mut command = Command::new("bash");
        command
            .arg(script)
            .arg("prepare")
            .arg(version)
            .arg("--root")
            .arg(root)
            .arg("--no-lock")
            .arg("--no-man");
        crate::support::isolate_command(&mut command);
        run(&mut command)
    }
}

/// Recursively collects files under `dir`, relative to `root`.
#[cfg(unix)]
fn collect(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            if name != ".git" {
                collect(root, &path, out);
            }
            continue;
        }
        out.push(
            path.strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .into_owned(),
        );
    }
}

const CONFIG: &str = r#"schema-version = 1

[release]

[release.lockfile]
command = ["cargo", "metadata", "--format-version", "1"]

[release.man-page]
command = ["true"]

[[release.targets]]
path = "Cargo.toml"
kind = "cargo-workspace-version"

[[release.targets]]
path = "crates/*/Cargo.toml"
kind = "cargo-dependency-version"
keys = ["do-harness-*"]

[[release.targets]]
path = "integrations/npm/package.json"
kind = "json-version"
keys = ["do-harness-*"]

[[release.targets]]
path = "integrations/npm/platforms/*/package.json"
kind = "json-version"

[[release.targets]]
path = "integrations/sdk-ts/package.json"
kind = "json-version"

[[release.targets]]
path = "integrations/sdk-python/do_harness_sdk/_version.py"
kind = "python-dunder-version"

[[release.targets]]
path = ["README.md", "docs/adoption.md"]
kind = "text-version"
match = "--version v"
"#;

const WORKSPACE_MANIFEST: &str = r#"[workspace]
members = ["crates/types", "crates/app", "crates/inner"]
resolver = "2"

[workspace.package]
version = "1.2.3"
edition = "2024"
rust-version = "1.85"
"#;

const TYPES_MANIFEST: &str = r#"[package]
name = "do-harness-types"
version = "1.2.3"
edition = "2024"
"#;

const APP_MANIFEST: &str = r#"[package]
name = "app"
version = "1.2.3"
edition = "2024"

[dependencies]
do-harness-types = { path = "../types", version = "1.2.3" }
libsql = { package = "do-harness-libsql", version = "0.9.30" }
serde = "1"
"#;

const INNER_MANIFEST: &str = r#"[package]
name = "inner"
version = "0.1.0"
edition = "2024"
"#;

const PACKAGE_JSON: &str = r#"{
  "name": "fixture",
  "version": "1.2.3",
  "private": true,
  "dependencies": {
    "do-harness-linux-x64": "1.2.3",
    "left-pad": "1.0.0"
  }
}
"#;

const PLATFORM_JSON: &str = r#"{
  "name": "do-harness-linux-x64",
  "version": "1.2.3",
  "os": ["linux"]
}
"#;

const SDK_TS_JSON: &str = r#"{
  "name": "do-harness-sdk",
  "version": "1.2.3",
  "type": "module"
}
"#;

const VERSION_PY: &str = r#""""Version of the fixture SDK."""

__version__ = "1.2.3"
"#;

const README: &str = r"# Fixture

```bash
curl -fsSL https://example.invalid/install.sh | sh -s -- --version v1.2.3
```

The unpinned form stays put:

```bash
curl -fsSL https://example.invalid/install.sh | sh
```
";

//! Scope resolution and TOML configuration parsing for `do-harness loc`.

use std::path::Path;

/// Directory names pruned during source discovery (matching `check-loc.sh`).
pub const PRUNE_NAMES: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    "build",
    "coverage",
    "vendor",
    ".next",
    "out",
    ".git",
];

/// Normalizes comma-separated roots, stripping leading `./` and trailing `/`.
#[must_use]
pub fn parse_roots(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw {
        for part in item.split(',') {
            let trimmed = part.trim();
            if !trimmed.is_empty() {
                let norm = trimmed.strip_prefix("./").unwrap_or(trimmed);
                let norm = norm.trim_end_matches('/');
                if !norm.is_empty() && !out.iter().any(|r| r == norm) {
                    out.push(norm.to_owned());
                }
            }
        }
    }
    out
}

/// Normalizes comma-separated extensions, stripping leading `.`.
#[must_use]
pub fn parse_exts(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw {
        for part in item.split(',') {
            let trimmed = part.trim();
            if !trimmed.is_empty() {
                let norm = trimmed.strip_prefix('.').unwrap_or(trimmed);
                if !norm.is_empty() && !out.iter().any(|e| e == norm) {
                    out.push(norm.to_owned());
                }
            }
        }
    }
    out
}

/// Extracts `--root` and `--ext` values from `argv` (e.g. `check-loc.sh --root web,src --ext ts,tsx`).
#[must_use]
pub fn parse_sensor_argv(argv: &[String]) -> (Vec<String>, Vec<String>) {
    let mut roots = Vec::new();
    let mut exts = Vec::new();
    let mut iter = argv.iter().peekable();
    while let Some(arg) = iter.next() {
        if arg == "--root" {
            if let Some(val) = iter.next() {
                roots.push(val.clone());
            }
        } else if let Some(val) = arg.strip_prefix("--root=") {
            roots.push(val.to_owned());
        } else if arg == "--ext" {
            if let Some(val) = iter.next() {
                exts.push(val.clone());
            }
        } else if let Some(val) = arg.strip_prefix("--ext=") {
            exts.push(val.to_owned());
        }
    }
    (parse_roots(&roots), parse_exts(&exts))
}

/// Resolved discovery scope for `loc`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocScope {
    pub roots: Vec<String>,
    pub exts: Vec<String>,
    pub roots_explicit: bool,
}

impl LocScope {
    /// Resolves roots and extensions given CLI overrides, config path, and repository root.
    #[must_use]
    pub fn resolve(
        root: &Path,
        config_path: Option<&Path>,
        cli_roots: &[String],
        cli_exts: &[String],
    ) -> Self {
        let parsed_cli_roots = parse_roots(cli_roots);
        let parsed_cli_exts = parse_exts(cli_exts);

        let config = load_config_info(root, config_path);
        let declared_roots = parse_roots(&config.loc_roots);
        let declared_exts = parse_exts(&config.loc_exts);

        let roots_explicit = !parsed_cli_roots.is_empty()
            || !config.sensor_roots.is_empty()
            || !declared_roots.is_empty();

        let roots = if !parsed_cli_roots.is_empty() {
            parsed_cli_roots
        } else if !config.sensor_roots.is_empty() {
            config.sensor_roots
        } else if !declared_roots.is_empty() {
            declared_roots
        } else if matches!(config.language.as_deref(), Some("generic" | "node" | "web")) {
            default_roots(true)
        } else {
            // A Cargo workspace whose members live at the top level
            // (`memory-core/src`, `memory-cli/src`, …) has no `src/` or
            // `crates/` to scan, so the fixed layout measured nothing and the
            // gate failed closed on a tree it could have measured (#858).
            workspace_roots(root).unwrap_or_else(|| default_roots(false))
        };

        let exts = if !parsed_cli_exts.is_empty() {
            parsed_cli_exts
        } else if !config.sensor_exts.is_empty() {
            config.sensor_exts
        } else if !declared_exts.is_empty() {
            declared_exts
        } else {
            default_exts(config.language.as_deref())
        };

        Self {
            roots,
            exts,
            roots_explicit,
        }
    }

    /// Human-readable rendering of the resolved roots under `root`.
    ///
    /// One spelling shared by the empty-scan report and the explicit-root
    /// error, so a caller comparing the two messages sees the same scope.
    #[must_use]
    pub fn roots_summary(&self, root: &Path) -> String {
        self.roots
            .iter()
            .map(|dir| format!("{}/{dir}", root.display()))
            .collect::<Vec<_>>()
            .join(" or ")
    }
}

/// The default roots for `language`: the polyglot layout, or the Rust one.
///
/// `web`/`node`/`generic` trees conventionally keep sources under
/// `packages/`, `apps/`, or `src/`; a plain Rust workspace under `src/` and
/// `crates/`.
#[must_use]
fn default_roots(polyglot: bool) -> Vec<String> {
    let dirs: &[&str] = if polyglot {
        &["packages", "apps", "src", "crates"]
    } else {
        &["src", "crates"]
    };
    dirs.iter().map(|dir| (*dir).to_owned()).collect()
}

/// Member directories of a Cargo workspace rooted at `root`, in manifest order.
///
/// Only the `[workspace] members` list is read: a `*` pattern inside a member
/// path expands to the directories that exist, which is the one glob form
/// Cargo's own manifest documents for members. `None` when the root is not a
/// workspace or declares no members, so the caller keeps its language defaults.
#[must_use]
pub fn workspace_roots(root: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(root.join("Cargo.toml")).ok()?;
    let manifest: toml::Value = toml::from_str(&text).ok()?;
    let members = manifest.get("workspace")?.get("members")?.as_array()?;
    let mut roots: Vec<String> = Vec::new();
    for member in members.iter().filter_map(toml::Value::as_str) {
        let member = member.trim().trim_start_matches("./").trim_end_matches('/');
        if member.is_empty() {
            continue;
        }
        if member.contains('*') {
            if let Some((prefix, _)) = member.split_once('*') {
                let prefix = prefix.trim_end_matches('/');
                let Ok(entries) = std::fs::read_dir(root.join(prefix)) else {
                    continue;
                };
                let mut expanded: Vec<String> = entries
                    .flatten()
                    .filter(|entry| entry.path().is_dir())
                    .filter_map(|entry| entry.file_name().to_str().map(ToOwned::to_owned))
                    .map(|name| format!("{prefix}/{name}"))
                    .collect();
                expanded.sort();
                roots.extend(expanded);
            }
            continue;
        }
        if root.join(member).is_dir() {
            roots.push(member.to_owned());
        }
    }
    roots.sort();
    roots.dedup();
    (!roots.is_empty()).then_some(roots)
}

/// The default extensions for `language`.
///
/// A `generic` workspace is the polyglot case the pack exists for, so its
/// defaults cover the languages a mixed tree actually holds: `ts`/`tsx`/`js`/`jsx`,
/// `rs`, `py`, and `css`. `node` and `web` stay on the front-end set, and a Rust
/// workspace measures `rs` alone.
#[must_use]
fn default_exts(language: Option<&str>) -> Vec<String> {
    let exts: &[&str] = match language {
        Some("generic") => &["ts", "tsx", "js", "jsx", "rs", "py", "css"],
        Some("node" | "web") => &["ts", "tsx", "js", "jsx", "rs"],
        _ => &["rs"],
    };
    exts.iter().map(|ext| (*ext).to_owned()).collect()
}

/// Scope declarations read from `do-harness.toml`.
#[derive(Debug, Default)]
struct ConfigInfo {
    language: Option<String>,
    sensor_roots: Vec<String>,
    sensor_exts: Vec<String>,
    loc_roots: Vec<String>,
    loc_exts: Vec<String>,
}

/// Helper reading language, `[loc]`, and the `loc` sensor argv from `do-harness.toml`.
///
/// An unreadable or invalid file yields the defaults: `loc` is a measurement,
/// and `verify`/`doctor` are what report a broken config, so a query command
/// must still answer.
fn load_config_info(root: &Path, explicit: Option<&Path>) -> ConfigInfo {
    let path = match explicit {
        Some(path) => path.to_path_buf(),
        None => root.join("do-harness.toml"),
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return ConfigInfo::default();
    };
    let Ok(cfg) = crate::config::parse_at(root, &text) else {
        return ConfigInfo::default();
    };

    let mut sensor_roots = Vec::new();
    let mut sensor_exts = Vec::new();
    for sensor in cfg.effective_sensors() {
        if sensor.name == "loc" {
            let (r, e) = parse_sensor_argv(&sensor.argv);
            sensor_roots.extend(r);
            sensor_exts.extend(e);
        }
    }

    ConfigInfo {
        language: cfg.language,
        sensor_roots,
        sensor_exts,
        loc_roots: cfg.loc.roots,
        loc_exts: cfg.loc.exts,
    }
}

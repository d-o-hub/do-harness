//! Instruction-payload measurement for the guide layer.
//!
//! A client limits an agent's project instructions in bytes, so a guide is only
//! usable if the payload it belongs to fits that limit. Two things make the
//! measurement non-obvious, and both live here so the verdict logic in
//! [`super`] stays readable:
//!
//! - The payload for a directory is not one file. An agent reads every
//!   `AGENTS.md` from the workspace root down to that directory, so a small
//!   nested guide inherits a large root guide's cost.
//! - The files are concatenated, so the joins count too. A one-byte separator
//!   per join is the difference between "exactly at the limit" and one over,
//!   which is why the acceptance cases pin it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::config::GuidesConfig;

use super::Diagnostic;

/// What a client puts between two guide files it loads into one context.
///
/// A newline is the smallest join a text client can use, so it is the floor
/// that cannot understate the payload an adopter is charged for.
const SEPARATOR: &str = "\n";

/// One guide file and the payload an agent loads to read it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GuideMeasurement {
    /// File the finding is about, relative to the workspace root.
    pub path: String,
    /// UTF-8 bytes in this file alone.
    pub bytes: usize,
    /// Bytes of every guide an agent reads for this file's directory,
    /// separators included.
    pub loaded_bytes: usize,
}

/// Measures every guide and reports the directories that exceed `budget`.
///
/// The diagnostic lands on the file the budget ends *inside*, which is the one
/// a reader has to start cutting: reporting it on the deepest guide would blame
/// a file whose own contribution may be a single line.
///
/// `budget` of `None` measures without reporting, so an adopter who has not
/// declared a limit still gets the number.
pub(super) fn measure(
    root: &Path,
    guides: &[PathBuf],
    config: &GuidesConfig,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<GuideMeasurement> {
    let budget = config.budget_bytes;
    let roots = payload_roots(config);
    let starts_payload = |path: &Path| {
        roots
            .iter()
            .any(|matcher| matcher.is_match(relative_path(root, path)))
    };
    let sizes: BTreeMap<PathBuf, usize> = guides
        .iter()
        .filter_map(|path| {
            let bytes = std::fs::metadata(path).ok()?.len();
            Some((path.clone(), usize::try_from(bytes).ok()?))
        })
        .collect();
    let mut measurements = Vec::with_capacity(guides.len());
    let mut reported: Vec<PathBuf> = Vec::new();
    for path in guides {
        let chain = chain(root, path, &sizes, &starts_payload);
        let loaded_bytes = payload_bytes(&chain);
        measurements.push(GuideMeasurement {
            path: relative(root, path),
            bytes: sizes.get(path).copied().unwrap_or_default(),
            loaded_bytes,
        });
        let Some(budget) = budget else {
            continue;
        };
        if loaded_bytes <= budget {
            continue;
        }
        let Some(crossing) = first_over(&chain, budget) else {
            continue;
        };
        if reported.contains(&crossing) {
            continue;
        }
        let crossing = relative(root, &crossing);
        reported.push(PathBuf::from(&crossing));
        diagnostics.push(Diagnostic::error(
            "guide-over-budget",
            Path::new(&crossing),
            0,
            format!(
                "{loaded_bytes} UTF-8 bytes of guidance load for {}, over the {budget}-byte \
                 budget; this file is where the budget runs out",
                directory_label(root, path)
            ),
        ));
    }
    measurements
}

/// The globs whose guides are payload roots rather than nested extensions.
fn payload_roots(config: &GuidesConfig) -> Vec<globset::GlobMatcher> {
    config
        .exclude
        .iter()
        .filter_map(|pattern| {
            globset::GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()
                .ok()
        })
        .map(|glob| glob.compile_matcher())
        .collect()
}

/// The guide files an agent reads for `path`, root first.
///
/// A payload root is the whole chain: it stands alone, and it is not inherited
/// by a deeper guide, so a scaffolded tree never pays for the repository's own
/// entry point.
fn chain(
    root: &Path,
    path: &Path,
    sizes: &BTreeMap<PathBuf, usize>,
    starts_payload: &dyn Fn(&Path) -> bool,
) -> Vec<(PathBuf, usize)> {
    if starts_payload(path) {
        return sizes
            .get_key_value(path)
            .map(|(found, bytes)| vec![(found.clone(), *bytes)])
            .unwrap_or_default();
    }
    let deepest = path.parent().unwrap_or(root);
    let mut chain = Vec::new();
    let mut current = PathBuf::from(root);
    loop {
        if let Some(guide) = sizes.get_key_value(&current.join("AGENTS.md")) {
            if !starts_payload(guide.0.as_path()) {
                chain.push((guide.0.clone(), *guide.1));
            }
        }
        if current == deepest || !current.starts_with(root) {
            break;
        }
        let Ok(remainder) = deepest.strip_prefix(&current) else {
            break;
        };
        let Some(component) = remainder.components().next() else {
            break;
        };
        current.push(component);
    }
    chain
}

/// Bytes of a chain once a client joins its files.
fn payload_bytes(chain: &[(PathBuf, usize)]) -> usize {
    let files: usize = chain.iter().map(|(_, bytes)| bytes).sum();
    let joins = chain.len().saturating_sub(1);
    files + joins * SEPARATOR.len()
}

/// The file the budget runs out inside, by cumulative payload.
fn first_over(chain: &[(PathBuf, usize)], budget: usize) -> Option<PathBuf> {
    let mut cumulative = 0usize;
    for (index, (path, bytes)) in chain.iter().enumerate() {
        if index > 0 {
            cumulative += SEPARATOR.len();
        }
        cumulative += bytes;
        if cumulative > budget {
            return Some(path.clone());
        }
    }
    None
}

/// A path relative to the workspace root, for a diagnostic and the JSON report.
///
/// Components are joined with `/` on every host: the report is a machine
/// contract, and `Path::display` would print `sub\AGENTS.md` on Windows, so a
/// consumer keyed on the path would see a different identifier per platform.
fn relative(root: &Path, path: &Path) -> String {
    relative_path(root, path)
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// The same path as a [`Path`], for glob matching.
fn relative_path<'a>(root: &Path, path: &'a Path) -> &'a Path {
    path.strip_prefix(root).unwrap_or(path)
}

/// The directory a payload is loaded for, as a diagnostic phrase.
fn directory_label(root: &Path, path: &Path) -> String {
    match path.parent() {
        Some(dir) if dir != root => format!("`{}`", relative(root, dir)),
        _ => "the workspace root".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn chain_of(entries: &[(&str, usize)]) -> Vec<(PathBuf, usize)> {
        entries
            .iter()
            .map(|(path, bytes)| (PathBuf::from(path), *bytes))
            .collect()
    }

    #[test]
    fn separators_count_towards_the_payload() {
        let chain = chain_of(&[("AGENTS.md", 10), ("nested/AGENTS.md", 10)]);
        assert_eq!(payload_bytes(&chain), 21);
    }

    #[test]
    fn the_budget_ends_inside_the_file_that_crosses_it() {
        let chain = chain_of(&[("AGENTS.md", 10), ("nested/AGENTS.md", 10)]);
        assert_eq!(first_over(&chain, 21), None, "the whole payload fits");
        assert_eq!(
            first_over(&chain, 20),
            Some(PathBuf::from("nested/AGENTS.md")),
            "the root exactly consumes a 20-byte budget, so the join crosses it"
        );
        assert_eq!(
            first_over(&chain, 10),
            Some(PathBuf::from("nested/AGENTS.md")),
            "the root alone is exactly the budget, which is not over it"
        );
        assert_eq!(first_over(&chain, 9), Some(PathBuf::from("AGENTS.md")));
    }

    #[test]
    fn a_reported_path_uses_forward_slashes_on_every_host() {
        // `join` builds the host's native separator, so on Windows this is
        // `root\sub\AGENTS.md` and only the normalisation makes it match.
        let root = PathBuf::from("workspace");
        let nested = root.join("sub").join("deeper").join("AGENTS.md");
        assert_eq!(relative(&root, &nested), "sub/deeper/AGENTS.md");
        assert_eq!(relative(&root, &root.join("AGENTS.md")), "AGENTS.md");
        assert_eq!(directory_label(&root, &nested), "`sub/deeper`");
    }
}

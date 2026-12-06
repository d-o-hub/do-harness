//! The link and anchor gate over the maintained inventory.
//!
//! Port of `scripts/doc_tools/links.py`. Every link in a maintained document
//! must resolve: an external URL is skipped, a same-repository `GitHub`
//! `blob`/`raw` URL is normalized to a local path, a fragment must match a
//! heading slug (or an explicit HTML anchor) in the target, and a path must not
//! escape the repository root. A canonical alias additionally warns when its
//! canonical target links outside the alias's own directory, because a
//! distribution that ships only the alias would cite a file it does not have.

use std::path::{Path, PathBuf};

use super::inventory::{self, Document, Inventory, InventoryError};
use super::markdown::{self, MarkdownDocument};

/// Schemes and prefixes that name something outside the checkout.
const NETWORK_PREFIXES: [&str; 7] = [
    "http://", "https://", "mailto:", "tel:", "ftp://", "data:", "//",
];

/// What a run found.
#[derive(Debug, Default)]
pub struct Report {
    /// Broken links, unreadable documents, and policy failures: exit 1.
    pub errors: Vec<String>,
    /// Distribution-context notices that do not fail the gate.
    pub warnings: Vec<String>,
    /// Maintained documents checked.
    pub maintained: usize,
    /// Canonical aliases checked.
    pub aliases: usize,
}

/// Runs the whole check for `root`.
///
/// # Errors
///
/// [`InventoryError`] when the policy or the discovery fails (exit 2); a broken
/// link is a [`Report`] entry, not an error.
pub fn check(root: &Path, contracts: &Path, local: bool) -> Result<Report, InventoryError> {
    let inventory = inventory::discover(root, contracts, local)?;
    let owner_repo = repo_owner_name(root);
    let mut checker = Checker {
        root: root.to_path_buf(),
        owner_repo,
        cache: std::collections::HashMap::new(),
        report: Report {
            maintained: inventory.maintained.len(),
            aliases: inventory.aliases.len(),
            ..Report::default()
        },
    };
    for document in &inventory.maintained {
        checker.verify_document(document);
    }
    checker.verify_aliases(&inventory);
    Ok(checker.report)
}

struct Checker {
    root: PathBuf,
    owner_repo: Option<String>,
    cache: std::collections::HashMap<String, Option<MarkdownDocument>>,
    report: Report,
}

impl Checker {
    fn document(&mut self, rel_path: &str) -> Option<&MarkdownDocument> {
        let normalized = crate::changes::normalize(rel_path);
        if !self.cache.contains_key(&normalized) {
            let full = self.root.join(&normalized);
            let parsed = std::fs::read_to_string(&full)
                .ok()
                .map(|text| markdown::parse(&text));
            if parsed.is_none() {
                self.report.errors.push(format!(
                    "{normalized}:1: Failed to read or parse markdown file"
                ));
            }
            self.cache.insert(normalized.clone(), parsed);
        }
        self.cache.get(&normalized).and_then(Option::as_ref)
    }

    fn verify_document(&mut self, document: &Document) {
        let Some(parsed) = self.document(&document.rel_path) else {
            return;
        };
        let links = parsed.links.clone();
        for link in links {
            self.verify_link(&document.rel_path, &link);
        }
    }

    fn verify_aliases(&mut self, inventory: &Inventory) {
        for alias in &inventory.aliases {
            let Some(target) = alias.canonical_target.as_deref() else {
                continue;
            };
            if !self.root.join(&alias.rel_path).exists() {
                self.report.errors.push(format!(
                    "{}:1: Canonical alias file does not exist",
                    alias.rel_path
                ));
                continue;
            }
            if !self.root.join(target).exists() {
                self.report.errors.push(format!(
                    "{}:1: Canonical target '{target}' does not exist",
                    alias.rel_path
                ));
                continue;
            }
            let Some(parsed) = self.document(target) else {
                continue;
            };
            let links = parsed.links.clone();
            let alias_dir = parent(&alias.rel_path);
            for link in links {
                if is_external(&link.raw_url) {
                    continue;
                }
                let path = link_path(&link.raw_url);
                if path.is_empty() {
                    continue;
                }
                let declared = normalize_join(&alias_dir, &path);
                if !self.root.join(&declared).exists() {
                    self.report.warnings.push(format!(
                        "{}:{}: distribution-context notice: link '{}' in canonical alias resolves outside alias directory",
                        alias.rel_path, link.line, path
                    ));
                }
            }
        }
    }

    fn verify_link(&mut self, source: &str, link: &markdown::ParsedLink) {
        let mut url = link.raw_url.clone();
        if is_external(&url) {
            match self.normalize_github_link(&url) {
                Some(normalized) => url = normalized,
                None => return,
            }
        }
        let (path, fragment) = split_target(&url);
        if path.is_empty() {
            if !fragment.is_empty()
                && fragment != "top"
                && !self
                    .document(source)
                    .is_some_and(|document| document.anchors.contains(&fragment))
            {
                self.report.errors.push(format!(
                    "{source}:{}: missing anchor '#{fragment}' in {source}",
                    link.line
                ));
            }
            return;
        }
        let source_dir = parent(source);
        let target_rel = normalize_join(&source_dir, &path);
        let root = std::fs::canonicalize(&self.root).unwrap_or_else(|_| self.root.clone());
        let target = std::fs::canonicalize(self.root.join(&target_rel));
        let inside = match &target {
            Ok(target) => target.starts_with(&root),
            Err(_) => !escapes_root(&target_rel),
        };
        if !inside {
            self.report.errors.push(format!(
                "{source}:{}: link target '{path}' escapes the repository root",
                link.line
            ));
            return;
        }
        if !self.root.join(&target_rel).exists() {
            self.report.errors.push(format!(
                "{source}:{}: broken link target '{path}' (file not found: {target_rel})",
                link.line
            ));
            return;
        }
        if fragment.is_empty() || fragment == "top" {
            return;
        }
        if target_rel.to_lowercase().ends_with(".md") {
            let missing = self
                .document(&target_rel)
                .is_some_and(|document| !document.anchors.contains(&fragment));
            if missing {
                self.report.errors.push(format!(
                    "{source}:{}: missing anchor '#{fragment}' in {target_rel}",
                    link.line
                ));
            }
        }
    }

    /// `https://github.com/<owner>/<repo>/blob/<ref>/<path>#<fragment>` in this
    /// repository becomes `<path>#<fragment>`; anything else returns `None`.
    fn normalize_github_link(&self, url: &str) -> Option<String> {
        let rest = url
            .strip_prefix("https://github.com/")
            .or_else(|| url.strip_prefix("http://github.com/"))
            .or_else(|| url.strip_prefix("HTTPS://GITHUB.COM/"))
            .or_else(|| url.strip_prefix("HTTP://GITHUB.COM/"))?;
        let mut parts = rest.splitn(3, '/');
        let owner = parts.next()?;
        let repo = parts.next()?.trim_end_matches(".git");
        let tail = parts.next()?;
        let path_and_fragment = tail
            .strip_prefix("blob/")
            .or_else(|| tail.strip_prefix("raw/"))?
            .split_once('/')
            .map(|(_, path)| path)?;
        if let Some(owner_repo) = &self.owner_repo {
            let (current_owner, current_repo) = owner_repo.split_once('/')?;
            if !owner.eq_ignore_ascii_case(current_owner)
                || !repo.eq_ignore_ascii_case(current_repo)
            {
                return None;
            }
            return Some(decode(path_and_fragment));
        }
        // No remote to compare against: accept only a path that resolves here.
        let path = path_and_fragment.split('#').next().unwrap_or_default();
        if self.root.join(decode(path)).exists() {
            Some(decode(path_and_fragment))
        } else {
            None
        }
    }
}

/// `<owner>/<repo>` from the `origin` remote, when it names `GitHub`.
fn repo_owner_name(root: &Path) -> Option<String> {
    let mut command = crate::changes::git_command(root);
    command.args(["remote", "get-url", "origin"]);
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let url = String::from_utf8(output.stdout).ok()?;
    let url = url.trim();
    let lowered = url.to_lowercase();
    let marker = "github.com";
    let start = lowered.find(marker)? + marker.len();
    let rest = url[start..].trim_start_matches([':', '/']);
    let mut parts = rest.splitn(3, '/');
    let owner = parts.next()?;
    let repo = parts.next()?.trim_end_matches(".git");
    Some(format!("{owner}/{repo}"))
}

fn is_external(url: &str) -> bool {
    NETWORK_PREFIXES
        .iter()
        .any(|prefix| url.to_lowercase().starts_with(prefix))
        || url.starts_with('/')
}

/// Splits a target into a percent-decoded path and fragment, dropping a query.
fn split_target(url: &str) -> (String, String) {
    let (before_fragment, fragment) = match url.split_once('#') {
        Some((path, fragment)) => (path, fragment),
        None => (url, ""),
    };
    let path = before_fragment.split('?').next().unwrap_or_default();
    (decode(path), decode(fragment))
}

fn link_path(url: &str) -> String {
    split_target(url).0
}

fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
            if let Some(byte) = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| value.to_owned())
}

fn parent(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((directory, _)) => directory.to_owned(),
        None => String::new(),
    }
}

/// Lexical join plus `.`/`..` resolution, always with forward slashes.
fn normalize_join(base: &str, path: &str) -> String {
    let joined = if base.is_empty() {
        path.to_owned()
    } else {
        format!("{base}/{path}")
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            // A `..` that has nothing left to consume stays in the result: it
            // is a real escape, not something to drop silently.
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// True when a lexically normalized relative path leaves the root.
fn escapes_root(rel: &str) -> bool {
    rel == ".." || rel.starts_with("../")
}

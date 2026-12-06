//! Documentation inventory: which documents `docs/contracts.toml` maintains,
//! and the canonical aliases that redirect to them.
//!
//! Port of `scripts/doc_tools/inventory.py`. The policy is a list of rules,
//! each classifying documents by exact path (specificity 10 000 + path length)
//! or by glob (1 000 + the literal prefix before the first wildcard), so a more
//! specific rule wins over a broader one. Two rules that tie for the top
//! specificity and disagree are a contradiction, not an arbitrary winner — a
//! policy whose answer depends on declaration order cannot be reasoned about.
//!
//! Discovery reads the git index (plus non-ignored untracked files in local
//! mode) instead of walking the filesystem, so `.gitignore`d scratch files and
//! build output never enter the inventory, and a fallback walk exists only for
//! a checkout without git.

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// What a rule says a document is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    /// A document whose links and examples are maintained.
    Maintained,
    /// A past artifact, kept for the record.
    Historical,
    /// A test fixture.
    Fixture,
    /// Third-party content.
    Vendored,
    /// A stub that redirects to a canonical document.
    CanonicalAlias,
}

impl Classification {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "maintained" => Some(Self::Maintained),
            "historical" => Some(Self::Historical),
            "fixture" => Some(Self::Fixture),
            "vendored" => Some(Self::Vendored),
            "canonical_alias" | "canonical alias" => Some(Self::CanonicalAlias),
            _ => None,
        }
    }
}

/// One document the policy classifies.
///
/// The classification itself is recorded by which list the document lands in,
/// so only the path and the alias target travel with it.
#[derive(Debug, Clone)]
pub struct Document {
    /// Repository-relative path with forward slashes.
    pub rel_path: String,
    /// The canonical document a `canonical_alias` points at.
    pub canonical_target: Option<String>,
}

/// The classified inventory of one checkout.
#[derive(Debug, Default)]
pub struct Inventory {
    /// Maintained documents, sorted by path.
    pub maintained: Vec<Document>,
    /// Canonical-alias documents, sorted by path.
    pub aliases: Vec<Document>,
}

/// A policy or discovery failure: always an exit-2 usage/environment error.
#[derive(Debug)]
pub struct InventoryError(pub String);

impl std::fmt::Display for InventoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InventoryError {}

#[derive(Debug, Deserialize)]
struct Policy {
    version: u32,
    rules: Vec<RawRule>,
}

#[derive(Debug, Deserialize)]
struct RawRule {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    glob: Option<String>,
    classification: String,
    reason: String,
    #[serde(default)]
    canonical_target: Option<String>,
}

/// One compiled rule.
#[derive(Debug)]
struct Rule {
    matcher: Matcher,
    specificity: usize,
    classification: Classification,
    canonical_target: Option<String>,
}

#[derive(Debug)]
enum Matcher {
    Exact(String),
    Glob(Vec<Segment>),
}

/// A compiled glob segment: `**` crosses `/`, `*` and `?` never do.
#[derive(Debug)]
enum Segment {
    Any,
    Star,
    One,
    Literal(String),
}

impl Rule {
    fn compile(raw: RawRule, index: usize) -> Result<Self, InventoryError> {
        let classification = Classification::parse(&raw.classification).ok_or_else(|| {
            InventoryError(format!(
                "Rule #{index} has invalid classification '{}'",
                raw.classification
            ))
        })?;
        let reason = raw.reason.trim().to_owned();
        if reason.is_empty() {
            return Err(InventoryError(format!(
                "Rule #{index} must specify a non-empty 'reason'"
            )));
        }
        if classification == Classification::CanonicalAlias && raw.canonical_target.is_none() {
            return Err(InventoryError(format!(
                "Canonical alias rule #{index} must specify 'canonical_target'"
            )));
        }
        let canonical_target = raw
            .canonical_target
            .as_deref()
            .map(|target| crate::changes::normalize(&target.replace('\\', "/")));
        match (raw.path, raw.glob) {
            (Some(path), _) => {
                let normalized = crate::changes::normalize(&path.replace('\\', "/"));
                Ok(Self {
                    matcher: Matcher::Exact(normalized.clone()),
                    specificity: 10_000 + normalized.len(),
                    classification,
                    canonical_target,
                })
            }
            (None, Some(glob)) => {
                let normalized = crate::changes::normalize(&glob.replace('\\', "/"));
                let literal_prefix = normalized
                    .split(['*', '?'])
                    .next()
                    .unwrap_or_default()
                    .len();
                Ok(Self {
                    matcher: Matcher::Glob(compile_glob(&normalized)),
                    specificity: 1_000 + literal_prefix,
                    classification,
                    canonical_target,
                })
            }
            (None, None) => Err(InventoryError(format!(
                "Rule #{index} must specify 'path' or 'glob'"
            ))),
        }
    }

    fn classify(&self, rel_path: &str) -> bool {
        match &self.matcher {
            Matcher::Exact(path) => path.eq_ignore_ascii_case(rel_path),
            Matcher::Glob(segments) => glob_matches(segments, &rel_path.to_lowercase()),
        }
    }
}

/// Compiles `**`, `*`, `?` and literals. Matching is case-insensitive, like the
/// reference implementation's `re.IGNORECASE` patterns.
fn compile_glob(pattern: &str) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut literal = String::new();
    let mut characters = pattern.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '*' => {
                if !literal.is_empty() {
                    segments.push(Segment::Literal(std::mem::take(&mut literal)));
                }
                if characters.peek() == Some(&'*') {
                    characters.next();
                    segments.push(Segment::Any);
                } else {
                    segments.push(Segment::Star);
                }
            }
            '?' => {
                if !literal.is_empty() {
                    segments.push(Segment::Literal(std::mem::take(&mut literal)));
                }
                segments.push(Segment::One);
            }
            other => literal.push(other.to_ascii_lowercase()),
        }
    }
    if !literal.is_empty() {
        segments.push(Segment::Literal(literal));
    }
    segments
}

fn glob_matches(segments: &[Segment], path: &str) -> bool {
    /// Backtracking match: a wildcard tries the shortest expansion first.
    fn walk(segments: &[Segment], bytes: &[u8], index: usize) -> bool {
        match segments.split_first() {
            None => index == bytes.len(),
            Some((Segment::Literal(literal), rest)) => {
                bytes[index..].starts_with(literal.as_bytes())
                    && walk(rest, bytes, index + literal.len())
            }
            Some((Segment::One, rest)) => {
                index < bytes.len() && bytes[index] != b'/' && walk(rest, bytes, index + 1)
            }
            Some((Segment::Star, rest)) => {
                let mut cursor = index;
                loop {
                    if walk(rest, bytes, cursor) {
                        return true;
                    }
                    if cursor >= bytes.len() || bytes[cursor] == b'/' {
                        return false;
                    }
                    cursor += 1;
                }
            }
            Some((Segment::Any, rest)) => {
                let mut cursor = index;
                loop {
                    if walk(rest, bytes, cursor) {
                        return true;
                    }
                    if cursor >= bytes.len() {
                        return false;
                    }
                    cursor += 1;
                }
            }
        }
    }
    walk(segments, path.as_bytes(), 0)
}

/// Loads and classifies the inventory for `root`.
///
/// # Errors
///
/// Fails closed: a missing policy, an unparsable rule, a contradiction, an
/// unclassified document, or an empty maintained inventory is an error rather
/// than an empty pass.
pub fn discover(root: &Path, contracts: &Path, local: bool) -> Result<Inventory, InventoryError> {
    let policy = load_policy(contracts)?;
    let mut rules = Vec::with_capacity(policy.rules.len());
    for (index, raw) in policy.rules.into_iter().enumerate() {
        rules.push(Rule::compile(raw, index + 1)?);
    }
    let files = markdown_files(root, local);
    let mut maintained = Vec::new();
    let mut aliases = Vec::new();
    let mut unclassified = Vec::new();
    let mut discovered: Vec<String> = files
        .into_iter()
        .filter(|rel| is_discoverable(rel, &rules))
        .collect();
    discovered.sort();
    discovered.dedup();
    for rel in discovered {
        match classify(&rules, &rel)? {
            None => unclassified.push(rel),
            Some(rule) if rule.classification == Classification::Maintained => {
                maintained.push(document(&rel, rule));
            }
            Some(rule) if rule.classification == Classification::CanonicalAlias => {
                aliases.push(document(&rel, rule));
            }
            Some(_) => {}
        }
    }
    if let Some(first) = unclassified.first() {
        return Err(InventoryError(format!(
            "Unclassified document(s) discovered without a matching rule in {}: {}",
            contracts.display(),
            if unclassified.len() > 1 {
                format!("{first} (+{} more)", unclassified.len() - 1)
            } else {
                first.clone()
            }
        )));
    }
    if maintained.is_empty() && aliases.is_empty() {
        return Err(InventoryError(format!(
            "Maintained documentation inventory in {} is empty",
            contracts.display()
        )));
    }
    Ok(Inventory {
        maintained,
        aliases,
    })
}

fn document(rel_path: &str, rule: &Rule) -> Document {
    Document {
        rel_path: rel_path.to_owned(),
        canonical_target: rule.canonical_target.clone(),
    }
}

fn is_discoverable(rel_path: &str, rules: &[Rule]) -> bool {
    let file_name = rel_path
        .rsplit('/')
        .next()
        .unwrap_or(rel_path)
        .to_lowercase();
    let is_readme = file_name.starts_with("readme");
    let under_docs = rel_path.starts_with("docs/");
    if is_readme || under_docs {
        return true;
    }
    rules.iter().any(|rule| {
        rule.classify(rel_path)
            && matches!(
                rule.classification,
                Classification::Maintained | Classification::CanonicalAlias
            )
    })
}

fn classify<'a>(rules: &'a [Rule], rel_path: &str) -> Result<Option<&'a Rule>, InventoryError> {
    let matches: Vec<&Rule> = rules
        .iter()
        .filter(|rule| rule.classify(rel_path))
        .collect();
    let Some(top) = matches.iter().map(|rule| rule.specificity).max() else {
        return Ok(None);
    };
    let winners: Vec<&&Rule> = matches
        .iter()
        .filter(|rule| rule.specificity == top)
        .collect();
    let first = winners[0];
    for other in &winners[1..] {
        if other.classification != first.classification
            || other.canonical_target != first.canonical_target
        {
            return Err(InventoryError(format!(
                "Contradictory rules match '{rel_path}' at specificity {top}: '{:?}' vs '{:?}'",
                other.classification, first.classification
            )));
        }
    }
    Ok(Some(first))
}

fn load_policy(contracts: &Path) -> Result<Policy, InventoryError> {
    let text = std::fs::read_to_string(contracts).map_err(|error| {
        InventoryError(format!(
            "Contracts policy file not readable at {}: {error}",
            contracts.display()
        ))
    })?;
    let policy: Policy = toml::from_str(&text).map_err(|error| {
        InventoryError(format!(
            "Failed to parse policy TOML at {}: {error}",
            contracts.display()
        ))
    })?;
    if policy.version != 1 {
        return Err(InventoryError(format!(
            "Unsupported contracts policy version {} in {} (expected version = 1)",
            policy.version,
            contracts.display()
        )));
    }
    if policy.rules.is_empty() {
        return Err(InventoryError(format!(
            "No rules defined in contracts policy at {}",
            contracts.display()
        )));
    }
    Ok(policy)
}

/// Markdown paths from the index (plus non-ignored untracked files), falling
/// back to a filesystem walk when git is unavailable.
fn markdown_files(root: &Path, local: bool) -> Vec<String> {
    let mut files = Vec::new();
    // A checkout without a usable git is walked instead: the reference
    // implementation treats an unreadable index as "enumerate the filesystem",
    // and an empty result is still refused by the inventory check.
    if let Ok(index) = run_ls_files(root, &["--cached"]) {
        files.extend(index.into_iter().filter(|path| is_markdown(path)));
        if local {
            if let Ok(untracked) = run_ls_files(root, &["--others", "--exclude-standard"]) {
                files.extend(untracked.into_iter().filter(|path| is_markdown(path)));
            }
        }
    }
    if files.is_empty() {
        files = walk_markdown(root);
    }
    files
}

fn run_ls_files(root: &Path, flags: &[&str]) -> Result<Vec<String>, InventoryError> {
    let mut command = crate::changes::git_command(root);
    command.args(["ls-files", "-z"]).args(flags);
    let output = command.output().map_err(|error| {
        InventoryError(format!("git is required to enumerate documents: {error}"))
    })?;
    if !output.status.success() {
        return Err(InventoryError(format!(
            "git ls-files failed in {}",
            root.display()
        )));
    }
    let mut paths = Vec::new();
    for raw in output.stdout.split(|byte| *byte == 0) {
        if raw.is_empty() {
            continue;
        }
        let path = std::str::from_utf8(raw).map_err(|_| {
            InventoryError("git reported a document path that is not UTF-8".to_owned())
        })?;
        paths.push(crate::changes::normalize(path));
    }
    Ok(paths)
}

fn is_markdown(path: &str) -> bool {
    path.to_lowercase().ends_with(".md")
}

fn walk_markdown(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut queue: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(directory) = queue.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name == ".git") {
                    continue;
                }
                queue.push(path);
            } else if path.to_string_lossy().to_lowercase().ends_with(".md") {
                if let Ok(relative) = path.strip_prefix(root) {
                    found.push(relative.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    found
}

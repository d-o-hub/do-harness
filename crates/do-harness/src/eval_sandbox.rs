//! Hermetic sandbox construction for `do-harness eval`.
//!
//! # Sandbox boundary (be explicit)
//!
//! "Hermetic" here means filesystem isolation only: the walkthrough and every
//! graded assertion run against a `tempfile` directory, so residue cannot
//! touch the caller's repository. The child process still runs with the
//! caller's privileges and full syscall access — there is **no** seccomp
//! filter, network namespace, cgroup, or gVisor-style sandbox. Do not run
//! walkthroughs from untrusted skills without an outer sandbox. The stderr
//! tail captured on failure is an observability bound, not containment.
//!
//! What the workspace *contains* is a separate question, answered by
//! [`InputPolicy`]: the grader's `evals/` never enters it, and the rest of the
//! repository is mirrored only as far as the fixture declares (#805).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// Entries of a skill directory that hold grader inputs.
///
/// These are the assertions, expected outcomes and walkthrough script: reading
/// them answers the task, so they are controller-owned and never mirrored into a
/// workspace an agent can search. Grading and the walkthrough still read the
/// real skill directory, so nothing the harness measures depends on the copy
/// (#805).
const GRADER_PRIVATE: [&str; 1] = ["evals"];

/// Which repository paths a sandbox mirrors for the evaluated subject to read.
///
/// The grader owns `evals/`, and everything else the subject may read is either
/// inside its own skill directory or a path the fixture declares. A legacy
/// (`fixture_version: 1`) fixture declares nothing, so the paths its own text
/// names are derived by [`referenced_paths`]; a `fixture_version: 2` fixture
/// names them explicitly and gets exactly that set, so an undeclared tree stays
/// out of the workspace instead of being inferred from prose (#805).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum InputPolicy {
    /// Legacy: mirror the repository paths the skill's own text names.
    Derived,
    /// Declared: mirror exactly these repository-relative entries.
    Declared(Vec<String>),
}

impl InputPolicy {
    /// Wire name shared by the report line and the JSON report.
    pub(super) fn source(&self) -> &'static str {
        match self {
            Self::Derived => "derived",
            Self::Declared(_) => "declared",
        }
    }

    /// Declared entry count; zero for a derived policy, which declares nothing.
    pub(super) fn declared(&self) -> usize {
        match self {
            Self::Derived => 0,
            Self::Declared(paths) => paths.len(),
        }
    }

    /// Repository-relative entries this policy mirrors.
    fn entries(&self, skill_dir: &Path) -> Vec<String> {
        match self {
            Self::Derived => referenced_paths(skill_dir),
            Self::Declared(paths) => paths.clone(),
        }
    }
}

/// A hermetic sandbox that mirrors a skill plus skill-creator into a temp dir.
///
/// The temp root becomes the workspace root for the walkthrough and every
/// graded assertion, so residue lands under the temp dir and the caller's
/// repository stays untouched.
pub(super) struct Sandbox {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Sandbox {
    /// Copies `skill_dir` and skill-creator into a fresh temp root shaped like
    /// a harness workspace, minus the grader inputs (see [`GRADER_PRIVATE`]).
    ///
    /// The repository paths mirrored for the subject come from `inputs`: a
    /// legacy fixture derives them from the paths its own files name
    /// (`scripts/publish-npm.sh`, `docs/releasing.md`, ...), while a declaring
    /// fixture supplies exactly the entries it declared. Only those paths are
    /// mirrored, never whole trees: agent mode builds one sandbox per case, so
    /// copying `integrations/` wholesale would move hundreds of kilobytes per
    /// case for files no assertion reads.
    ///
    /// Coupling to be aware of: mirrored paths are non-hidden entries, and
    /// `init::detect` falls back to the generic pack once the root has any. A
    /// skill that both names repo paths and runs `do-harness init` in its
    /// walkthrough would therefore measure generic-pack behavior; keep those
    /// two activities in separate skills.
    ///
    /// A skill directory that *is* `real_root` — the layout a product skill
    /// ships in — holds the whole checkout, so mirroring it would copy the
    /// repository into the workspace as the skill and hand the without-skill
    /// arm every product file the with-skill arm had. Only its guidance
    /// payload travels; anything else the subject may read is mirrored through
    /// `inputs` (#895).
    pub(super) fn for_skill(
        real_root: &Path,
        skill_dir: &Path,
        name: &str,
        inputs: &InputPolicy,
    ) -> Result<Sandbox> {
        Self::for_subject(real_root, skill_dir, skill_dir, name, inputs)
    }

    /// Keep declared and derived inputs on the controller revision while
    /// substituting only the guidance under test.
    pub(super) fn for_subject(
        real_root: &Path,
        skill_dir: &Path,
        subject: &Path,
        name: &str,
        inputs: &InputPolicy,
    ) -> Result<Sandbox> {
        let dir = tempfile::tempdir().context("failed to create eval sandbox")?;
        let root = dir.path().to_path_buf();
        let skills_root = root.join(".agents").join("skills");
        let dest_skill = skills_root.join(name);
        copy_gate_scripts(real_root, &skills_root)?;
        for rel in inputs.entries(skill_dir) {
            let src = real_root.join(&rel);
            let dest = root.join(&rel);
            if src.is_dir() {
                copy_if_dir(&src, &dest)?;
            } else if src.is_file() {
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent)
                        .with_context(|| format!("failed to create {}", parent.display()))?;
                }
                fs::copy(&src, &dest).with_context(|| {
                    format!("failed to copy {} -> {}", src.display(), dest.display())
                })?;
            }
        }
        if is_root_skill(real_root, skill_dir) {
            copy_guidance(subject, &dest_skill)?;
        } else {
            copy_dir_without(subject, &dest_skill, &GRADER_PRIVATE)?;
        }
        Ok(Sandbox { _dir: dir, root })
    }

    /// Path of the hermetic workspace root.
    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    /// Strips the guidance payload (`SKILL.md` + `references/`) from the
    /// mirrored skill so the identical walkthrough runs as the without-skill
    /// baseline. The grader-private `evals/` fixture is never mirrored
    /// (`GRADER_PRIVATE`), so the task data stays controller-owned. Skill Lift
    /// is the with-skill score minus the score measured here.
    pub(super) fn strip_guidance(&self, name: &str) -> Result<()> {
        let skill = self.root.join(".agents").join("skills").join(name);
        for payload in [skill.join("SKILL.md"), skill.join("references")] {
            if payload.is_file() || payload.is_symlink() {
                fs::remove_file(&payload)
                    .with_context(|| format!("failed to strip {}", payload.display()))?;
            } else if payload.is_dir() {
                fs::remove_dir_all(&payload)
                    .with_context(|| format!("failed to strip {}", payload.display()))?;
            }
        }
        Ok(())
    }

    /// Whether the skill's guidance payload is present again.
    ///
    /// The without-skill baseline strips guidance before running, but a
    /// walkthrough that bootstraps a workspace (for example `do-harness init`)
    /// can regenerate `SKILL.md` from the scaffolded template. The baseline
    /// then grades a copy of the very guidance it was supposed to measure
    /// without, so lift collapses toward zero and understates the skill. The
    /// caller checks this after the baseline run and reports lift as
    /// unmeasurable rather than publishing a contaminated number.
    pub(super) fn guidance_present(&self, name: &str) -> bool {
        let skill = self.root.join(".agents").join("skills").join(name);
        let skill_md = skill.join("SKILL.md");
        skill_md.is_file() || skill_md.is_symlink() || skill.join("references").is_dir()
    }
}

/// Mirrors skill-creator's `scripts/` directory into the sandbox recursively,
/// so nested helper directories do not abort the eval run.
fn copy_gate_scripts(real_root: &Path, skills_root: &Path) -> Result<()> {
    let gate_src = real_root
        .join(".agents")
        .join("skills")
        .join("skill-creator")
        .join("scripts");
    if !gate_src.is_dir() {
        return Ok(());
    }
    let dest_scripts = skills_root.join("skill-creator").join("scripts");
    fs::create_dir_all(&dest_scripts)
        .with_context(|| format!("failed to create {}", dest_scripts.display()))?;
    copy_dir(&gate_src, &dest_scripts)
}

/// Repository-relative paths a skill's own files name, the legacy
/// (`fixture_version: 1`) derivation of what its sandbox mirrors.
///
/// A declaring fixture skips this scan and supplies its `agent_inputs` instead
/// (#805); this remains the compatible behavior for the corpus that predates
/// the declaration.
///
/// Scans the skill's text for `scripts/...`, `docs/...`, `integrations/...`,
/// `.github/...`, and `crates/...` tokens. Whole-tree copies are deliberately
/// avoided (agent mode builds one sandbox per case), but the granularity
/// differs by tree:
///
/// * `scripts/...`, `docs/...`, and `.github/...` tokens mirror the exact named
///   file.
/// * `crates/...` tokens mirror the exact named file **only from files under
///   the skill's `evals/` directory**: a fixture that checks a source-level
///   contract (routes, counters, feature gates) can read the file it names,
///   while a prose mention in SKILL.md or a reference cannot drop a visible
///   `crates/` tree into the sandbox of a fixture that runs `init` (where any
///   non-hidden entry flips detection away from greenfield Rust). A bare
///   `crates/` copies nothing.
/// * `integrations/<pkg>/...` mirrors `integrations/<pkg>` wholesale, because an
///   `integrations/` entry is a self-contained package whose manifest defines
///   its own file closure. A repo script the skill invokes (e.g.
///   `scripts/publish-npm.sh`) reads that package's `platforms/`, `bin/`, and
///   `package.json`, none of which the skill text enumerates — copying only the
///   named leaf would break the real tool the skill is exercising.
///
/// Bare tree prefixes (`scripts/`) are dropped: a whole-tree copy would pull in
/// unrelated tools and, being non-hidden, could change what `init::detect` sees.
/// A `.github/` file is dot-prefixed, so mirroring one never affects detection.
pub(super) fn referenced_paths(skill_dir: &Path) -> Vec<String> {
    const PREFIXES: [&str; 5] = ["scripts/", "docs/", "integrations/", ".github/", "crates/"];
    let mut found: Vec<String> = Vec::new();
    let mut stack = vec![skill_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            // `crates/` is mirrored only from files under `evals/`: a fixture
            // that reads a named source file needs it in the sandbox, but a
            // prose mention elsewhere (a reference listing crate paths) must
            // not drop a visible `crates/` tree into a sandbox whose fixture
            // runs `init`, where any non-hidden entry flips language detection
            // away from greenfield Rust.
            let in_evals = path
                .strip_prefix(skill_dir)
                .is_ok_and(|relative| relative.starts_with("evals"));
            for raw in text.split(|c: char| c.is_whitespace() || c == '`' || c == '"' || c == '\'')
            {
                // `.` is deliberately absent from the trim set: a leading dot
                // is significant (`.github/...`), and a trailing sentence
                // period is already stripped by `trim_end_matches` below.
                let token = raw.trim_matches(|c: char| {
                    c == '(' || c == ')' || c == ',' || c == ':' || c == '|'
                });
                let Some((prefix, start)) = PREFIXES
                    .iter()
                    .find_map(|prefix| token.find(prefix).map(|start| (*prefix, start)))
                else {
                    continue;
                };
                if prefix == "crates/" && !in_evals {
                    continue;
                }
                let cleaned: String = token[start..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'))
                    .collect();
                let cleaned = cleaned.trim_end_matches(['/', '.', '-']).to_owned();
                // Require something below a known tree: a bare prefix names no
                // concrete artifact.
                let Some((head, rest)) = cleaned.split_once('/') else {
                    continue;
                };
                if rest.is_empty() {
                    continue;
                }
                let mirror = if head == "integrations" {
                    match rest.split_once('/') {
                        Some((pkg, _)) if !pkg.is_empty() => format!("{head}/{pkg}"),
                        _ => cleaned.clone(),
                    }
                } else {
                    cleaned.clone()
                };
                if !found.contains(&mirror) {
                    found.push(mirror);
                }
            }
        }
    }
    found.sort();
    found
}

/// Copies `src` into `dest` when `src` is a directory; a missing source is not
/// an error so a skill can be evaluated in a workspace without that tree.
fn copy_if_dir(src: &Path, dest: &Path) -> Result<()> {
    if !src.is_dir() {
        return Ok(());
    }
    copy_dir(src, dest)
}

/// Recursively copies `src` into `dest`.
///
/// Build/bytecode caches are skipped. They are interpreter- or machine-specific
/// (`__pycache__` here) and cannot appear in a committed tree, so copying them
/// would add noise and size to every sandbox — and in agent mode a sandbox is
/// built per eval case. The eval result must not depend on whether a developer
/// happened to run the scripts locally first.
fn copy_dir(src: &Path, dest: &Path) -> Result<()> {
    copy_dir_without(src, dest, &[])
}

/// Whether `skill_dir` is the repository root itself, the layout a product
/// skill ships in (#895).
///
/// Canonicalized on both sides so a caller-supplied `--root` spelling, a
/// symlinked checkout or a snapshot path compares equal to the directory the
/// skill was resolved from.
fn is_root_skill(real_root: &Path, skill_dir: &Path) -> bool {
    match (fs::canonicalize(real_root), fs::canonicalize(skill_dir)) {
        (Ok(root), Ok(skill)) => root == skill,
        _ => real_root == skill_dir,
    }
}

/// Copies only a skill's guidance payload: `SKILL.md` and `references/`.
///
/// A root skill's other entries are the repository's product files, so they
/// are never mirrored as skill assets: the fixture declares what the subject
/// may read, and an undeclared tree stays out of both arms (#895).
fn copy_guidance(skill_dir: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest).with_context(|| format!("failed to create {}", dest.display()))?;
    let skill_md = skill_dir.join("SKILL.md");
    if skill_md.is_file() {
        let to = dest.join("SKILL.md");
        fs::copy(&skill_md, &to).with_context(|| {
            format!("failed to copy {} -> {}", skill_md.display(), to.display())
        })?;
    }
    let references = skill_dir.join("references");
    if references.is_dir() {
        copy_dir(&references, &dest.join("references"))?;
    }
    Ok(())
}

/// Copies a tree, leaving out the named top-level entries.
///
/// The exclusion is top-level only and matched exactly: a nested `evals`
/// directory is a skill's own asset, while the root one is the grader's.
fn copy_dir_without(src: &Path, dest: &Path, skip: &[&str]) -> Result<()> {
    fs::create_dir_all(dest).with_context(|| format!("failed to create {}", dest.display()))?;
    for entry in fs::read_dir(src).with_context(|| format!("failed to read {}", src.display()))? {
        let entry = entry?;
        let name = entry.file_name();
        if is_cache_entry(&name) || skip.iter().any(|skipped| name == *skipped) {
            continue;
        }
        let from = entry.path();
        let to = dest.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            fs::copy(&from, &to).with_context(|| {
                format!("failed to copy {} -> {}", from.display(), to.display())
            })?;
        }
    }
    Ok(())
}

/// Whether a directory entry is a regenerable build/bytecode cache.
pub(super) fn is_cache_entry(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy();
    name == "__pycache__" || name.ends_with(".pyc") || name.ends_with(".pyo")
}

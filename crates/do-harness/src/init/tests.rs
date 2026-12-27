//! Unit tests for `do-harness init` (`init.rs`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::skills::SKILLS;
use super::*;

mod commitlint;
mod context_sanitization;
mod node;
mod release;
mod release_package_json;
mod release_published;
mod skills;
mod web;

/// Default init options with an explicit language.
fn opts(language: Option<Language>) -> InitOpts {
    InitOpts {
        language,
        force: false,
        no_seed: false,
        minimal: false,
        no_gitignore: false,
        dry_run: false,
    }
}

#[tokio::test(flavor = "current_thread")]
async fn init_rust_scaffolds_full_workspace() {
    let dir = tempfile::tempdir().unwrap();

    let report = init_workspace(dir.path(), &opts(Some(Language::Rust)))
        .await
        .unwrap();

    assert!(report.written.contains(&"AGENTS.md".to_owned()));
    assert!(report.written.contains(&"USE_RESTRICTIONS.md".to_owned()));
    assert!(report.written.contains(&"do-harness.toml".to_owned()));
    assert!(report.written.contains(&"plans/invariants.json".to_owned()));
    assert!(report.written.contains(&"scripts/check-loc.sh".to_owned()));
    assert!(
        report
            .written
            .contains(&".agents/skills/harness/SKILL.md".to_owned())
    );
    assert_eq!(report.seeded, 3);
    assert_eq!(report.language, Language::Rust);
    let config = fs::read_to_string(dir.path().join("do-harness.toml")).unwrap();
    assert!(config.contains("language = \"rust\""));
    assert!(config.contains("[signal-sets]"));
    assert!(dir.path().join(".do-harness/agent_state.db").exists());
}

#[tokio::test(flavor = "current_thread")]
async fn init_agents_contract_embeds_pinned_installer() {
    let dir = tempfile::tempdir().unwrap();

    init_workspace(dir.path(), &opts(Some(Language::Rust)))
        .await
        .unwrap();

    let agents = fs::read_to_string(dir.path().join("AGENTS.md")).unwrap();
    assert!(agents.contains(&format!("--version v{}", env!("CARGO_PKG_VERSION"))));
    assert!(!agents.contains("{{VERSION}}"));
}

#[tokio::test(flavor = "current_thread")]
async fn init_generic_has_no_loc_script() {
    let dir = tempfile::tempdir().unwrap();

    let report = init_workspace(dir.path(), &opts(Some(Language::Generic)))
        .await
        .unwrap();

    assert!(!report.written.iter().any(|p| p == "scripts/check-loc.sh"));
    assert!(
        report
            .written
            .contains(&"scripts/check-tracker-drift.sh".to_owned()),
        "the language-agnostic drift check ships for every scaffold"
    );
    let config = fs::read_to_string(dir.path().join("do-harness.toml")).unwrap();
    assert!(config.contains("language = \"generic\""));
    assert_eq!(report.seeded, 2);
}

#[tokio::test(flavor = "current_thread")]
async fn init_is_idempotent_without_force() {
    let dir = tempfile::tempdir().unwrap();
    let opts = opts(Some(Language::Rust));
    init_workspace(dir.path(), &opts).await.unwrap();

    let report = init_workspace(dir.path(), &opts).await.unwrap();

    assert_eq!(report.written.len(), 0);
    assert!(report.skipped.contains(&"do-harness.toml".to_owned()));
    assert!(report.skipped.contains(&"USE_RESTRICTIONS.md".to_owned()));
}

#[tokio::test(flavor = "current_thread")]
async fn init_rust_scaffolds_skill_creator_and_evals() {
    let dir = tempfile::tempdir().unwrap();

    let report = init_workspace(dir.path(), &opts(Some(Language::Rust)))
        .await
        .unwrap();

    assert_eq!(report.skills, SKILLS.len());
    for spec in SKILLS {
        let name = spec.name;
        let skill_dir = dir.path().join(".agents/skills").join(name);
        assert!(skill_dir.join("SKILL.md").is_file(), "{name} SKILL.md");
        assert!(
            skill_dir.join("evals/evals.json").is_file(),
            "{name} evals.json"
        );
    }
    // Development-methodology skills are not scaffolded into adopters.
    for dev_skill in [
        "htn-planner",
        "spike-runner",
        "event-modeler",
        "skill-distiller",
    ] {
        assert!(
            !dir.path().join(".agents/skills").join(dev_skill).exists(),
            "{dev_skill} must not be scaffolded"
        );
    }
    let creator_dir = dir.path().join(".agents/skills/skill-creator");
    assert!(creator_dir.join("SKILL.md").is_file());
    assert!(creator_dir.join("scripts/init_skill.py").is_file());
    let quick = creator_dir.join("scripts/quick_validate.py");
    assert!(quick.is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&quick).unwrap().permissions().mode();
        assert!(mode & 0o111 != 0, "quick_validate.py must be executable");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn init_appends_gitignore_entries() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(".gitignore"), "# existing\n").unwrap();

    init_workspace(dir.path(), &opts(Some(Language::Generic)))
        .await
        .unwrap();

    let text = fs::read_to_string(dir.path().join(".gitignore")).unwrap();
    assert!(text.contains(".do-harness/"));
    assert!(text.contains(".agents/events/"));
    assert!(text.contains("# existing"));
}

/// The Rust pack's own build output must be ignored: its sensors run Cargo
/// (`target/`) and `cargo llvm-cov` (`lcov.info`), and untracked nonignored
/// files are sensor input identity, so an unignored build invalidates the
/// scaffolded verify run it was created by.
#[tokio::test(flavor = "current_thread")]
async fn init_rust_gitignore_covers_build_output() {
    let dir = tempfile::tempdir().unwrap();

    init_workspace(dir.path(), &opts(Some(Language::Rust)))
        .await
        .unwrap();

    let text = fs::read_to_string(dir.path().join(".gitignore")).unwrap();
    assert!(text.lines().any(|line| line == "/target"), "{text}");
    assert!(text.lines().any(|line| line == "/lcov.info"), "{text}");
}

/// Language-neutral packs keep a language-neutral ignore file: build entries
/// are Rust-only.
#[tokio::test(flavor = "current_thread")]
async fn init_generic_gitignore_stays_language_neutral() {
    let dir = tempfile::tempdir().unwrap();

    init_workspace(dir.path(), &opts(Some(Language::Generic)))
        .await
        .unwrap();

    let text = fs::read_to_string(dir.path().join(".gitignore")).unwrap();
    assert!(!text.contains("/target"), "{text}");
    assert!(!text.contains("/lcov.info"), "{text}");
}

#[tokio::test(flavor = "current_thread")]
async fn init_rust_writes_crate_when_manifest_absent() {
    let dir = tempfile::tempdir().unwrap();

    let report = init_workspace(dir.path(), &opts(Some(Language::Rust)))
        .await
        .unwrap();

    assert!(report.written.contains(&"Cargo.toml".to_owned()));
    assert!(report.written.contains(&"src/lib.rs".to_owned()));
    let manifest = fs::read_to_string(dir.path().join("Cargo.toml")).unwrap();
    assert!(manifest.contains("edition = \"2024\""));
    assert!(dir.path().join("src/lib.rs").is_file());
}

#[tokio::test(flavor = "current_thread")]
async fn init_rust_leaves_existing_crate_untouched() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"real\"\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/lib.rs"), "pub fn real() {}\n").unwrap();

    let report = init_workspace(dir.path(), &opts(Some(Language::Rust)))
        .await
        .unwrap();

    assert!(report.skipped.contains(&"Cargo.toml".to_owned()));
    assert!(!report.written.iter().any(|p| p == "src/lib.rs"));
    let manifest = fs::read_to_string(dir.path().join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains("\"real\""),
        "existing manifest overwritten"
    );
    let lib = fs::read_to_string(dir.path().join("src/lib.rs")).unwrap();
    assert_eq!(lib, "pub fn real() {}\n", "existing lib overwritten");
}

#[tokio::test(flavor = "current_thread")]
async fn init_rust_never_overwrites_crate_even_with_force() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"real\"\n",
    )
    .unwrap();
    let mut force = opts(Some(Language::Rust));
    force.force = true;

    let report = init_workspace(dir.path(), &force).await.unwrap();

    assert!(report.skipped.contains(&"Cargo.toml".to_owned()));
    let manifest = fs::read_to_string(dir.path().join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains("\"real\""),
        "force overwrote a real manifest"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn init_generic_writes_no_crate() {
    let dir = tempfile::tempdir().unwrap();

    let report = init_workspace(dir.path(), &opts(Some(Language::Generic)))
        .await
        .unwrap();

    assert!(!report.written.iter().any(|p| p == "Cargo.toml"));
    assert!(!dir.path().join("Cargo.toml").exists());
}

/// A `Cargo.toml` in the target directory selects the Rust pack by default.
#[tokio::test(flavor = "current_thread")]
async fn init_detects_rust_from_manifest() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"real\"\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/lib.rs"), "pub fn real() {}\n").unwrap();

    let report = init_workspace(dir.path(), &opts(None)).await.unwrap();

    assert_eq!(report.language, Language::Rust);
    assert!(report.detected.iter().any(|f| f == "Cargo.toml"));
    assert!(report.detected.iter().any(|f| f == "Rust crate"));
    let manifest = fs::read_to_string(dir.path().join("Cargo.toml")).unwrap();
    assert!(manifest.contains("\"real\""));
}

/// A non-Rust project without `--language` gets the generic pack.
#[tokio::test(flavor = "current_thread")]
async fn init_detects_generic_from_package_json() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("package.json"), "{}\n").unwrap();
    let report = init_workspace(dir.path(), &opts(None)).await.unwrap();

    assert_eq!(report.language, Language::Generic);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == super::diagnostic::code::NO_SUPPORTED_NODE_COMMANDS),
        "an unsupported package.json must surface a diagnostic: {:?}",
        report.diagnostics
    );
    assert!(!dir.path().join("Cargo.toml").exists());
    let config = fs::read_to_string(dir.path().join("do-harness.toml")).unwrap();
    assert!(config.contains("language = \"generic\""));
}

/// `--minimal` skips skill scaffolding but keeps the harness contract.
#[tokio::test(flavor = "current_thread")]
async fn init_minimal_skips_skills() {
    let dir = tempfile::tempdir().unwrap();
    let mut minimal = opts(Some(Language::Rust));
    minimal.minimal = true;

    let report = init_workspace(dir.path(), &minimal).await.unwrap();

    assert_eq!(report.skills, 0);
    assert!(!dir.path().join(".agents/skills").exists());
    assert!(dir.path().join("AGENTS.md").is_file());
    assert!(dir.path().join("USE_RESTRICTIONS.md").is_file());
}

/// `--no-gitignore` leaves the ignore file absent.
#[tokio::test(flavor = "current_thread")]
async fn init_no_gitignore_skips_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut no_gitignore = opts(Some(Language::Generic));
    no_gitignore.no_gitignore = true;

    init_workspace(dir.path(), &no_gitignore).await.unwrap();

    assert!(!dir.path().join(".gitignore").exists());
}

/// `--no-seed` leaves the state database without seeded invariants.
#[tokio::test(flavor = "current_thread")]
async fn init_no_seed_skips_seeding() {
    let dir = tempfile::tempdir().unwrap();
    let mut no_seed = opts(Some(Language::Rust));
    no_seed.no_seed = true;

    let report = init_workspace(dir.path(), &no_seed).await.unwrap();

    assert_eq!(report.seeded, 0);
    assert!(!dir.path().join(".do-harness/agent_state.db").exists());
}

/// The generated pack must always ship a real `test` gate. The wrapper prefers
/// nextest and falls back to `cargo test` behind its own zero-test guard, so a
/// host without nextest still runs the suite instead of losing the sensor —
/// which is what made `init` report a green baseline that never ran a test.
#[tokio::test(flavor = "current_thread")]
async fn generated_test_sensor_uses_the_fallback_wrapper() {
    let dir = tempfile::tempdir().unwrap();
    init_workspace(dir.path(), &opts(Some(Language::Rust)))
        .await
        .unwrap();
    let path = dir.path().join("do-harness.toml");
    let cfg = crate::config::load(dir.path(), Some(&path)).await.unwrap();
    let test = cfg
        .sensors
        .iter()
        .find(|spec| spec.name == "test")
        .expect("the generated pack must ship a test sensor");
    assert_eq!(
        test.argv,
        vec!["bash".to_owned(), "scripts/check-test.sh".to_owned()],
        "the test sensor must go through the nextest/cargo-test wrapper"
    );
    assert!(
        dir.path().join("scripts/check-test.sh").exists(),
        "the wrapper the sensor names must be scaffolded"
    );
}

/// The generated `feedback` set must name every sensor the generated
/// `pre-commit` hook runs.
///
/// The set is the fast loop and the hook is that same loop invoked at commit
/// time, so a set that omitted one of them would be a weaker check than the
/// commit it stands for — which is how `loc` came to be in the hook but not in
/// the set. The rust pack's `feedback` may hold more (`check`, `clippy`) than
/// the hook runs; it must not hold less.
#[tokio::test(flavor = "current_thread")]
async fn generated_feedback_set_covers_the_pre_commit_hook() {
    let dir = tempfile::tempdir().unwrap();
    init_workspace(dir.path(), &opts(Some(Language::Rust)))
        .await
        .unwrap();
    let path = dir.path().join("do-harness.toml");
    let cfg = crate::config::load(dir.path(), Some(&path)).await.unwrap();
    assert_fast_loop_covers_the_hook(&cfg.hooks.pre_commit, &cfg.signal_sets["feedback"]);
}

/// The repository's own policy holds the same rule as the generated one, so the
/// two cannot drift apart: this repository's hook and set are what its
/// contributors actually run.
#[tokio::test(flavor = "current_thread")]
async fn repository_feedback_set_covers_its_pre_commit_hook() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = root.join("do-harness.toml");
    let cfg = crate::config::load(&root, Some(&path)).await.unwrap();
    assert_fast_loop_covers_the_hook(&cfg.hooks.pre_commit, &cfg.signal_sets["feedback"]);
}

#[tokio::test(flavor = "current_thread")]
async fn init_scaffolds_use_restrictions_policy_across_all_languages() {
    for lang in [
        Language::Rust,
        Language::Generic,
        Language::Web,
        Language::Node,
    ] {
        let dir = tempfile::tempdir().unwrap();
        let report = init_workspace(dir.path(), &opts(Some(lang))).await.unwrap();

        assert!(
            report.written.contains(&"USE_RESTRICTIONS.md".to_owned()),
            "USE_RESTRICTIONS.md must be written for language {lang:?}"
        );
        let path = dir.path().join("USE_RESTRICTIONS.md");
        assert!(path.is_file(), "USE_RESTRICTIONS.md exists for {lang:?}");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn init_use_restrictions_preexisting_is_kept_without_force() {
    let dir = tempfile::tempdir().unwrap();
    let custom_policy = "# Custom Adopter Policy\nDo not break stuff.\n";
    fs::write(dir.path().join("USE_RESTRICTIONS.md"), custom_policy).unwrap();

    let report = init_workspace(dir.path(), &opts(Some(Language::Rust)))
        .await
        .unwrap();

    assert!(report.conflicts.contains(&"USE_RESTRICTIONS.md".to_owned()));
    assert!(!report.written.contains(&"USE_RESTRICTIONS.md".to_owned()));
    let policy = fs::read_to_string(dir.path().join("USE_RESTRICTIONS.md")).unwrap();
    assert_eq!(policy, custom_policy);
}

#[tokio::test(flavor = "current_thread")]
async fn init_use_restrictions_preexisting_is_overwritten_with_force() {
    let dir = tempfile::tempdir().unwrap();
    let custom_policy = "# Custom Adopter Policy\nDo not break stuff.\n";
    fs::write(dir.path().join("USE_RESTRICTIONS.md"), custom_policy).unwrap();

    let mut force_opts = opts(Some(Language::Rust));
    force_opts.force = true;

    let report = init_workspace(dir.path(), &force_opts).await.unwrap();

    assert!(report.written.contains(&"USE_RESTRICTIONS.md".to_owned()));
    let policy = fs::read_to_string(dir.path().join("USE_RESTRICTIONS.md")).unwrap();
    assert_ne!(policy, custom_policy);
}

/// A pre-existing file with different content is reported as a conflict, not
/// silently skipped: the adopter must see the divergence before deciding on
/// `--force`.
#[tokio::test(flavor = "current_thread")]
async fn init_reports_conflict_when_existing_file_differs() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("AGENTS.md"),
        "# Custom adopter instructions\n",
    )
    .unwrap();

    let report = init_workspace(dir.path(), &opts(Some(Language::Rust)))
        .await
        .unwrap();

    assert!(
        report.conflicts.contains(&"AGENTS.md".to_owned()),
        "divergent AGENTS.md must be a conflict: {:?}",
        report.conflicts
    );
    assert!(
        !report.skipped.contains(&"AGENTS.md".to_owned()),
        "divergent AGENTS.md must not be a silent skip"
    );
    let content = fs::read_to_string(dir.path().join("AGENTS.md")).unwrap();
    assert_eq!(
        content, "# Custom adopter instructions\n",
        "conflict overwrote user text"
    );
}

/// A pre-existing file with identical content is an idempotent skip, not a
/// conflict: re-running init on its own output changes nothing.
#[tokio::test(flavor = "current_thread")]
async fn init_identical_content_is_skip_not_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let opts = opts(Some(Language::Rust));
    init_workspace(dir.path(), &opts).await.unwrap();

    let report = init_workspace(dir.path(), &opts).await.unwrap();

    assert_eq!(
        report.conflicts,
        Vec::<String>::new(),
        "re-run must not conflict"
    );
    assert!(report.skipped.contains(&"AGENTS.md".to_owned()));
    assert!(report.skipped.contains(&"do-harness.toml".to_owned()));
}

/// Idempotence at the byte level: applying init twice leaves every scaffolded
/// file byte-identical. The `.do-harness/` state database is excluded — it is
/// local state, not scaffolded output, and `SQLite` files differ between runs.
#[tokio::test(flavor = "current_thread")]
async fn init_is_byte_identical_on_reapply() {
    let dir = tempfile::tempdir().unwrap();
    let opts = opts(Some(Language::Rust));
    init_workspace(dir.path(), &opts).await.unwrap();

    let first: Vec<_> = walk_files(dir.path())
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".do-harness/"))
        .collect();
    init_workspace(dir.path(), &opts).await.unwrap();
    let second: Vec<_> = walk_files(dir.path())
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".do-harness/"))
        .collect();

    assert_eq!(first, second, "re-applying init changed file bytes");
}

/// `--dry-run` computes the full plan — written, skipped, conflicts — without
/// touching the filesystem or seeding the database.
#[tokio::test(flavor = "current_thread")]
async fn init_dry_run_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("AGENTS.md"), "# Custom\n").unwrap();
    let mut dry = opts(Some(Language::Rust));
    dry.dry_run = true;

    let report = init_workspace(dir.path(), &dry).await.unwrap();

    assert!(
        report.written.contains(&"do-harness.toml".to_owned()),
        "plan must list would-write files"
    );
    assert!(
        report.conflicts.contains(&"AGENTS.md".to_owned()),
        "plan must list conflicts"
    );
    assert!(
        !dir.path().join("do-harness.toml").exists(),
        "dry-run wrote do-harness.toml"
    );
    assert!(
        !dir.path().join("USE_RESTRICTIONS.md").exists(),
        "dry-run wrote USE_RESTRICTIONS.md"
    );
    assert!(
        !dir.path().join(".do-harness/agent_state.db").exists(),
        "dry-run seeded the database"
    );
    assert!(
        !dir.path().join(".agents/events").exists(),
        "dry-run created .agents/events"
    );
    let content = fs::read_to_string(dir.path().join("AGENTS.md")).unwrap();
    assert_eq!(content, "# Custom\n", "dry-run overwrote existing file");
    assert_eq!(report.seeded, 0, "dry-run must not seed invariants");
}

/// Dry-run on a fresh tree reports every file as would-write and creates
/// nothing.
#[tokio::test(flavor = "current_thread")]
async fn init_dry_run_on_fresh_tree_reports_full_plan() {
    let dir = tempfile::tempdir().unwrap();
    let mut dry = opts(Some(Language::Rust));
    dry.dry_run = true;

    let report = init_workspace(dir.path(), &dry).await.unwrap();

    assert!(report.written.contains(&"AGENTS.md".to_owned()));
    assert!(report.written.contains(&"do-harness.toml".to_owned()));
    assert_eq!(report.conflicts, Vec::<String>::new());
    assert_eq!(report.skipped, Vec::<String>::new());
    assert!(!dir.path().join("AGENTS.md").exists());
    assert_eq!(
        walk_files(dir.path()),
        Vec::<(String, Vec<u8>)>::new(),
        "dry-run left files on disk"
    );
}

/// Collects relative path + bytes for every file under `root`, sorted by path,
/// so two runs can be compared for byte-level idempotence.
fn walk_files(root: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    collect_files(root, root, &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn collect_files(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out);
        } else if let Ok(bytes) = fs::read(&path) {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                // Callers match on `/`-separated prefixes, on Windows too.
                .replace(std::path::MAIN_SEPARATOR, "/");
            out.push((rel, bytes));
        }
    }
}

fn assert_fast_loop_covers_the_hook(pre_commit: &[String], feedback: &[String]) {
    assert!(!pre_commit.is_empty(), "the hook runs something");
    for sensor in pre_commit {
        assert!(
            feedback.contains(sensor),
            "the fast loop must include {sensor}, which the pre-commit hook runs: {feedback:?}"
        );
    }
}

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write;

use super::*;

/// A file body of `preamble` lines followed by an inline test module.
fn with_test_module(preamble: usize, tests: usize) -> String {
    let mut text = String::new();
    for i in 0..preamble {
        writeln!(text, "fn f{i}() {{}}").unwrap();
    }
    text.push_str("#[cfg(test)]\nmod tests {\n");
    for i in 0..tests {
        writeln!(text, "    fn t{i}() {{}}").unwrap();
    }
    text.push_str("}\n");
    text
}

#[test]
fn split_counts_marker_line_as_test() {
    let text = with_test_module(10, 3);
    let info = measure_text("x.rs".to_owned(), &text);
    assert_eq!(
        info.lines, 16,
        "10 code + cfg(test) + mod + 3 tests + brace"
    );
    assert_eq!(info.code_lines, Some(10));
    assert_eq!(info.test_lines, Some(6));
    assert_eq!(
        info.code_lines.unwrap() + info.test_lines.unwrap(),
        info.lines
    );
    assert_eq!(test_marker_line(&text), Some(11));
}

#[test]
fn file_without_test_module_has_no_split() {
    let info = measure_text("x.rs".to_owned(), "fn a() {}\nfn b() {}\n");
    assert_eq!(info.code_lines, None);
    assert_eq!(info.test_lines, None);
    assert_eq!(test_marker_line("fn a() {}\nfn b() {}\n"), None);
}

/// The ceiling itself is still OK; the threshold is inclusive.
#[test]
fn status_bands_are_inclusive_at_thresholds() {
    assert_eq!(LocStatus::of(WARN_THRESHOLD - 1), LocStatus::Ok);
    assert_eq!(LocStatus::of(WARN_THRESHOLD), LocStatus::Warn);
    assert_eq!(LocStatus::of(MAX_LINES), LocStatus::Warn);
    assert_eq!(LocStatus::of(MAX_LINES + 1), LocStatus::Fail);
}

/// `loc` must cover everything either shipped `check-loc.sh` scans, so a
/// scaffolded single-crate repo (`src/`) and this workspace (`crates/`) are
/// both reported, with `target/` and non-Rust files excluded.
#[test]
fn scan_covers_crates_and_src_but_skips_target() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("crates/app/src")).unwrap();
    std::fs::create_dir_all(root.join("crates/app/target/debug")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("crates/app/src/lib.rs"), "fn a() {}\n").unwrap();
    std::fs::write(root.join("crates/app/target/debug/gen.rs"), "fn b() {}\n").unwrap();
    std::fs::write(root.join("src/outside.rs"), "fn c() {}\n").unwrap();
    std::fs::write(root.join("crates/app/README.md"), "noise\n").unwrap();

    let scope = LocScope::resolve(root, None, &[], &[]);
    let infos = scan(root, &scope).unwrap();
    let paths: Vec<&str> = infos.iter().map(|info| info.path.as_str()).collect();
    assert_eq!(paths, vec!["crates/app/src/lib.rs", "src/outside.rs"]);
}

/// A scaffolded single-crate repo has no `crates/` at all: `loc` must still
/// measure it rather than failing.
#[test]
fn scan_works_without_a_crates_directory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();

    let scope = LocScope::resolve(root, None, &[], &[]);
    let infos = scan(root, &scope).unwrap();
    assert_eq!(infos.len(), 1);
    assert_eq!(infos[0].path, "src/main.rs");
}

#[test]
fn default_scan_reports_an_empty_measurement() {
    let dir = tempfile::tempdir().unwrap();
    let scope = LocScope::resolve(dir.path(), None, &[], &[]);
    let infos = scan(dir.path(), &scope).unwrap();
    assert!(
        infos.is_empty(),
        "the default roots describe this workspace's layout; a tree laid out differently \
         matches nothing and that is not an error"
    );
}

#[test]
fn explicit_scan_fails_when_no_sources_exist() {
    let dir = tempfile::tempdir().unwrap();
    let roots = vec!["src".to_owned()];
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    let scope = LocScope::resolve(dir.path(), None, &roots, &[]);
    let err = scan(dir.path(), &scope).unwrap_err().to_string();
    assert!(
        err.contains("no source files matching"),
        "a declared root is a claim that sources live there: {err}"
    );
    assert!(
        err.contains("src"),
        "the error names the scope that matched nothing: {err}"
    );
}

#[test]
fn explicit_paths_are_measured_and_missing_paths_fail() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("crates/app")).unwrap();
    std::fs::write(root.join("crates/app/lib.rs"), with_test_module(2, 1)).unwrap();
    std::fs::write(root.join("crates/app/other.rs"), "fn a() {}\n").unwrap();
    std::fs::write(root.join("crates/app/notes.txt"), "noise\n").unwrap();

    let scope = LocScope::resolve(root, None, &[], &[]);
    let infos = collect_paths(root, &[root.join("crates/app")], &scope.exts).unwrap();
    assert_eq!(
        infos.iter().map(|i| i.path.as_str()).collect::<Vec<_>>(),
        vec!["crates/app/lib.rs", "crates/app/other.rs"],
        "directories expand to matching files only"
    );
    assert_eq!(infos[0].test_lines, Some(4));

    assert!(
        collect_paths(root, &[root.join("crates/missing")], &scope.exts)
            .unwrap_err()
            .to_string()
            .contains("no such file or directory")
    );
}

#[test]
fn scan_generic_workspace_discovers_packages_and_apps() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("packages/contracts/src")).unwrap();
    std::fs::create_dir_all(root.join("apps/web/src")).unwrap();
    std::fs::create_dir_all(root.join("packages/contracts/node_modules")).unwrap();
    std::fs::write(root.join("do-harness.toml"), "language = \"generic\"\n").unwrap();
    std::fs::write(
        root.join("packages/contracts/src/evidence-framing.ts"),
        "export const x = 1;\n",
    )
    .unwrap();
    std::fs::write(
        root.join("apps/web/src/index.tsx"),
        "export const App = () => null;\n",
    )
    .unwrap();
    std::fs::write(
        root.join("packages/contracts/node_modules/noise.ts"),
        "export const noise = 2;\n",
    )
    .unwrap();
    std::fs::write(
        root.join("packages/contracts/src/build.py"),
        "print('build')\n",
    )
    .unwrap();

    let scope = LocScope::resolve(root, None, &[], &[]);
    assert_eq!(scope.roots, vec!["packages", "apps", "src", "crates"]);
    assert_eq!(
        scope.exts,
        vec!["ts", "tsx", "js", "jsx", "rs", "py", "css"],
        "a generic workspace measures the languages a mixed tree holds"
    );

    let infos = scan(root, &scope).unwrap();
    let paths: Vec<&str> = infos.iter().map(|info| info.path.as_str()).collect();
    assert_eq!(
        paths,
        vec![
            "apps/web/src/index.tsx",
            "packages/contracts/src/build.py",
            "packages/contracts/src/evidence-framing.ts"
        ]
    );
}

/// A `[loc]` table declares the scope once, and it beats the language defaults
/// while a CLI flag still beats the table.
#[test]
fn the_loc_table_declares_the_scope_and_flags_still_win() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("cli")).unwrap();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::write(
        root.join("do-harness.toml"),
        "language = \"generic\"\n\n[loc]\nroots = [\"cli\", \"scripts\"]\nexts = [\"rs\", \"py\"]\n",
    )
    .unwrap();
    std::fs::write(root.join("cli/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(root.join("scripts/build.py"), "print('x')\n").unwrap();

    let scope = LocScope::resolve(root, None, &[], &[]);
    assert_eq!(scope.roots, vec!["cli", "scripts"]);
    assert_eq!(scope.exts, vec!["rs", "py"]);
    assert!(
        scope.roots_explicit,
        "a declared scope is a claim: matching nothing there is an error"
    );
    let paths: Vec<String> = scan(root, &scope)
        .unwrap()
        .into_iter()
        .map(|info| info.path)
        .collect();
    assert_eq!(paths, vec!["cli/main.rs", "scripts/build.py"]);

    let overridden = LocScope::resolve(root, None, &["scripts".to_string()], &[]);
    assert_eq!(overridden.roots, vec!["scripts"]);
    assert_eq!(
        overridden.exts,
        vec!["rs", "py"],
        "a CLI root override keeps the table's extensions"
    );
}

#[test]
fn cli_root_and_ext_overrides_win() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("web/src")).unwrap();
    std::fs::write(root.join("web/src/app.ts"), "const a = 1;\n").unwrap();
    std::fs::write(root.join("web/src/ignored.rs"), "fn f() {}\n").unwrap();

    let scope = LocScope::resolve(
        root,
        None,
        &["./web/src/".to_string()],
        &[".ts".to_string()],
    );
    assert_eq!(scope.roots, vec!["web/src"]);
    assert_eq!(scope.exts, vec!["ts"]);
    assert!(scope.roots_explicit);

    let infos = scan(root, &scope).unwrap();
    assert_eq!(infos.len(), 1);
    assert_eq!(infos[0].path, "web/src/app.ts");
}

#[test]
fn parses_sensor_argv_roots_and_exts() {
    let argv = vec![
        "bash".to_owned(),
        "scripts/check-loc.sh".to_owned(),
        "--root".to_owned(),
        "web,src,crates".to_owned(),
        "--ext".to_owned(),
        "rs,ts,tsx".to_owned(),
    ];
    let (roots, exts) = parse_sensor_argv(&argv);
    assert_eq!(roots, vec!["web", "src", "crates"]);
    assert_eq!(exts, vec!["rs", "ts", "tsx"]);

    // The native sensor argv (do-harness loc ...) parses the same flags.
    let argv = vec![
        "do-harness".to_owned(),
        "loc".to_owned(),
        "--root".to_owned(),
        "web,src,crates".to_owned(),
        "--ext".to_owned(),
        "rs,ts,tsx".to_owned(),
    ];
    let (roots, exts) = parse_sensor_argv(&argv);
    assert_eq!(roots, vec!["web", "src", "crates"]);
    assert_eq!(exts, vec!["rs", "ts", "tsx"]);
}

#[test]
fn the_gate_verdict_covers_over_limit_empty_and_report_only_runs() {
    let clean = LocOutcome {
        scanned: 3,
        over_limit: 0,
    };
    assert_eq!(gate_failure(clean, true), None);
    assert_eq!(gate_failure(clean, false), None);

    let over = LocOutcome {
        scanned: 3,
        over_limit: 2,
    };
    let message = gate_failure(over, true).expect("an over-limit run fails the gate");
    assert!(message.contains('2'), "{message}");
    assert!(message.contains("500"), "{message}");
    assert_eq!(
        gate_failure(over, false),
        None,
        "the report-only query never fails"
    );

    let empty = LocOutcome {
        scanned: 0,
        over_limit: 0,
    };
    let message = gate_failure(empty, true).expect("a gate that measured nothing fails");
    assert!(message.contains("measured no source files"), "{message}");
    assert_eq!(
        gate_failure(empty, false),
        None,
        "an empty scan is a report for the query, not an error"
    );
}

#[test]
fn a_cargo_workspace_supplies_the_default_roots() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"memory-core\", \"memory-cli\", \"crates/*\"]\n",
    )
    .unwrap();
    for member in ["memory-core", "memory-cli", "crates/tooling"] {
        std::fs::create_dir_all(root.join(member).join("src")).unwrap();
        std::fs::write(root.join(member).join("src/lib.rs"), "fn a() {}\n").unwrap();
    }
    let scope = LocScope::resolve(root, None, &[], &[]);
    assert_eq!(
        scope.roots,
        ["crates/tooling", "memory-cli", "memory-core"],
        "member directories, with `*` expanded"
    );
    let measured = scan(root, &scope).unwrap();
    assert_eq!(measured.len(), 3, "{measured:?}");
}

#[test]
fn a_non_workspace_keeps_the_language_defaults() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
    let scope = LocScope::resolve(dir.path(), None, &[], &[]);
    assert_eq!(scope.roots, ["src", "crates"]);
}

#[test]
fn conventional_test_paths_are_not_gated() {
    let matchers = test_matchers(&[]);
    for path in [
        "tests/e2e/cli.rs",
        "memory-core/src/tests.rs",
        "memory-core/src/reward/tests.rs",
        "src/parser_tests.rs",
        "src/parser_test.rs",
    ] {
        assert!(
            matchers.iter().any(|matcher| matcher.is_match(path)),
            "{path} must classify as a test file"
        );
    }
    for path in [
        "src/lib.rs",
        "crates/app/src/main.rs",
        "tests.rs".replace("tests.rs", "src/contests.rs").as_str(),
    ] {
        assert!(
            !matchers.iter().any(|matcher| matcher.is_match(path)),
            "{path} must stay in the gate"
        );
    }
}

#[test]
fn an_explicit_test_glob_replaces_the_defaults_and_empty_disables_them() {
    let narrow = test_matchers(&[String::from("**/fixtures/**")]);
    assert!(
        narrow
            .iter()
            .any(|matcher| matcher.is_match("a/fixtures/big.rs"))
    );
    assert!(
        !narrow
            .iter()
            .any(|matcher| matcher.is_match("tests/e2e/cli.rs"))
    );
    assert!(
        test_matchers(&[String::new()]).is_empty(),
        "an empty --test-globs gates every file"
    );
}

#[test]
fn a_workspace_member_is_discovered_and_only_its_code_file_is_gated() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("memory-core/src")).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"memory-core\"]\n",
    )
    .unwrap();
    let big: String = (0..MAX_LINES + 10).map(|_| "fn f() {}\n").collect();
    std::fs::write(root.join("memory-core/src/lib.rs"), &big).unwrap();
    std::fs::write(root.join("memory-core/src/tests.rs"), &big).unwrap();

    let scope = LocScope::resolve(root, None, &[], &[]);
    let measured = scan(root, &scope).unwrap();
    assert_eq!(measured.len(), 2, "the member is discovered: {measured:?}");

    let outcome = run(root, None, Format::Json, false, &ScopeArgs::default()).unwrap();
    assert_eq!(outcome.scanned, 2);
    assert_eq!(
        outcome.over_limit, 1,
        "the oversized test module is reported, not gated"
    );

    let no_classification = [String::new()];
    let gated = run(
        root,
        None,
        Format::Json,
        false,
        &ScopeArgs {
            test_globs: &no_classification,
            ..ScopeArgs::default()
        },
    )
    .unwrap();
    assert_eq!(
        gated.over_limit, 2,
        "an empty --test-globs gates the test module too"
    );
}

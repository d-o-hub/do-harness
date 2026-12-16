//! Shared fixtures for the coverage sensor integration tests.
//!
//! The fake toolchain and the report bodies live here so both the contract
//! tests and the surface/guard tests drive the same scripts against the same
//! inputs. Nothing here executes a real `cargo llvm-cov` run.

#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

use super::harness;

/// Fake `cargo-llvm-cov` whose lcov report yields 74.00% lines and 65.00%
/// branches, with nothing on stdout: only a report-derived parser can pass.
pub const LCOV_WITH_BRANCHES: &str = r#"std::fs::write("lcov.info", "SF:src/lib.rs\nLF:100\nLH:74\nBRF:20\nBRH:13\nend_of_record\n").unwrap();"#;

/// Fake `cargo-llvm-cov` whose report has lines only (65.00%), so the sensor
/// must report the deficit without inventing a branch number.
pub const LCOV_WITHOUT_BRANCHES: &str =
    r#"std::fs::write("lcov.info", "SF:src/lib.rs\nLF:100\nLH:65\nend_of_record\n").unwrap();"#;

/// Fake `cargo-llvm-cov` whose report carries no line counts: the sensor must
/// report the unmeasurable report as a finding and exit non-zero.
pub const LCOV_WITHOUT_LINE_COUNTS: &str =
    r#"std::fs::write("lcov.info", "SF:src/lib.rs\nBRF:20\nBRH:13\nend_of_record\n").unwrap();"#;

/// Fake `cargo-llvm-cov` whose report is exactly at the target (70.00%).
pub const LCOV_AT_TARGET: &str =
    r#"std::fs::write("lcov.info", "SF:src/lib.rs\nLF:100\nLH:70\nend_of_record\n").unwrap();"#;

/// Fake `cargo-llvm-cov` whose report also carries a fully covered test file and
/// vendored dependency: only the default exclusion rule can report 74.00%
/// instead of the 86.32% an unfiltered denominator produces.
pub const LCOV_WITH_TEST_AND_VENDOR_ROWS: &str = r#"std::fs::write("lcov.info", "SF:src/lib.rs\nLF:100\nLH:74\nend_of_record\nSF:crates/app/tests/it.rs\nLF:50\nLH:50\nend_of_record\nSF:vendor/dep/src/lib.rs\nLF:40\nLH:40\nend_of_record\n").unwrap();"#;

/// The executed-test summary `cargo llvm-cov nextest` prints after a run; the
/// sensor reads the count from it instead of trusting the exit code.
pub const SUMMARY_TWELVE_TESTS: &str = "Summary [ 0.03s] 12 tests run: 12 passed, 0 skipped";

/// The same summary the way CI captures it: nextest bolds the counts, and a
/// `GITHUB_ACTIONS` step is colour-enabled even though its stdout is a pipe, so
/// the SGR sequences sit between the number and ` tests run`. The text stays a
/// source fragment (like the lcov bodies above), so `\u{1b}` reaches the fake
/// tool's `println!` as an escape rather than as a literal backslash.
pub const SUMMARY_TWELVE_TESTS_ANSI: &str = "     \\u{1b}[32;1m     Summary\\u{1b}[0m [ 530.340s] \\u{1b}[1m12\\u{1b}[0m tests run: \\u{1b}[1m12\\u{1b}[0m \\u{1b}[32;1mpassed\\u{1b}[0m, \\u{1b}[1m3\\u{1b}[0m \\u{1b}[33;1mskipped\\u{1b}[0m";

/// Compiles a fake `cargo-<name>` whose `main` executes `main_body`.
pub fn create_fake_tool(bin_dir: &Path, name: &str, main_body: &str) {
    let exe_name = format!("cargo-{name}{}", std::env::consts::EXE_SUFFIX);
    let target_path = bin_dir.join(exe_name);

    let src_path = bin_dir.join(format!("{name}.rs"));
    std::fs::write(&src_path, format!("fn main() {{ {main_body} }}\n")).unwrap();

    let status = Command::new("rustc")
        .arg(&src_path)
        .arg("-o")
        .arg(&target_path)
        .status()
        .expect("compile fake tool");
    assert!(status.success(), "rustc compilation of fake {name} failed");
}

/// Prepends `bin_dir` to the inherited PATH.
pub fn path_with(bin_dir: &Path) -> std::ffi::OsString {
    std::env::join_paths(
        std::iter::once(bin_dir.to_path_buf()).chain(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        )),
    )
    .unwrap()
}

/// Script path of the repository this test belongs to.
pub fn script_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/check-coverage.sh")
}

/// Inits a rust workspace at `root` and returns a fake-tool bin directory whose
/// llvm-cov writes the report in `main_body` and prints `summary`.
pub fn scaffold_with(root: &Path, main_body: &str, summary: Option<&str>) -> PathBuf {
    let init_status = harness(root).arg("init").status().expect("run init");
    assert!(init_status.success(), "do-harness init failed");

    let bin_dir = root.join("fake-bin");
    std::fs::create_dir_all(&bin_dir).unwrap();
    create_fake_tool(&bin_dir, "nextest", "");
    let body = match summary {
        Some(line) => format!("{main_body} println!(\"{line}\");"),
        None => main_body.to_owned(),
    };
    create_fake_tool(&bin_dir, "llvm-cov", &body);
    bin_dir
}

/// [`scaffold_with`] carrying the ordinary executed-test summary.
pub fn scaffold(root: &Path, main_body: &str) -> PathBuf {
    scaffold_with(root, main_body, Some(SUMMARY_TWELVE_TESTS))
}

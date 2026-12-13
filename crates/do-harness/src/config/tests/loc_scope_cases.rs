//! `[loc]` table cases: the declared scope parses, validates, and stays optional.

use super::load;

/// The `[loc]` table declares the measured scope once, and an empty table is
/// the same as none at all.
#[tokio::test(flavor = "current_thread")]
async fn parses_the_loc_scope_table() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = r#"
            schema-version = 1
            language = "generic"

            [loc]
            roots = ["cli", "web", "scripts"]
            exts = ["rs", "py", "css"]
        "#;
    std::fs::write(&path, text).expect("write config");
    let cfg = load(dir.path(), Some(&path)).await.expect("load");
    assert_eq!(cfg.loc.roots, vec!["cli", "web", "scripts"]);
    assert_eq!(cfg.loc.exts, vec!["rs", "py", "css"]);

    let bare = dir.path().join("bare.toml");
    std::fs::write(&bare, "schema-version = 1\n\n[loc]\n").expect("write config");
    let cfg = load(dir.path(), Some(&bare)).await.expect("load");
    assert!(
        cfg.loc.is_empty(),
        "an empty table declares nothing and behaves like no table"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn loc_scope_rejects_roots_that_escape_the_repository() {
    for (roots, expected) in [
        (r#"["/etc"]"#, "is absolute or rooted"),
        (r#"["../elsewhere"]"#, "escapes the repository"),
        (r#"[""]"#, "declares an empty directory"),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("do-harness.toml");
        let text = format!("schema-version = 1\n\n[loc]\nroots = {roots}\n");
        std::fs::write(&path, text).expect("write config");
        let error = load(dir.path(), Some(&path))
            .await
            .expect_err("an escaping root is a config error");
        let error = format!("{error:#}");
        assert!(error.contains(expected), "{roots}: {error}");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn an_unknown_loc_key_is_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("do-harness.toml");
    let text = "schema-version = 1\n\n[loc]\nrooots = [\"src\"]\n";
    std::fs::write(&path, text).expect("write config");
    let error = load(dir.path(), Some(&path))
        .await
        .expect_err("deny_unknown_fields applies to the new table too");
    let error = format!("{error:#}");
    assert!(error.contains("unknown field"), "{error}");
}

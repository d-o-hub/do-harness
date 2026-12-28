//! The legacy `view.json` normalization the `pr` fixtures share.
//!
//! Split out of `pr_readiness` to keep each support module under the LOC
//! ceiling; the behaviour and the call sites are unchanged.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

/// Fills the PR fields merge authorization needs into a legacy `view.json`.
///
/// The fixtures predate #466 and describe only number/baseRefName/headRefOid/
/// mergeStateStatus/mergeable. Authorization additionally needs the base SHA,
/// branch names, `state`, `isDraft` and the head repository, and an API that
/// omits them is `UNKNOWN` by design. Tests that assert exactly that behaviour
/// drive the binary through their own runner and skip this normalization.
pub fn normalize_view(root: &Path) {
    let path = root.join("view.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    let Some(map) = value.as_object_mut() else {
        return;
    };
    // A real API always reports a 40-character commit SHA; fixtures written
    // before #466 use short placeholders, which would make ancestry unprovable.
    let raw_head = map
        .get("headRefOid")
        .and_then(|v| v.as_str())
        .unwrap_or("head")
        .to_owned();
    let head = if raw_head.len() == 40 && raw_head.chars().all(|c| c.is_ascii_hexdigit()) {
        raw_head
    } else {
        use sha2::{Digest, Sha256};
        let digest = hex::encode(Sha256::digest(raw_head.as_bytes()));
        digest[..40].to_owned()
    };
    if let Some(slot) = map.get_mut("headRefOid") {
        *slot = serde_json::json!(head);
    }
    // The compare API only proves ancestry for full 40-character SHAs, so the
    // synthesized default base is a well-formed one.
    let default_base = "1".repeat(40);
    let defaults: [(&str, serde_json::Value); 6] = [
        ("baseRefOid", serde_json::json!(default_base)),
        ("baseRefName", serde_json::json!("main")),
        ("headRefName", serde_json::json!("topic")),
        ("state", serde_json::json!("OPEN")),
        ("isDraft", serde_json::json!(false)),
        (
            "headRepository",
            serde_json::json!({"nameWithOwner": "acme/widget"}),
        ),
    ];
    let mut changed = false;
    for (key, value) in defaults {
        if !map.contains_key(key) {
            map.insert(key.to_owned(), value);
            changed = true;
        }
    }
    if !map.contains_key("labels") {
        map.insert("labels".to_owned(), serde_json::json!([]));
        changed = true;
    }
    // `gh pr view --json url` always reports the pull request's URL, and the
    // merge receipt binds the repository it names (#880).
    if !map.contains_key("url") {
        let number = map.get("number").cloned().unwrap_or(serde_json::json!(1));
        map.insert(
            "url".to_owned(),
            serde_json::json!(format!(
                "https://github.com/acme/widget/pull/{}",
                number.as_u64().unwrap_or(1)
            )),
        );
        changed = true;
    }
    if changed {
        std::fs::write(&path, value.to_string()).unwrap();
    }
}

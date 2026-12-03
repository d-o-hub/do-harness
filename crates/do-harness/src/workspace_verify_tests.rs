#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use super::run_workspace;
use crate::sensors::VerifyOpts;

const STALL_TIMEOUT: Duration = Duration::from_millis(300);
const KILL_DEADLINE: Duration = Duration::from_secs(10);

#[tokio::test]
async fn wedged_verifier_is_unjudged_after_timeout() {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("verifier.sh");
    std::fs::write(&script, "#!/bin/sh\nexec sleep 30\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

    let started = Instant::now();
    let result = run_workspace(
        &script,
        directory.path().to_path_buf(),
        &VerifyOpts::default(),
        false,
        false,
        STALL_TIMEOUT,
    )
    .await;

    assert_eq!(result.status, "unjudged");
    assert!(!result.ok);
    assert!(result.reason.unwrap().contains("timed out"));
    assert!(started.elapsed() < KILL_DEADLINE);
}

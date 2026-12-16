//! Audit stalls: a caller never waits on the audit log for longer than the
//! deadline, in required and best-effort modes, over a real held file lock.

use super::audit_required::{Fixture, fixture};
use super::*;
use crate::AuditLog;
use serde_json::{Value, json};

/// The audit deadline used by the stall tests: long enough for the worker to
/// take a free lock, short enough that a stalled one cannot hold the caller.
const STALL_DEADLINE: std::time::Duration = std::time::Duration::from_millis(60);

/// Watchdog for one request: far above the deadline, far below a hang.
const WATCHDOG: std::time::Duration = std::time::Duration::from_secs(10);

/// Wall-clock bound for the whole concurrent batch on a slow CI runner: a
/// queued stall would take a minute per wave, not seconds.
const STALL_BOUND: std::time::Duration = std::time::Duration::from_secs(15);

impl Fixture {
    /// Holds the audit log's exclusive lock the way a second proxy process
    /// would, so every append on this proxy waits on a real file lock.
    fn stall_log(&self) -> std::fs::File {
        use fs2::FileExt as _;

        let file = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&self.log)
            .expect("open log");
        file.lock_exclusive().expect("take the log lock");
        file
    }

    /// Runs one call under the watchdog and returns how long it took.
    async fn timed_call(
        &self,
        tool: &str,
        params: Value,
    ) -> ((StatusCode, Value), std::time::Duration) {
        let started = std::time::Instant::now();
        let response = tokio::time::timeout(WATCHDOG, self.call(tool, params))
            .await
            .expect("the request returned within the watchdog");
        (response, started.elapsed())
    }
}

async fn stalling_fixture(audit_required: bool) -> Fixture {
    let mut fixture = fixture(audit_required).await;
    fixture.state = fixture.state.clone().with_audit_deadline(STALL_DEADLINE);
    fixture.router = create_router_with_state(fixture.state.clone());
    fixture
}

/// Required mode: an allow whose audit write cannot be confirmed is refused
/// with 503 inside the deadline, and never reaches the upstream.
#[tokio::test(flavor = "current_thread")]
async fn stalled_write_refuses_a_required_allow_within_the_deadline() {
    let f = stalling_fixture(true).await;
    let held = f.stall_log();

    let ((status, body), elapsed) = f.timed_call("data.read", json!({"path": "/tmp/x"})).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["error"], json!("audit unavailable; call refused"));
    assert_eq!(
        f.upstream_hits(),
        0,
        "a refused call must not reach upstream"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(5),
        "the caller waited {elapsed:?} on a stalled audit log"
    );

    let snap = f.state.metrics.snapshot();
    assert_eq!(snap.audit_timeouts, 1, "a timeout is counted once");
    assert_eq!(snap.audit_refused, 1);
    assert_eq!(
        snap.audit_write_failures, 0,
        "a timeout is not a failed write"
    );

    drop(held);
}

/// Best-effort mode: the allow is forwarded exactly once after the deadline,
/// and the timeout is still visible in metrics and health.
#[tokio::test(flavor = "current_thread")]
async fn stalled_write_forwards_a_best_effort_allow_once() {
    let f = stalling_fixture(false).await;
    let held = f.stall_log();

    let ((status, body), _elapsed) = f.timed_call("data.read", json!({"path": "/tmp/x"})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(f.upstream_hits(), 1, "the call is forwarded exactly once");

    let snap = f.state.metrics.snapshot();
    assert_eq!(snap.audit_timeouts, 1);
    assert_eq!(snap.audit_refused, 0);

    let (status, body) = f.health().await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["audit"], json!("failing"));

    drop(held);
}

/// A denial stays a 403 under a stalled write in both modes: the refusal is
/// the decision, not the audit outcome.
#[tokio::test(flavor = "current_thread")]
async fn stalled_write_keeps_a_denial_a_403_in_both_modes() {
    for audit_required in [true, false] {
        let f = stalling_fixture(audit_required).await;
        let held = f.stall_log();
        let ((status, _), _) = f.timed_call("data.read", json!("not-an-object")).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "required={audit_required}");
        assert_eq!(f.upstream_hits(), 0);
        assert_eq!(
            f.state.metrics.snapshot().audit_refused,
            0,
            "a deny needs no extra refusal"
        );
        drop(held);
    }
}

/// Required mode reports the stalled append through `/health`, and the next
/// confirmed write clears it once the lock is released.
#[tokio::test(flavor = "current_thread")]
async fn health_reports_a_stalled_append_and_recovers_after_release() {
    let mut f = stalling_fixture(true).await;
    let held = f.stall_log();

    f.call("data.read", json!({})).await;
    let (status, body) = f.health().await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["audit"], json!("failing"));

    drop(held);
    // An append whose deadline passed may still land. Let it settle, so the
    // count below is a measurement rather than a race.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let settled = recorded_seqs(&f.log).len();
    assert!(
        settled <= 1,
        "one stalled attempt produced {settled} records"
    );

    // The short deadline exists to force the stall. The probe does a real
    // append and fsync, which a loaded runner cannot promise inside it.
    f.state = f
        .state
        .clone()
        .with_audit_deadline(crate::audit_gate::AUDIT_DEADLINE);
    f.router = create_router_with_state(f.state.clone());
    let (status, body) = f.call("data.read", json!({})).await;
    assert_eq!(status, StatusCode::OK, "the next call is the probe: {body}");
    let (status, body) = f.health().await;
    assert_eq!(
        (status, body["audit"].clone()),
        (StatusCode::OK, json!("ok"))
    );

    AuditLog::verify(&f.log).expect("intact chain");
    let seqs = recorded_seqs(&f.log);
    assert_eq!(
        seqs.len(),
        settled + 1,
        "the recovery call added exactly one record"
    );
    assert_eq!(
        seqs,
        (1..=seqs.len() as u64).collect::<Vec<_>>(),
        "the chain has a gap"
    );
}

/// Sequence numbers of the records on disk, in file order.
fn recorded_seqs(path: &std::path::Path) -> Vec<u64> {
    std::fs::read_to_string(path)
        .expect("read")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            serde_json::from_str::<serde_json::Value>(line).expect("record")["seq"]
                .as_u64()
                .expect("seq")
        })
        .collect()
}

/// A stalled log keeps concurrent callers bounded: every call returns inside
/// its own deadline, the timeout counter matches the attempts, and `/health`
/// stays responsive while the workers wait.
#[tokio::test(flavor = "current_thread")]
async fn concurrent_stalled_calls_stay_bounded_and_health_stays_responsive() {
    let f = stalling_fixture(true).await;
    let held = f.stall_log();
    let started = std::time::Instant::now();
    let calls = crate::audit_gate::AUDIT_MAX_IN_FLIGHT * 3;

    let handles: Vec<_> = (0..calls)
        .map(|_| {
            let router = f.router.clone();
            tokio::spawn(async move {
                let body = serde_json::to_string(&json!({"tool": "data.read", "params": {}}))
                    .expect("json");
                let req = Request::builder()
                    .uri("/mcp/tools/call")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(AxumBody::from(body))
                    .expect("request");
                let resp = router.clone().oneshot(req).await.expect("response");
                let status = resp.status();
                let _ = axum::body::to_bytes(resp.into_body(), 1024 * 1024).await;
                status
            })
        })
        .collect();

    let (status, body) = f.health().await;
    assert_eq!(status, StatusCode::OK, "health stayed responsive: {body}");

    for handle in handles {
        let status = tokio::time::timeout(WATCHDOG, handle)
            .await
            .expect("a stalled call returned within the watchdog")
            .expect("task");
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    }
    assert!(
        started.elapsed() < STALL_BOUND,
        "concurrent stalled calls took {:?}",
        started.elapsed()
    );
    let snap = f.state.metrics.snapshot();
    assert_eq!(u64::try_from(calls).ok(), Some(snap.audit_timeouts));
    assert_eq!(u64::try_from(calls).ok(), Some(snap.audit_refused));
    assert_eq!(f.upstream_hits(), 0, "no stalled allow reached upstream");

    drop(held);
}

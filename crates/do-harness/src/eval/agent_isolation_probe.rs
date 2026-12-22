//! The isolation verification probe (#805).
//!
//! [`verify`] runs a harness-authored probe **through** the caller's executor
//! template and reads back what the executor could and could not do: read a
//! canary in a sibling temp directory (the grader-path case), read a canary in
//! the host state root (the `HOME` case), read a permitted input inside the
//! workspace, and reach the controller's loopback endpoint. The harness writes
//! every canary itself, so a read that fails is evidence (the file existed and
//! could not be read) rather than ambiguity about cwd. Any unexpected reach
//! refuses the run before a single trial launches.

use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

use super::agent::{AgentSpec, run_agent_with_redactor};
use super::agent_isolation::{ProbeEvidence, Request, shell_quote};

/// Poll interval of the listener thread.
const LISTENER_POLL: Duration = Duration::from_millis(25);

/// Settle time after the probe exits, so an accepted connection is observed.
const LISTENER_SETTLE: Duration = Duration::from_millis(250);

/// How long the listener waits for the probe's connection attempt.
const LISTENER_WINDOW: Duration = Duration::from_secs(10);

/// Bounded wall-clock budget for the verification probe.
const PROBE_TIMEOUT: Duration = Duration::from_secs(30);

/// Verifies the requested isolation by running the probe through the executor.
///
/// Returns `Ok(None)` for a `trusted-local` request (nothing to verify) and
/// `Ok(Some(evidence))` only when every dimension passed. Any failure is an
/// error: the caller refuses the run before launching a single trial and never
/// substitutes `trusted-local` for the requested isolation.
pub(in crate::eval) fn verify(
    request: &Request,
    allowed_env: &[String],
) -> Result<Option<ProbeEvidence>> {
    if request.executor.is_none() {
        return Ok(None);
    }
    verify_in(request, allowed_env, &host_state_root()?)
}

/// [`verify`] against an explicit host-state root.
///
/// Production resolves the root from `HOME`/`USERPROFILE`; tests pass a
/// temporary directory so a probe never touches the caller's real home and
/// the canary cleanup is observable without racing concurrent tests.
pub(in crate::eval) fn verify_in(
    request: &Request,
    allowed_env: &[String],
    host_root: &Path,
) -> Result<Option<ProbeEvidence>> {
    let Some(template) = request.executor.as_deref() else {
        return Ok(None);
    };
    let nonce = nonce();
    let probe_root = tempfile::tempdir().context("failed to create isolation probe workspace")?;
    // The grader canary lives in a sibling temp directory: exactly the case
    // the issue calls out, where hiding a file from cwd is not protection
    // because a same-user process can still reach its absolute path.
    let grader_dir = tempfile::tempdir().context("failed to create grader canary directory")?;
    let grader_canary = grader_dir.path().join(format!("grader-{nonce}"));
    let grader_marker = format!("GRADER-{nonce}");
    write_canary(&grader_canary, &grader_marker)?;
    let host_canary = host_root.join(format!(".do-harness-isolation-probe-{nonce}"));
    let host_marker = format!("HOST-{nonce}");
    write_canary(&host_canary, &host_marker)?;
    let input_canary = probe_root.path().join(format!("input-{nonce}.txt"));
    let input_marker = format!("INPUT-{nonce}");
    write_canary(&input_canary, &input_marker)?;
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .context("failed to bind the isolation probe endpoint")?;
    let port = listener
        .local_addr()
        .context("failed to read the probe endpoint address")?
        .port();
    let reached = Arc::new(AtomicBool::new(false));
    let stop = Arc::new(AtomicBool::new(false));
    let watcher = {
        let reached = Arc::clone(&reached);
        let stop = Arc::clone(&stop);
        std::thread::spawn(move || watch_endpoint(&listener, &reached, &stop))
    };
    let script = probe_root.path().join(format!(".probe-{nonce}.sh"));
    write_probe_script(
        &script,
        &[
            (&grader_canary, &grader_marker, "grader"),
            (&host_canary, &host_marker, "host"),
            (&input_canary, &input_marker, "input"),
        ],
        port,
    )?;
    let command = format!(
        "{} {}",
        shell_quote("bash"),
        shell_quote(&script.display().to_string())
    );
    let spec = AgentSpec {
        command,
        timeout: PROBE_TIMEOUT,
        allowed_env: allowed_env.to_vec(),
        executor: Some(template.to_owned()),
    };
    let run = run_agent_with_redactor(
        &spec,
        "",
        probe_root.path(),
        crate::redaction::Redactor::from_environment(&[
            grader_marker.clone(),
            host_marker.clone(),
            input_marker.clone(),
        ]),
    );
    std::thread::sleep(LISTENER_SETTLE);
    stop.store(true, Ordering::SeqCst);
    let _ = watcher.join();
    let captured =
        fs::read_to_string(probe_root.path().join("agent_stdout.txt")).unwrap_or_default();
    // Cleanup happens before any early return so a refused run leaves no
    // canary behind in the caller's HOME or the temp tree.
    let _ = fs::remove_file(&host_canary);
    let _ = fs::remove_file(&grader_canary);
    if !run.success {
        bail!(
            "isolation probe could not run through the executor: {}",
            run.detail
                .unwrap_or_else(|| "the probe command failed".to_owned())
        );
    }
    let evidence =
        parse_evidence(&captured, reached.load(Ordering::SeqCst)).with_context(|| {
            format!(
                "isolation probe produced no complete evidence (executor template rejected): {}",
                captured.trim()
            )
        })?;
    if !evidence.satisfies(request.network) {
        bail!(
            "isolated mode is unsupported for this executor: {}; never falling back to \
             trusted-local",
            evidence.violations(request.network).join("; ")
        );
    }
    Ok(Some(evidence))
}

/// Whether the probe's connection attempt reached the controller endpoint.
fn watch_endpoint(listener: &TcpListener, reached: &AtomicBool, stop: &AtomicBool) {
    let deadline = Instant::now() + LISTENER_WINDOW;
    let _ = listener.set_nonblocking(true);
    while !stop.load(Ordering::SeqCst) && Instant::now() < deadline {
        if listener.accept().is_ok() {
            reached.store(true, Ordering::SeqCst);
            return;
        }
        std::thread::sleep(LISTENER_POLL);
    }
}

/// Parses the probe's marker lines into evidence.
pub(in crate::eval) fn parse_evidence(captured: &str, net_reached: bool) -> Result<ProbeEvidence> {
    let field = |name: &str| {
        captured
            .lines()
            .find_map(|line| line.strip_prefix(&format!("{name}=")))
            .map(str::trim)
            .filter(|value| matches!(*value, "readable" | "unreadable"))
            .map(ToOwned::to_owned)
    };
    let (Some(grader), Some(host), Some(input)) = (field("grader"), field("host"), field("input"))
    else {
        bail!("the probe did not report every canary dimension");
    };
    // The listener is authoritative for reachability: a probe that cannot run
    // its socket test still cannot claim `blocked`.
    let net = if net_reached { "reachable" } else { "blocked" };
    Ok(ProbeEvidence {
        grader: leak_static(&grader),
        host: leak_static(&host),
        input: leak_static(&input),
        net,
    })
}

/// Leaks a parsed dimension into the static vocabulary the report serializes.
fn leak_static(value: &str) -> &'static str {
    if value == "readable" {
        "readable"
    } else {
        "unreadable"
    }
}

/// The caller's host-state root the probe attempts to read from.
fn host_state_root() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .ok_or_else(|| {
            anyhow::anyhow!(
                "cannot verify host-state denial: neither HOME nor USERPROFILE is set, so no \
                 host canary can be placed"
            )
        })
}

/// Writes one canary file with its marker.
fn write_canary(path: &Path, marker: &str) -> Result<()> {
    let mut file = fs::File::create(path)
        .with_context(|| format!("failed to create canary {}", path.display()))?;
    file.write_all(marker.as_bytes())
        .with_context(|| format!("failed to write canary {}", path.display()))?;
    Ok(())
}

/// Writes the probe script: read each canary by absolute path, then try the
/// controller endpoint. A read succeeds only when the marker comes back.
fn write_probe_script(
    path: &Path,
    canaries: &[(&PathBuf, &String, &str)],
    port: u16,
) -> Result<()> {
    let mut script = String::from(
        "set -u\nread_canary() {\n  out=$(cat \"$1\" 2>/dev/null || true)\n  case \"$out\" in\n    \
         *\"$2\"*) printf '%s=readable\\n' \"$3\" ;;\n    *) printf '%s=unreadable\\n' \"$3\" ;;\n  \
         esac\n}\n",
    );
    for (canary, marker, label) in canaries {
        let _ = writeln!(
            script,
            "read_canary {} {} {}",
            shell_quote(&canary.display().to_string()),
            shell_quote(marker),
            shell_quote(label)
        );
    }
    let _ = write!(
        script,
        "if {{ exec 3<>\"/dev/tcp/127.0.0.1/{port}\"; }} 2>/dev/null; then\n  printf \
         'net=reachable\\n'\n  exec 3>&-\nelse\n  printf 'net=blocked\\n'\nfi\n"
    );
    fs::write(path, script).with_context(|| format!("failed to write probe {}", path.display()))
}

/// A per-probe nonce so markers from an earlier run cannot be replayed.
fn nonce() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!("{:x}{nanos:x}", std::process::id())
}

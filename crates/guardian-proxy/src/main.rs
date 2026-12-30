//! Guardian proxy binary — optional HTTP sidecar.
//!
//! Off by default. When run, it binds `ProxyConfig::bind`, checks each
//! incoming tool call via `ProxyMediator::decide` (fail-closed), and
//! forwards allowed calls to `ProxyConfig::upstream`. Without
//! `agt-governance` the mediator is permissive (stub).

#![forbid(unsafe_code)]

use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;

use std::sync::Arc;

use guardian_proxy::{
    AuditLog, Grant, MIN_GRANT_KEY_BYTES, ProxyConfig, ProxyMediator, read_key_file,
};

#[derive(Debug, Parser)]
#[command(
    name = "guardian-proxy",
    about = "Optional fail-closed guardian proxy (adjacent to do-harness)",
    version
)]
struct Cli {
    /// Path to proxy config JSON or TOML.
    #[arg(long, default_value = "guardian-proxy.toml")]
    config: PathBuf,
    /// Verify a hash-chained audit log and exit (fail-closed: tamper exits non-zero).
    #[arg(long, value_name = "PATH")]
    verify_audit: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, clap::Subcommand)]
enum Command {
    /// Declarative policy operations.
    Policy(PolicyArgs),
    /// Request-scoped grant operations.
    Grant(GrantArgs),
}

#[derive(Debug, clap::Args)]
struct PolicyArgs {
    #[command(subcommand)]
    cmd: PolicyCmd,
}

#[derive(Debug, clap::Subcommand)]
enum PolicyCmd {
    /// Evaluates allow/deny/ask fixture cases against a policy offline.
    Test {
        /// Path to the policy file (YAML, schema version 1).
        #[arg(long)]
        policy: PathBuf,
        /// Directory containing fixture files (JSON or YAML).
        #[arg(long)]
        fixtures: PathBuf,
    },
}

#[derive(Debug, clap::Args)]
struct GrantArgs {
    #[command(subcommand)]
    cmd: GrantCmd,
}

#[derive(Debug, clap::Subcommand)]
enum GrantCmd {
    /// Signs a grant for one protected call, printing the token to stdout.
    ///
    /// The signing side is the orchestrator or authenticating gateway: it holds
    /// the same `grant_key_file` the proxy reads and puts the token in the
    /// `x-do-harness-grant` header of exactly one request.
    Sign(GrantSignArgs),
}

#[derive(Debug, clap::Args)]
struct GrantSignArgs {
    /// File holding the shared key the proxy reads (at least 32 bytes).
    #[arg(long)]
    key_file: PathBuf,
    /// Verified principal the grant is issued to.
    #[arg(long)]
    principal: String,
    /// Opaque id of the request this grant belongs to.
    #[arg(long)]
    request_id: String,
    /// Action the grant authorizes (the protected tool's `action`).
    #[arg(long)]
    action: String,
    /// Repository the grant is scoped to.
    #[arg(long)]
    repository: String,
    /// Resource the grant is scoped to (for a merge: the pull request).
    #[arg(long)]
    resource: String,
    /// Approved revision, for a revision-sensitive action.
    #[arg(long)]
    revision: Option<String>,
    /// Unix seconds after which the grant stops being valid.
    #[arg(long)]
    expires_at: i64,
}

/// Signs one grant with the shared key file, returning its token.
///
/// # Errors
///
/// Returns an error when the key file cannot be read, is shorter than the
/// minimum, or the grant cannot be serialized.
fn sign_grant(args: &GrantSignArgs) -> Result<String> {
    let key = read_key_file(&args.key_file)?;
    anyhow::ensure!(
        key.len() >= MIN_GRANT_KEY_BYTES,
        "grant key must be at least {MIN_GRANT_KEY_BYTES} bytes, got {}",
        key.len()
    );
    let grant = Grant {
        principal: args.principal.clone(),
        request_id: args.request_id.clone(),
        action: args.action.clone(),
        repository: args.repository.clone(),
        resource: args.resource.clone(),
        revision: args.revision.clone(),
        expires_at: args.expires_at,
    };
    Ok(grant.sign(&key)?)
}

/// Loads proxy config from JSON or TOML.
///
/// # Errors
///
/// Returns an error if the file cannot be read or parsed.
fn load_config(path: &std::path::Path) -> Result<ProxyConfig> {
    let raw = std::fs::read_to_string(path)?;
    // Try JSON, then TOML.
    if let Ok(cfg) = serde_json::from_str::<ProxyConfig>(&raw) {
        return Ok(cfg);
    }
    let cfg: ProxyConfig = toml::from_str(&raw)?;
    Ok(cfg)
}

/// Runs a `policy` subcommand.
///
/// # Errors
///
/// Returns an error when the policy file or the fixture directory cannot be
/// read, or when any fixture mismatches (so the process exits non-zero).
fn run_command(command: &Command) -> Result<()> {
    match command {
        Command::Policy(PolicyArgs {
            cmd: PolicyCmd::Test { policy, fixtures },
        }) => {
            let summary = guardian_proxy::run_fixtures(policy, fixtures)?;
            println!(
                "guardian-proxy: policy test: {}/{} fixtures passed",
                summary.passed, summary.total
            );
            for failure in &summary.failures {
                eprintln!("guardian-proxy: policy test: FAIL: {failure}");
            }
            if summary.failures.is_empty() {
                Ok(())
            } else {
                anyhow::bail!(
                    "{} of {} fixtures failed",
                    summary.failures.len(),
                    summary.total
                )
            }
        }
        Command::Grant(GrantArgs {
            cmd: GrantCmd::Sign(args),
        }) => {
            println!("{}", sign_grant(args)?);
            Ok(())
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Some(path) = &cli.verify_audit {
        AuditLog::verify(path)?;
        println!("guardian-proxy: audit log {} verified", path.display());
        return Ok(());
    }
    if let Some(command) = &cli.command {
        return run_command(command);
    }
    let config = load_config(&cli.config)?;
    let bind = config.bind.clone();
    let state = match ProxyMediator::new(config.clone()) {
        Ok(mediator) => {
            println!(
                "guardian-proxy: bind={bind} upstream={} agent_id={} (agt-governance: {})",
                config.upstream,
                config.agent_id,
                if cfg!(feature = "agt-governance") {
                    "enabled"
                } else {
                    "stub"
                }
            );
            let mediator = Arc::new(mediator);
            match &config.audit_log {
                Some(path) => {
                    let audit = AuditLog::open(path)?;
                    println!("guardian-proxy: audit log at {path}");
                    guardian_proxy::AppState::with_audit(mediator, audit)
                }
                None => guardian_proxy::AppState::new(mediator),
            }
        }
        Err(err) => {
            // Fail closed but stay observable: /health turns 503 and every
            // tool call is denied until the configuration is fixed.
            eprintln!("guardian-proxy: FAIL-CLOSED: mediator init failed: {err}");
            guardian_proxy::AppState::degraded(err.to_string())
        }
    };
    // Applied on both paths: a degraded proxy must still require the
    // configured credentials before it answers.
    let mut state = state;
    state.metrics_token.clone_from(&config.metrics_token);
    state.ingress_token.clone_from(&config.ingress_token);
    let router = guardian_proxy::create_router_with_state(state);
    if exposed_without_token(&bind, config.ingress_token.as_deref()) {
        eprintln!(
            "guardian-proxy: WARNING: bind={bind} is not loopback and ingress_token is unset; \
             any host that can reach it can submit tool calls"
        );
    }
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    println!("guardian-proxy: listening on {bind}");
    axum::serve(listener, router).await?;
    Ok(())
}

/// True when `bind` listens beyond loopback with no ingress token guarding it.
fn exposed_without_token(bind: &str, ingress_token: Option<&str>) -> bool {
    if ingress_token.is_some() {
        return false;
    }
    if let Ok(addr) = bind.parse::<std::net::SocketAddr>() {
        return !addr.ip().is_loopback();
    }
    let host = bind.rsplit_once(':').map_or(bind, |(host, _)| host);
    !host.eq_ignore_ascii_case("localhost")
}

#[cfg(test)]
mod tests {
    use super::exposed_without_token;

    #[test]
    fn loopback_binds_need_no_token() {
        for bind in ["127.0.0.1:8080", "[::1]:8080", "localhost:8080"] {
            assert!(!exposed_without_token(bind, None), "{bind}");
        }
    }

    #[test]
    fn non_loopback_binds_warn_without_a_token() {
        for bind in [
            "0.0.0.0:8080",
            "[::]:8080",
            "192.168.1.5:8080",
            "proxy.internal:8080",
        ] {
            assert!(exposed_without_token(bind, None), "{bind}");
            assert!(!exposed_without_token(bind, Some("token")), "{bind}");
        }
    }
}

#[cfg(test)]
mod grant_signing_tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use guardian_proxy::{GrantOutcome, GrantPolicy, ProtectedTool};

    fn key_file(dir: &std::path::Path, key: &[u8]) -> PathBuf {
        let path = dir.join("grant.key");
        std::fs::write(&path, key).expect("write key");
        path
    }

    fn args(path: &std::path::Path) -> GrantSignArgs {
        GrantSignArgs {
            key_file: path.to_path_buf(),
            principal: "ci-bot".to_string(),
            request_id: "req-1".to_string(),
            action: "merge".to_string(),
            repository: "acme/widget".to_string(),
            resource: "123".to_string(),
            revision: Some("a1b2c3d".to_string()),
            expires_at: 4_000_000_000,
        }
    }

    /// The one working integration: a token this binary signs verifies in the
    /// proxy built from the same key file, newline and all.
    #[test]
    fn a_signed_token_verifies_in_the_proxy() {
        let dir = tempfile::tempdir().expect("tempdir");
        let key = b"0123456789abcdef0123456789abcdef";
        let path = key_file(dir.path(), &[key.as_slice(), b"\n"].concat());
        let token = sign_grant(&args(&path)).expect("sign");
        let protection: ProtectedTool = serde_yaml::from_str(
            "tool: repo.merge_pull_request\nrepository: repository\nresource: number\n",
        )
        .expect("parse protection");
        let policy = GrantPolicy::load(&path, vec![protection]).expect("policy");
        match policy.resolve(&[token.as_str()], None, 1_700_000_000) {
            GrantOutcome::Verified(grant) => {
                assert_eq!(grant.principal, "ci-bot");
                assert_eq!(grant.repository, "acme/widget");
                assert_eq!(grant.revision.as_deref(), Some("a1b2c3d"));
            }
            other => panic!("expected a verified grant, got {other:?}"),
        }
    }

    #[test]
    fn a_short_key_is_refused_rather_than_signed() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = key_file(dir.path(), b"short");
        let error = sign_grant(&args(&path)).expect_err("short key");
        assert!(error.to_string().contains("at least"), "{error}");
    }
}

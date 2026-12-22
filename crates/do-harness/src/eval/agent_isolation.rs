//! Agent isolation policy: declaration, verification, and recording (#805).
//!
//! The sandbox shapes the workspace and the agent's client state, but it is
//! not a security boundary: `trusted-local` runs execute with the caller's
//! privileges and can read anything the caller can (see the threat model).
//! An *opt-in* isolated run names an external executor — a container/VM
//! wrapper — and this module **verifies** it before the first trial instead
//! of trusting the claim: a probe written by the harness, run *through* the
//! executor, must fail to read a canary in a sibling temp directory (the
//! grader-path case) and a canary in the caller's `HOME` (the host-state
//! case) while still reading a permitted input, and it reports whether the
//! controller's loopback endpoint is reachable. A read that succeeds is a
//! leak; a read that fails is only evidence when the harness wrote the file
//! itself, which is why the probe uses absolute paths and markers instead of
//! cwd-relative absence.
//!
//! If verification fails, or the caller names no executor, the run refuses
//! **before launching any trial** and never falls back to `trusted-local`
//! silently. Every report then records the requested and effective isolation
//! level, the executor identity (a hash of the template, so no host path
//! enters a report), the non-secret policy digest, and the probe evidence.

use std::path::Path;

use anyhow::{Result, bail};
use sha2::{Digest, Sha256};

use super::grading::FixtureInputs;

// The probe is an implementation detail; callers keep the same paths.
pub(in crate::eval) use super::agent_isolation_probe::verify;

/// Isolation level of a run that shapes the workspace and client state only.
pub(in crate::eval) const TRUSTED_LOCAL: &str = "trusted-local";

/// Isolation level of a run whose executor passed the denial probe.
pub(in crate::eval) const ISOLATED: &str = "isolated";

/// Identity recorded for the executor this harness implements itself.
pub(in crate::eval) const LOCAL_EXECUTOR: &str = "local-bash";

/// Declared network reach of agent trials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::eval) enum Network {
    /// Trials must not reach the controller's loopback endpoint (default).
    Blocked,
    /// Trials may reach it; the caller declared the executor provides what it
    /// needs (for example outbound model API access).
    Inherited,
}

impl Network {
    /// Wire name shared by the CLI, the report, and the policy digest.
    pub(in crate::eval) const fn as_str(self) -> &'static str {
        match self {
            Self::Blocked => "blocked",
            Self::Inherited => "inherited",
        }
    }

    /// Parses the `--agent-network` value; refuses anything unknown.
    pub(in crate::eval) fn parse(value: &str) -> Result<Self> {
        match value {
            "blocked" => Ok(Self::Blocked),
            "inherited" => Ok(Self::Inherited),
            other => bail!(
                "--agent-network accepts 'blocked' or 'inherited', not '{other}': an undeclared \
                 network reach cannot be recorded"
            ),
        }
    }
}

/// Isolation the caller asked for.
#[derive(Debug, Clone)]
pub(in crate::eval) struct Request {
    /// External executor template with `{cmd}` (required) and `{root}`.
    pub(in crate::eval) executor: Option<String>,
    /// Declared network reach for isolated trials.
    pub(in crate::eval) network: Network,
}

impl Request {
    /// The requested isolation level.
    pub(in crate::eval) fn level(&self) -> &'static str {
        if self.executor.is_some() {
            ISOLATED
        } else {
            TRUSTED_LOCAL
        }
    }
}

/// What the probe observed for one isolation dimension.
#[derive(Debug, Clone, serde::Serialize)]
pub(in crate::eval) struct ProbeEvidence {
    /// `readable` when the executor could read the controller's sibling-temp
    /// canary — the grader-path leak the probe exists to catch.
    pub(in crate::eval) grader: &'static str,
    /// `readable` when the executor could read the canary in the caller's HOME.
    pub(in crate::eval) host: &'static str,
    /// `readable` when the workspace's permitted input stayed readable.
    pub(in crate::eval) input: &'static str,
    /// `reachable` when the executor could connect to the controller's
    /// loopback endpoint.
    pub(in crate::eval) net: &'static str,
}

impl ProbeEvidence {
    /// Whether the observation satisfies the requested policy.
    pub(in crate::eval) fn satisfies(&self, network: Network) -> bool {
        let filesystem = self.grader == "unreadable" && self.host == "unreadable";
        let permitted = self.input == "readable";
        let net = match network {
            Network::Blocked => self.net == "blocked",
            Network::Inherited => true,
        };
        filesystem && permitted && net
    }

    /// Names the failed dimensions for a refusal message.
    pub(in crate::eval) fn violations(&self, network: Network) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.grader == "readable" {
            out.push("the executor read the grader-path canary (a path outside the workspace)");
        }
        if self.host == "readable" {
            out.push("the executor read the host-state canary in the caller's HOME");
        }
        if self.input != "readable" {
            out.push("the executor could not read the permitted input inside the workspace");
        }
        if network == Network::Blocked && self.net == "reachable" {
            out.push("the executor reached the controller's loopback endpoint");
        }
        out
    }
}

/// Recorded isolation policy of one skill's eval report.
#[derive(Debug, Clone, serde::Serialize)]
pub(in crate::eval) struct Policy {
    /// Level the caller asked for.
    pub(in crate::eval) requested: &'static str,
    /// Level the run actually had; equal to `requested` once a run records a
    /// report, because a failed verification never produces one.
    pub(in crate::eval) effective: &'static str,
    /// `local-bash`, or `sha256:<hex>` of the executor template (a hash keeps
    /// host paths out of reports).
    pub(in crate::eval) executor: String,
    /// Declared and observed network reach (`blocked` or `inherited`).
    pub(in crate::eval) network: &'static str,
    /// Credential names the caller allowed; never their values.
    pub(in crate::eval) credentials: Vec<String>,
    /// SHA-256 over the non-secret declaration: both arms of a comparison
    /// resolve one policy per fixture, so an equal digest proves they ran
    /// under the same declared conditions; a different one is a policy
    /// difference the caller must resolve rather than average into a lift.
    #[serde(rename = "policy_digest")]
    pub(in crate::eval) digest: String,
    /// Probe observations for an isolated run; `None` for `trusted-local`.
    pub(in crate::eval) probe: Option<ProbeEvidence>,
}

/// Fixed-order serialization of the non-secret declaration the digest covers.
#[derive(serde::Serialize)]
struct DigestInput<'a> {
    version: u32,
    level: &'static str,
    executor: &'a str,
    network: &'static str,
    credentials: &'a [String],
    inputs: DigestInputs<'a>,
}

/// Fixture-input part of the digest: which contract declared what.
#[derive(serde::Serialize)]
struct DigestInputs<'a> {
    version: u32,
    source: &'a str,
    declared: usize,
}

impl Policy {
    /// Policy recorded by a run that made no isolation claim beyond the
    /// sandbox, with no executor named.
    pub(in crate::eval) fn trusted_local(credentials: &[String]) -> Self {
        Self::build(
            TRUSTED_LOCAL,
            LOCAL_EXECUTOR,
            Network::Inherited,
            credentials,
            None,
            None,
        )
    }

    /// Policy recorded by an isolated run whose probe passed.
    pub(in crate::eval) fn isolated(
        request: &Request,
        evidence: ProbeEvidence,
        credentials: &[String],
        inputs: Option<&FixtureInputs>,
    ) -> Self {
        let executor = request
            .executor
            .as_deref()
            .map_or_else(|| LOCAL_EXECUTOR.to_owned(), executor_identity);
        let effective = if executor == LOCAL_EXECUTOR {
            TRUSTED_LOCAL
        } else {
            ISOLATED
        };
        Self::build(
            request.level(),
            &executor,
            request.network,
            credentials,
            inputs,
            Some(evidence),
        )
        .with_effective(effective)
    }

    fn build(
        requested: &'static str,
        executor: &str,
        network: Network,
        credentials: &[String],
        inputs: Option<&FixtureInputs>,
        probe: Option<ProbeEvidence>,
    ) -> Self {
        let mut credentials = credentials.to_vec();
        credentials.sort();
        credentials.dedup();
        let digest = policy_digest(requested, executor, network, &credentials, inputs);
        Policy {
            requested,
            effective: requested,
            executor: executor.to_owned(),
            network: network.as_str(),
            credentials,
            digest,
            probe,
        }
    }

    /// Overrides the effective level while keeping the policy declaration.
    fn with_effective(mut self, effective: &'static str) -> Self {
        self.effective = effective;
        self
    }
}

/// Executor identity recorded in reports: a hash, never the template text,
/// so a mount path in a container wrapper cannot leak into a report.
fn executor_identity(template: &str) -> String {
    format!(
        "sha256:{}",
        hex::encode(Sha256::digest(template.as_bytes()))
    )
}

/// SHA-256 over the canonical, fixed-order policy declaration.
fn policy_digest(
    level: &'static str,
    executor: &str,
    network: Network,
    credentials: &[String],
    inputs: Option<&FixtureInputs>,
) -> String {
    let declared = inputs.map_or((0, "none", 0), |i| (i.version, i.source, i.declared));
    let input = DigestInput {
        version: 1,
        level,
        executor,
        network: network.as_str(),
        credentials,
        inputs: DigestInputs {
            version: declared.0,
            source: declared.1,
            declared: declared.2,
        },
    };
    // Serialization of a struct with fixed field order is deterministic.
    let bytes = serde_json::to_vec(&input).unwrap_or_default();
    hex::encode(Sha256::digest(&bytes))
}

/// Wraps `command` in the executor `template` for execution in `root`.
///
/// `{cmd}` is required and receives the shell-quoted agent command; `{root}`
/// receives the shell-quoted workspace path. A template without `{cmd}`
/// cannot run a trial and is refused instead of executing something else.
pub(in crate::eval) fn wrap(template: &str, root: &Path, command: &str) -> Result<String> {
    if !template.contains("{cmd}") {
        bail!(
            "--agent-executor must contain the {{cmd}} placeholder: a template that names \
             no command cannot run a trial"
        );
    }
    let wrapped = template
        .replace("{root}", &shell_quote(&root.display().to_string()))
        .replace("{cmd}", &shell_quote(command));
    Ok(wrapped)
}

/// POSIX single-quote escaping for one shell word.
pub(in crate::eval) fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
#[path = "agent_isolation_tests.rs"]
mod tests;

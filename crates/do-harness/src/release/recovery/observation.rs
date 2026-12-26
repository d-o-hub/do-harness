//! The remote state a release observation records (#881).
//!
//! Every field here is something the caller read from an authoritative source —
//! the tag ref, the `GitHub` Release and its assets, the crate registry, the npm
//! registry, and the commit statuses. The binary never fetches any of it: the
//! workflow owns the network, this type owns the contract, and a review can see
//! exactly what was compared.

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use std::path::Path;

use crate::release::journal;

/// The authoritative remote state a caller observed, offline from the binary's
/// point of view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    /// `owner/repo` the observation belongs to.
    pub repository: String,
    /// Release tag that was observed.
    pub tag: String,
    /// The commit the remote tag points at, when it exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_target_sha: Option<String>,
    /// The `GitHub` Release, when one exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<ReleaseState>,
    /// Crate versions the registry serves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crates: Vec<CrateState>,
    /// npm versions the registry serves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub npm: Vec<NpmState>,
    /// The completion receipt the release commit carries, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<ReceiptState>,
    /// When the observation was collected, RFC 3339 UTC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collected_at: Option<String>,
}

/// One observed `GitHub` Release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseState {
    /// Whether release immutability is on, which is what makes an asset proof.
    pub immutable: bool,
    /// Assets the release carries.
    #[serde(default)]
    pub assets: Vec<Asset>,
}

/// One observed release asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    /// Asset file name.
    pub name: String,
    /// Digest `GitHub` reports for the asset, when it reports one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
}

/// One observed crate version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrateState {
    /// Crate name.
    pub name: String,
    /// Version the registry serves.
    pub version: String,
    /// SHA-256 the registry reports for that version, when it reports one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum: Option<String>,
}

/// One observed npm package version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpmState {
    /// Package name, scope included.
    pub name: String,
    /// Version the registry serves.
    pub version: String,
}

/// One observed completion receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptState {
    /// Commit status context, expected to be `release/verified/<tag>`.
    pub context: String,
    /// Commit the status is attached to.
    pub sha: String,
    /// Status state; absent means `success`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

impl Observation {
    /// Reads an observation file.
    ///
    /// # Errors
    ///
    /// Fails on an unreadable file, invalid JSON, an unknown field, and any
    /// shape violation [`Self::validate`] reports.
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read the observation at {}", path.display()))?;
        let observation: Self = serde_json::from_str(&text)
            .with_context(|| format!("{} is not a valid release observation", path.display()))?;
        observation.validate()?;
        Ok(observation)
    }

    /// Enforces the observation's shape.
    ///
    /// # Errors
    ///
    /// Names the field that is malformed: the repository, the tag, a commit, a
    /// digest, or an empty package name.
    pub fn validate(&self) -> Result<()> {
        ensure!(
            journal::is_repository(&self.repository),
            "`{}` is not a `owner/repo` repository identity",
            self.repository
        );
        ensure!(
            journal::is_tag(&self.tag),
            "`{}` is not a `vMAJOR.MINOR.PATCH` release tag",
            self.tag
        );
        if let Some(sha) = &self.tag_target_sha {
            ensure!(
                journal::is_sha(sha),
                "the tag target `{sha}` is not a 40-character hexadecimal commit"
            );
        }
        if let Some(release) = &self.release {
            for asset in &release.assets {
                ensure!(!asset.name.trim().is_empty(), "an asset carries no name");
                if let Some(digest) = &asset.digest {
                    ensure!(
                        journal::is_digest(digest),
                        "asset `{}` carries `{digest}`, which is not a digest",
                        asset.name
                    );
                }
            }
        }
        for krate in &self.crates {
            ensure!(!krate.name.trim().is_empty(), "a crate carries no name");
            ensure!(
                !krate.version.trim().is_empty(),
                "crate `{}` carries no version",
                krate.name
            );
        }
        for package in &self.npm {
            ensure!(
                !package.name.trim().is_empty(),
                "an npm package carries no name"
            );
            ensure!(
                !package.version.trim().is_empty(),
                "npm package `{}` carries no version",
                package.name
            );
        }
        if let Some(receipt) = &self.receipt {
            ensure!(
                journal::is_sha(&receipt.sha),
                "the receipt is attached to `{}`, which is not a 40-character commit",
                receipt.sha
            );
            ensure!(
                !receipt.context.trim().is_empty(),
                "the receipt carries an empty context"
            );
        }
        Ok(())
    }
}

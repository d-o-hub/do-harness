//! The journal's contract checks (#881).
//!
//! Split from `journal.rs` so each file stays inside the modularity cap.

use anyhow::{Result, ensure};

use super::fields::{is_field_key, validate_time};
use super::{
    MAX_ATTEMPT, MAX_FIELDS, MAX_TEXT, Scope, StageRecord, StageStatus, contains_secret, is_digest,
    is_repository, is_sha, is_tag,
};

impl Scope {
    /// Validates the scope's shape.
    ///
    /// # Errors
    ///
    /// Names the field that is malformed: the repository, the tag, the release
    /// commit, the run id, the attempt, or the mode.
    pub fn validate(&self) -> Result<()> {
        ensure!(
            is_repository(&self.repository),
            "`{}` is not a `owner/repo` repository identity",
            self.repository
        );
        ensure!(
            is_tag(&self.tag),
            "`{}` is not a `vMAJOR.MINOR.PATCH` release tag",
            self.tag
        );
        ensure!(
            is_sha(&self.release_sha),
            "`{}` is not a 40-character hexadecimal release commit",
            self.release_sha
        );
        if let Some(run) = self.workflow_run {
            ensure!(run > 0, "a workflow run id must be greater than zero");
        }
        ensure!(
            (1..=MAX_ATTEMPT).contains(&self.attempt),
            "attempt {} is outside 1..={MAX_ATTEMPT}",
            self.attempt
        );
        Ok(())
    }
}

impl StageRecord {
    /// Validates one stage's record.
    ///
    /// # Errors
    ///
    /// Names the stage and the field: the entry counts and text bounds, the
    /// digest grammar, the timestamp grammar and order, the evidence a verified
    /// stage needs, the reason a failed or skipped stage needs, and any secret
    /// that survived redaction.
    pub fn validate(&self) -> Result<()> {
        let stage = self.stage.as_str();
        for (label, fields) in [
            ("expected", &self.expected),
            ("digests", &self.digests),
            ("evidence", &self.evidence),
        ] {
            ensure!(
                fields.len() <= MAX_FIELDS,
                "stage `{stage}` records {} {label} entries; at most {MAX_FIELDS} are kept",
                fields.len()
            );
            for (key, value) in fields {
                ensure!(
                    is_field_key(key),
                    "stage `{stage}` names the {label} entry `{key}`, which is not a lowercase \
                     word"
                );
                ensure!(
                    value.chars().count() <= MAX_TEXT,
                    "stage `{stage}` gives `{key}` a value longer than {MAX_TEXT} characters"
                );
                ensure!(
                    !contains_secret(value) && !contains_secret(key),
                    "stage `{stage}` leaks a secret-like value in `{key}`; redact it before \
                     recording the journal"
                );
            }
        }
        for (name, digest) in &self.digests {
            ensure!(
                is_digest(digest),
                "stage `{stage}` records `{name}={digest}`, which is neither a SHA-256 digest \
                 nor a `sha256:` prefixed one"
            );
        }
        validate_time(stage, "started_at", self.started_at.as_deref())?;
        validate_time(stage, "finished_at", self.finished_at.as_deref())?;
        if let (Some(start), Some(end)) = (&self.started_at, &self.finished_at) {
            ensure!(
                start <= end,
                "stage `{stage}` finished at {end}, before it started at {start}"
            );
        }
        if let Some(reason) = &self.reason {
            ensure!(
                !reason.trim().is_empty(),
                "stage `{stage}` carries an empty reason"
            );
            ensure!(
                reason.chars().count() <= MAX_TEXT,
                "stage `{stage}` carries a reason longer than {MAX_TEXT} characters"
            );
            ensure!(
                !contains_secret(reason),
                "stage `{stage}` leaks a secret-like value in its reason; pass the reason \
                 through `release journal record`, which redacts it"
            );
        }
        match self.status {
            StageStatus::Verified => ensure!(
                !self.evidence.is_empty() || !self.digests.is_empty(),
                "stage `{stage}` is verified without evidence; a claim with nothing behind it \
                 is not proof"
            ),
            StageStatus::Failed | StageStatus::Skipped => ensure!(
                self.reason.is_some(),
                "stage `{stage}` is {} without a reason; record why",
                self.status.as_str()
            ),
            StageStatus::Pending | StageStatus::Unknown => {}
        }
        Ok(())
    }
}

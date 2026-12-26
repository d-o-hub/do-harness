//! `do-harness release` — release tooling shipped with the binary.
//!
//! The derivation half is the release policy of this project as the binary ships
//! it (#679): the version, the basis tag, the commit classes, the bump table, the
//! rename hold, the pending-release gate, the batch threshold that decides
//! whether a bump opens a proposal at all, and the sweep that applies the next
//! version (#824) — reported offline and hermetically. `release self-test` proves
//! those rules in the caller's repository, which is why the retired shell
//! `scripts/release-manager.sh` needed no successor.
//!
//! The notes half ports `scripts/release-notes.sh` (#680): deterministic
//! composition of the `GitHub` Release body, offline and hermetic, while the
//! calling workflow owns the `gh api` network I/O.

pub mod derive;
pub mod eligible;
pub mod journal;
pub mod notes;
mod prepare;
pub mod recovery;
pub mod scaffold;
mod self_test;
mod version;

use prepare::PrepareOptions;
use scaffold::{Options as ScaffoldOptions, Overrides};

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};

use crate::cli::{JournalAction, NotesAction, ReleaseAction};
use crate::config::ReleaseConfig;
use crate::output;
use crate::report::Format;

/// Dispatches a `release` action.
///
/// # Errors
///
/// Returns the compose/check/seed failure verbatim; the caller classifies it
/// (exit 1) rather than the command deciding its own exit code.
#[allow(clippy::too_many_lines)]
pub fn run(
    root: &Path,
    action: ReleaseAction,
    release: Option<&ReleaseConfig>,
    dry_run: bool,
) -> Result<()> {
    let action = match action {
        ReleaseAction::Status {
            reference,
            published,
        } => {
            let derivation = derive::derive(root, &reference, published.as_deref())?;
            print!("{}", derivation.render(Format::Text));
            return Ok(());
        }
        ReleaseAction::Next {
            reference,
            format,
            published,
        } => {
            let derivation = derive::derive(root, &reference, published.as_deref())?;
            print!("{}", derivation.render(format));
            return Ok(());
        }
        ReleaseAction::Eligible {
            release_worthy,
            bump,
            force,
            format,
        } => {
            let verdict = eligible::eligible(&release_worthy, &bump, force)?;
            print!("{}", eligible::render(verdict, format));
            return Ok(());
        }
        ReleaseAction::Prepare {
            target,
            format,
            no_lock,
            no_man,
        } => {
            let config = release.cloned().unwrap_or_default();
            let options = PrepareOptions {
                dry_run,
                no_lock,
                no_man,
            };
            let outcome = prepare::prepare(root, &target, &config, options)?;
            print!("{}", outcome.render(format));
            return Ok(());
        }
        ReleaseAction::Scaffold {
            force,
            format,
            version_source,
            target,
            publish,
            self_test,
        } => {
            if self_test {
                return scaffold::self_test();
            }
            let overrides = Overrides {
                version_source: version_source
                    .as_deref()
                    .map(scaffold::parse_version_source)
                    .transpose()?,
                targets: target,
                publishes: publish
                    .iter()
                    .map(|name| scaffold::parse_publish(name))
                    .collect::<Result<Vec<_>>>()?,
            };
            let options = ScaffoldOptions {
                force,
                dry_run,
                overrides,
            };
            let outcome = scaffold::scaffold(root, &options)?;
            print!("{}", outcome.render(format));
            return Ok(());
        }
        ReleaseAction::SelfTest => return self_test::run().map(|_passed| ()),
        ReleaseAction::Journal { action } => return run_journal(action, dry_run),
        ReleaseAction::Recovery {
            journal: journal_path,
            observed,
            max_attempts,
            format,
        } => return recover(&journal_path, &observed, max_attempts, format),
        ReleaseAction::Notes { action } => action,
    };
    match action {
        NotesAction::Compose {
            tag,
            generated,
            out,
            curated,
            impact,
            artifacts,
        } => notes::compose(
            root,
            &tag,
            &generated,
            &out,
            curated.as_deref(),
            impact.as_deref(),
            artifacts.as_deref(),
        ),
        NotesAction::Check { tag, file, .. } => notes::check(&tag, &file),
        NotesAction::Seed { tag, out } => notes::seed(root, &tag, out.as_deref()),
        NotesAction::SelfTest { .. } => self_test(root, Format::Text),
    }
}

/// Hermetic can-fail proofs, the port of the script's `--self-test`: a
/// compliant body passes, and every refusal class is proven to fire.
///
/// # Errors
///
/// Returns an error naming the proof that failed.
pub fn self_test(root: &Path, format: Format) -> Result<()> {
    let work = tempfile::tempdir().context("failed to create the self-test workspace")?;
    let generated = work.path().join("generated.md");
    let impact = work.path().join("impact.md");
    let artifacts = work.path().join("artifacts.json");
    std::fs::write(&generated, notes::SELF_TEST_GENERATED)?;
    std::fs::write(&impact, notes::SELF_TEST_IMPACT)?;
    std::fs::write(&artifacts, notes::SELF_TEST_ARTIFACTS)?;

    let composed = work.path().join("composed.md");
    notes::compose(
        root,
        "v0.1.3",
        &generated,
        &composed,
        None,
        Some(&impact),
        Some(&artifacts),
    )?;
    notes::check("v0.1.3", &composed)
        .context("self-test: notes composed from the template failed the check")?;

    let body = std::fs::read_to_string(&composed)?;
    if body.find("## Consumer Impact").unwrap_or(0) > body.find("## Changes").unwrap_or(0) {
        bail!("self-test: the Consumer Impact section is not before the change list");
    }
    let (regrouped, want, have) = notes::regroup(notes::SELF_TEST_GENERATED);
    if want != have {
        bail!("self-test: the composed body lost pull requests");
    }
    if !regrouped.contains("### Breaking changes") {
        bail!("self-test: a breaking change lost its section");
    }

    // Negative control: the bare generator output is exactly the shape a
    // release must not ship.
    let reason = match notes::check("v0.1.3", &generated) {
        Ok(()) => bail!("self-test: a bare generated dump passed the check"),
        Err(error) => format!("{error:#}"),
    };
    if !reason.contains("## Install") {
        bail!("self-test: the rejection did not name the missing sections");
    }

    // Negative control: a placeholder that survived substitution.
    let placeholder = work.path().join("placeholder.md");
    std::fs::write(&placeholder, body.replace("v0.1.3", "{{TAG}}"))?;
    if notes::check("v0.1.3", &placeholder).is_ok() {
        bail!("self-test: an unsubstituted placeholder passed the check");
    }

    // Negative control: a body composed without the impact matrix.
    let no_impact = work.path().join("no-impact.md");
    notes::compose(root, "v0.1.3", &generated, &no_impact, None, None, None)?;
    let reason = match notes::check("v0.1.3", &no_impact) {
        Ok(()) => bail!("self-test: a body without the matrix passed the check"),
        Err(error) => format!("{error:#}"),
    };
    if !reason.contains("## Consumer Impact") {
        bail!("self-test: the rejection did not name the missing matrix section");
    }

    // `seed` controls: byte-identical, never overwriting, refusing a bad tag.
    let stub = work.path().join("stub.md");
    notes::seed(root, "v0.1.3", Some(&stub))?;
    // Byte-identical to the template `seed` used: the repository's own file, or
    // the embedded copy when the checkout carries none.
    if std::fs::read_to_string(&stub)? != notes::template(root)?.into_owned() {
        bail!("self-test: the seeded stub is not byte-identical to the template");
    }
    std::fs::write(
        &stub,
        std::fs::read_to_string(&stub)? + "edited during review\n",
    )?;
    notes::seed(root, "v0.1.3", Some(&stub))?;
    if !std::fs::read_to_string(&stub)?.ends_with("edited during review\n") {
        bail!("self-test: a second seed overwrote an edited header");
    }
    let rejected = work.path().join("no-v-prefix.md");
    if notes::seed(root, "0.1.3", Some(&rejected)).is_ok() || rejected.exists() {
        bail!("self-test: seed accepted a tag without the v prefix or wrote a file");
    }
    let message = "release notes self-test OK (regroups by type, keeps every bullet, places the \
        impact matrix before the changes, seeds without overwriting, and rejects a bare dump, \
        an unsubstituted placeholder, and a missing matrix)";
    match format {
        Format::Json => println!("{{\"ok\": true, \"message\": \"{message}\"}}"),
        Format::Text => println!("{message}"),
    }
    Ok(())
}

/// Reconciles a journal against observed remote state and prints the summary.
///
/// A `stop` decision is reported to stdout first and then fails the command, so
/// a pipeline cannot read a contradiction as a green summary.
fn recover(journal_path: &Path, observed: &Path, max_attempts: u32, format: Format) -> Result<()> {
    let report = recovery::reconcile_files(journal_path, observed, max_attempts)?;
    output::out(report.render(format).trim_end());
    if report.decision == recovery::Decision::Stop {
        let reason = report.notes.first().cloned().unwrap_or_else(|| {
            format!(
                "`{}` is not proved by remote state",
                report
                    .first_unverified
                    .map_or("the release", journal::StageId::as_str)
            )
        });
        bail!("recovery stopped: {reason}");
    }
    Ok(())
}

/// Records or validates a journal, the write half of #881.
fn run_journal(action: JournalAction, dry_run: bool) -> Result<()> {
    match action {
        JournalAction::Check { file, format } => {
            let journal = journal::Journal::load(&file)?;
            match format {
                Format::Json => output::out(
                    serde_json::to_string_pretty(&journal)
                        .context("failed to render the journal")?,
                ),
                Format::Text => output::out(journal.summary()),
            }
            Ok(())
        }
        JournalAction::Record {
            file,
            stage,
            status,
            repository,
            tag,
            sha,
            run,
            attempt,
            mode,
            expected,
            digest,
            evidence,
            reason,
            started_at,
            finished_at,
            format,
        } => {
            let mut journal = if file.exists() {
                let existing = journal::Journal::load(&file)?;
                ensure_same_scope(
                    &existing.scope,
                    repository.as_deref(),
                    tag.as_deref(),
                    sha.as_deref(),
                    run,
                    attempt,
                    mode,
                )?;
                existing
            } else {
                journal::Journal::new(journal::Scope {
                    repository: require(repository, "--repository")?,
                    tag: require(tag, "--tag")?,
                    release_sha: require(sha, "--sha")?,
                    workflow_run: run,
                    attempt: attempt.unwrap_or(1),
                    mode: require(mode, "--mode")?,
                })?
            };
            let moment = journal::now();
            journal.record(journal::StageRecord {
                stage,
                status,
                started_at: started_at.or_else(|| Some(moment.clone())),
                finished_at: finished_at.or(Some(moment)),
                expected: journal::parse_fields(&expected, "expected")?,
                digests: journal::parse_fields(&digest, "digest")?,
                evidence: journal::parse_fields(&evidence, "evidence")?,
                reason: reason.map(|text| journal::redact(&text)),
            })?;
            if dry_run {
                output::out(journal.summary());
                output::out("dry run: the journal was not written");
                return Ok(());
            }
            journal.save(&file)?;
            match format {
                Format::Json => output::out(
                    serde_json::to_string_pretty(&journal)
                        .context("failed to render the journal")?,
                ),
                Format::Text => output::out(journal.summary()),
            }
            Ok(())
        }
    }
}

/// A scope flag a new journal cannot do without.
fn require<T>(value: Option<T>, flag: &str) -> Result<T> {
    value.with_context(|| {
        format!(
            "a new journal needs {flag}; without it the record cannot say which release attempt \
             it describes"
        )
    })
}

/// Refuses a record that would rewrite the scope an existing journal describes.
fn ensure_same_scope(
    scope: &journal::Scope,
    repository: Option<&str>,
    tag: Option<&str>,
    sha: Option<&str>,
    run: Option<u64>,
    attempt: Option<u32>,
    mode: Option<journal::Mode>,
) -> Result<()> {
    let matches = |given: Option<&str>, recorded: &str, flag: &str| -> Result<()> {
        if let Some(given) = given {
            ensure!(
                given == recorded,
                "the journal describes {flag} `{recorded}`; this record says `{given}` — one \
                 journal describes one release attempt"
            );
        }
        Ok(())
    };
    matches(repository, &scope.repository, "--repository")?;
    matches(tag, &scope.tag, "--tag")?;
    matches(sha, &scope.release_sha, "--sha")?;
    if let Some(run) = run {
        ensure!(
            scope.workflow_run == Some(run),
            "the journal describes workflow run {:?}; this record says {run}",
            scope.workflow_run
        );
    }
    if let Some(attempt) = attempt {
        ensure!(
            scope.attempt == attempt,
            "the journal describes attempt {}; this record says {attempt}",
            scope.attempt
        );
    }
    if let Some(mode) = mode {
        ensure!(
            scope.mode == mode,
            "the journal describes mode `{}`; this record says `{}`",
            scope.mode.as_str(),
            mode.as_str()
        );
    }
    Ok(())
}

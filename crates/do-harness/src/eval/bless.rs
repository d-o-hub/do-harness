//! Blessing: pins grader hashes and ratchets the pass-rate bar.

use anyhow::{Result, bail};

use super::grading::{LiftState, SkillReport};

pub(super) async fn bless_skill(
    conn: &do_harness_db::Connection,
    name: &str,
    report: &SkillReport,
    hashes: &crate::eval_integrity::GraderHashes,
    approver: &str,
    format: crate::report::Format,
) -> Result<()> {
    ensure_blessable(name, report)?;
    // A lift floor is measured against one set of graders, so capture whether
    // they changed before the baseline below is overwritten. Re-blessing a new
    // fixture set starts its floor from its own lift; ratcheting across that
    // boundary would make a legitimate fixture change permanently unreachable.
    let previous = do_harness_db::get_grader_baseline(conn, name).await?;
    let fixture_set_changed = previous
        .as_ref()
        .is_some_and(|baseline| !hashes.matches_baseline(baseline));
    do_harness_db::bless_grader_baseline(
        conn,
        name,
        &hashes.walkthrough_sha,
        &hashes.specs_sha,
        approver,
        None,
    )
    .await?;
    if report.graded > 0 {
        let best = do_harness_db::max_pass_rate(conn, name).await?;
        if let Some(floor) = crate::eval_integrity::GraderHashes::bar_floor(best) {
            if do_harness_db::raise_skill_bar(conn, name, report.mode, floor).await? {
                super::diag!(
                    format,
                    "{name}: blessed; {} bar floor raised to {floor:.2}",
                    report.mode
                );
            } else {
                super::diag!(
                    format,
                    "{name}: blessed; {} bar floor unchanged",
                    report.mode
                );
            }
        }
        if let Some(floor) = crate::eval_integrity::GraderHashes::lift_floor(report.lift) {
            let moved = if fixture_set_changed {
                do_harness_db::set_lift_floor(conn, name, report.mode, floor).await?
            } else {
                do_harness_db::raise_lift_floor(conn, name, report.mode, floor).await?
            };
            if moved {
                let verb = if fixture_set_changed {
                    "reset"
                } else {
                    "raised"
                };
                super::diag!(
                    format,
                    "{name}: blessed; {} lift floor {verb} to {floor:+.2}",
                    report.mode,
                );
            } else {
                super::diag!(
                    format,
                    "{name}: blessed; {} lift floor unchanged",
                    report.mode
                );
            }
        }
    } else {
        super::diag!(
            format,
            "{name}: blessed; no graded assertions so no bar was set"
        );
    }
    Ok(())
}

/// Refuses a bless that would pin incomplete or unwinnable evidence.
///
/// A floor is the highest pass rate ever blessed, so it is only meaningful when
/// the run behind it is complete: every requested trial produced a graded
/// outcome, every graded assertion is green, and the lift baseline is usable.
fn ensure_blessable(name: &str, report: &SkillReport) -> Result<()> {
    if report.gate_failed {
        bail!("cannot bless skill '{name}': structure gate failed; fix it and rerun with --bless");
    }
    if report.fixture.evals_invalid() {
        bail!(
            "cannot bless skill '{name}': evals/evals.json does not parse; \
             fix the fixture and rerun with --bless"
        );
    }
    if report.graded == 0 {
        bail!(
            "cannot bless skill '{name}': no graded assertions were executed; \
             bless requires green evidence, not an empty run"
        );
    }
    if !report.trials.complete() {
        bail!(
            "cannot bless skill '{name}': {} of {} requested trials completed; \
             bless requires one graded outcome per requested trial",
            report.trials.completed,
            report.trials.requested
        );
    }
    if report.passed < report.graded {
        bail!(
            "cannot bless skill '{name}': {}/{} assertions green; only fully green runs are blessable",
            report.passed,
            report.graded
        );
    }
    if matches!(
        report.lift_state,
        LiftState::Invalid | LiftState::Contaminated
    ) {
        bail!(
            "cannot bless skill '{name}': lift measurement is {} ({}); \
             fix the baseline and rerun with --bless",
            report.lift_state.as_str(),
            report
                .lift_reason
                .as_deref()
                .unwrap_or("no reason recorded")
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use crate::eval::grading::{LiftState, empty_report};
    use crate::eval::trials::TrialCounts;

    use super::{bless_skill, ensure_blessable};

    /// A green, complete run: the base the refusal tests make one thing wrong.
    fn blessable_report() -> crate::eval::grading::SkillReport {
        let mut report = empty_report();
        report.graded = 1;
        report.passed = 1;
        report.pass_rate = Some(1.0);
        report.trials = TrialCounts::single();
        report
    }

    #[test]
    fn incomplete_trials_are_not_blessable() {
        let mut report = blessable_report();
        // One observation that claims to be five is exactly the evidence the
        // floor must never be raised on.
        report.trials = TrialCounts {
            requested: 5,
            attempted: 1,
            completed: 1,
        };

        let error = ensure_blessable("test-skill", &report)
            .expect_err("an incomplete trial set must not be blessable")
            .to_string();

        assert!(error.contains("1 of 5 requested trials"), "{error}");
    }

    #[test]
    fn a_complete_green_run_is_blessable() {
        ensure_blessable("test-skill", &blessable_report()).expect("a complete green run blesses");
    }

    /// A helper so the hash fixture reads as one value, not two strings.
    fn crate_hashes() -> crate::eval_integrity::GraderHashes {
        crate::eval_integrity::GraderHashes {
            walkthrough_sha: "walkthrough".to_owned(),
            specs_sha: "specs".to_owned(),
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_contaminated_lift_is_not_blessable_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let conn = do_harness_db::connect_and_migrate(dir.path())
            .await
            .unwrap();
        let mut report = blessable_report();
        report.lift_state = LiftState::Contaminated;
        report.lift_reason = Some("baseline regenerated its guidance".to_owned());

        let error = bless_skill(
            &conn,
            "test-skill",
            &report,
            &crate_hashes(),
            "approver",
            crate::report::Format::Text,
        )
        .await
        .expect_err("a contaminated lift must not be blessed")
        .to_string();

        assert!(error.contains("contaminated"), "{error}");
        assert!(
            do_harness_db::get_grader_baseline(&conn, "test-skill")
                .await
                .unwrap()
                .is_none(),
            "a refused bless must not write a grader baseline"
        );
        assert!(
            do_harness_db::get_skill_bar(
                &conn,
                "test-skill",
                do_harness_types::EvalMode::Deterministic
            )
            .await
            .unwrap()
            .is_none(),
            "a refused bless must not write a pass-rate floor"
        );
    }
}

//! Unit table for `update-base`'s author authorization (#781).
//!
//! The regression: `pr sweep` classifies authorship with `is_bot_author`, which
//! honours `GitHub`'s `is_bot` flag, while `pr update-base` compared the login
//! against the documented bot name forms only. An App head such as
//! `app/github-actions` therefore carried no `[bot]` suffix and was refused as
//! `unauthorized`, even though the sweep had already declared it owned — so the
//! automation could report a PR it was never able to make mergeable.

use super::{EligibilityOutcome, author_decision};
use crate::pr::gh::CommentAuthor;

fn author(login: &str, is_bot: bool) -> CommentAuthor {
    CommentAuthor {
        login: login.to_owned(),
        is_bot,
    }
}

#[test]
fn the_server_is_bot_flag_authorizes_an_app_head() {
    // `gh pr view --json author` reports `app/github-actions` for a release PR
    // with `is_bot: true`; the sweep authorizes it, so the update must too.
    assert_eq!(
        author_decision("alice", &author("app/github-actions", true)),
        EligibilityOutcome::Eligible
    );
}

#[test]
fn an_app_head_without_the_flag_stays_fail_closed() {
    // No flag and no documented name: the login proves nothing about the
    // author, so the update stays refused rather than guessing.
    assert_eq!(
        author_decision("alice", &author("app/github-actions", false)),
        EligibilityOutcome::Blocked("unauthorized")
    );
}

#[test]
fn documented_bot_names_authorize_without_the_flag() {
    for login in ["dependabot[bot]", "app/dependabot", "renovate[bot]"] {
        assert_eq!(
            author_decision("alice", &author(login, false)),
            EligibilityOutcome::Eligible,
            "{login} is a documented bot name"
        );
    }
}

#[test]
fn the_authenticated_user_owns_its_own_head() {
    assert_eq!(
        author_decision("alice", &author("alice", false)),
        EligibilityOutcome::Eligible
    );
    // A padded payload is the same login, never a different author.
    assert_eq!(
        author_decision("alice", &author("  alice  ", false)),
        EligibilityOutcome::Eligible
    );
}

#[test]
fn another_person_head_is_unauthorized() {
    for login in ["octocat", "dependabot-helper", "app/"] {
        assert_eq!(
            author_decision("alice", &author(login, false)),
            EligibilityOutcome::Blocked("unauthorized"),
            "{login} must not be authorized"
        );
    }
}

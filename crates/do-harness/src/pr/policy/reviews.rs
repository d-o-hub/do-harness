//! Compare approval requirements without granting authority to local reviewer names.

use super::model::{PolicyFinding, PrMergePolicy, RulesetDetail};

pub(super) fn check_pull_request(
    policy: &PrMergePolicy,
    detail: &RulesetDetail,
    findings: &mut Vec<PolicyFinding>,
) {
    let rule = detail.rules.iter().find(|r| r.rule_type == "pull_request");
    let Some(rule) = rule else {
        findings.push(PolicyFinding {
            rule_id: Some(policy.ruleset_id),
            rule_type: "pull_request".to_owned(),
            field: "rule".to_owned(),
            expected: "pull_request rule present".to_owned(),
            actual: "rule missing".to_owned(),
            remediation: "Add pull_request rule to ruleset".to_owned(),
        });
        return;
    };

    let params = rule.parameters.as_ref();
    let thread_res = params
        .and_then(|p| p.get("required_review_thread_resolution"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    if thread_res != policy.pull_request.required_review_thread_resolution {
        findings.push(PolicyFinding {
            rule_id: Some(policy.ruleset_id),
            rule_type: "pull_request".to_owned(),
            field: "required_review_thread_resolution".to_owned(),
            expected: policy
                .pull_request
                .required_review_thread_resolution
                .to_string(),
            actual: thread_res.to_string(),
            remediation: "Enable required_review_thread_resolution in ruleset".to_owned(),
        });
    }

    let review = &policy.pull_request;
    if !review.required_reviewers.is_empty() {
        findings.push(PolicyFinding {
            rule_id: Some(policy.ruleset_id),
            rule_type: "pull_request".to_owned(),
            field: "required_reviewers".to_owned(),
            expected: review.required_reviewers.join(", "),
            actual: "local names cannot establish GitHub reviewer authority".to_owned(),
            remediation:
                "Configure required reviewers on GitHub and remove unsupported local names"
                    .to_owned(),
        });
    }
    for (field, expected) in [
        (
            "require_code_owner_review",
            review.require_code_owner_review,
        ),
        (
            "require_last_push_approval",
            review.require_last_push_approval,
        ),
        (
            "require_extra_approval_for_unattributed_changes",
            review.require_extra_approval_for_unattributed_changes,
        ),
        (
            "dismiss_stale_reviews_on_push",
            review.dismiss_stale_reviews_on_push,
        ),
    ] {
        let actual = params
            .and_then(|p| p.get(field))
            .and_then(serde_json::Value::as_bool);
        if actual.unwrap_or(false) != expected {
            findings.push(PolicyFinding {
                rule_id: Some(policy.ruleset_id),
                rule_type: "pull_request".to_owned(),
                field: field.to_owned(),
                expected: expected.to_string(),
                actual: actual.map_or_else(|| "unavailable".to_owned(), |v| v.to_string()),
                remediation: format!("Require {field} in both the overlay and GitHub ruleset"),
            });
        }
    }

    let approvals = params
        .and_then(|p| p.get("required_approving_review_count"))
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());
    if approvals != Some(policy.pull_request.required_approving_review_count) {
        findings.push(PolicyFinding {
            rule_id: Some(policy.ruleset_id),
            rule_type: "pull_request".to_owned(),
            field: "required_approving_review_count".to_owned(),
            expected: policy
                .pull_request
                .required_approving_review_count
                .to_string(),
            actual: approvals.map_or_else(|| "missing or invalid".to_owned(), |n| n.to_string()),
            remediation:
                "Align both approval counts at the stricter minimum after independent review"
                    .to_owned(),
        });
    }
}

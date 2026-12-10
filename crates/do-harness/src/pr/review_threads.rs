//! Review-thread reads for `pr ready`, with cursor pagination.
//!
//! Split out of `gh.rs` (move-only) to keep that module under the LOC ceiling.

use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use super::CommentAuthor;

/// A review thread returned by `GraphQL` query.
#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct ReviewThread {
    pub id: String,
    #[serde(rename = "isResolved", default)]
    pub is_resolved: bool,
    #[serde(rename = "isOutdated", default)]
    pub is_outdated: bool,
    pub path: Option<String>,
    pub line: Option<u64>,
    #[serde(default)]
    pub comments: ReviewThreadComments,
}

/// Wrapper for comments in a review thread.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ReviewThreadComments {
    #[serde(default)]
    pub nodes: Vec<ReviewThreadComment>,
    /// Present because a thread can hold more than one page of replies; a
    /// missing block reads as "no further pages", never as "complete".
    #[serde(rename = "pageInfo", default)]
    pub page_info: Option<GqlPageInfo>,
}

/// A single comment in a review thread.
#[derive(Debug, Clone, Deserialize)]
pub struct ReviewThreadComment {
    pub id: Option<String>,
    pub author: Option<CommentAuthor>,
    #[serde(default)]
    pub body: String,
    #[serde(rename = "createdAt", default)]
    pub created_at: Option<String>,
    pub url: Option<String>,
}

/// One `GraphQL` envelope: the caller names the payload shape it expects.
#[derive(Deserialize)]
struct GqlResponse<T> {
    data: Option<T>,
    #[serde(default)]
    errors: Vec<GqlError>,
}

#[derive(Deserialize)]
struct GqlError {
    message: String,
}

/// The repository payload of the thread-page query.
#[derive(Deserialize)]
struct GqlRepoData {
    repository: Option<GqlRepo>,
}

#[derive(Deserialize)]
struct GqlRepo {
    #[serde(rename = "pullRequest")]
    pull_request: Option<GqlPr>,
}

#[derive(Deserialize)]
struct GqlPr {
    #[serde(rename = "reviewThreads")]
    review_threads: Option<GqlThreads>,
}

#[derive(Deserialize)]
struct GqlThreads {
    #[serde(default)]
    nodes: Vec<ReviewThread>,
    #[serde(rename = "pageInfo")]
    page_info: Option<GqlPageInfo>,
}

#[derive(Deserialize, Debug, Clone)]
pub(crate) struct GqlPageInfo {
    #[serde(rename = "hasNextPage", default)]
    has_next_page: bool,
    #[serde(rename = "endCursor")]
    end_cursor: Option<String>,
}

/// Pages of replies fetched for a single thread, counted separately from the
/// thread pages so one pathological thread cannot consume the whole budget.
const MAX_REPLY_PAGES: usize = 100;

/// Identity of a reply for deduplication: its node id when `GitHub` sent one,
/// otherwise the (created-at, body) pair that survives a page boundary.
fn reply_key(comment: &ReviewThreadComment) -> String {
    comment.id.clone().unwrap_or_else(|| {
        format!(
            "{}:{}",
            comment.created_at.as_deref().unwrap_or_default(),
            comment.body
        )
    })
}

/// Appends `extra` to `comments`, keeping the first occurrence of each reply.
///
/// Pages overlap only if the API misbehaves, but the ledger counts replies, so
/// a duplicate would both double-count and change the digest.
fn extend_unique(comments: &mut Vec<ReviewThreadComment>, extra: Vec<ReviewThreadComment>) {
    let mut seen: std::collections::HashSet<String> = comments.iter().map(reply_key).collect();
    for comment in extra {
        if seen.insert(reply_key(&comment)) {
            comments.push(comment);
        }
    }
}

/// The reply page of one thread, by node id.
#[derive(Deserialize)]
struct ReplyPageData {
    node: Option<ReplyPageNode>,
}

#[derive(Deserialize)]
struct ReplyPageNode {
    comments: Option<GqlComments>,
}

/// One page of a thread's comments.
#[derive(Deserialize)]
struct GqlComments {
    #[serde(default)]
    nodes: Vec<ReviewThreadComment>,
    #[serde(rename = "pageInfo")]
    page_info: Option<GqlPageInfo>,
}

/// Completes one thread's replies in place.
///
/// The outer query asks for `comments(first: 100)` with no nested page info, so
/// a thread's 101st reply was neither in the ledger nor in the conversation
/// digest bound into the readiness receipt: changing that reply alone was
/// invisible (#732). Every page is fetched here, and any failure is an error -
/// a partial reply list must never reach the ledger, because a digest computed
/// over it would look complete.
fn complete_replies(root: &Path, thread: &mut ReviewThread) -> Result<()> {
    let mut cursor = match thread.comments.page_info.as_ref() {
        Some(page_info) if page_info.has_next_page => match page_info.end_cursor.clone() {
            Some(cursor) if !cursor.trim().is_empty() => cursor,
            _ => bail!(
                "review thread '{}' reports another reply page without a usable cursor",
                thread.id
            ),
        },
        _ => return Ok(()),
    };

    for _ in 0..MAX_REPLY_PAGES {
        let query = r"query($thread: ID!, $after: String) {
            node(id: $thread) {
                ... on PullRequestReviewThread {
                    comments(first: 100, after: $after) {
                        pageInfo { hasNextPage endCursor }
                        nodes { id author { login } body createdAt url }
                    }
                }
            }
        }";
        let thread_arg = format!("thread={}", thread.id);
        let after_arg = format!("after={cursor}");
        let query_arg = format!("query={query}");
        let args = [
            "api",
            "graphql",
            "-F",
            &thread_arg,
            "-F",
            &after_arg,
            "-F",
            &query_arg,
        ];
        let output = crate::gh::output(root, &args, "api graphql reviewThreadComments")?;
        let res: GqlResponse<ReplyPageData> = serde_json::from_slice(&output.stdout)
            .context("unexpected reviewThreadComments JSON")?;
        if let Some(error) = res.errors.first() {
            bail!(
                "gh api graphql reviewThreadComments returned an error: {}",
                error.message
            );
        }
        let page = res
            .data
            .and_then(|data| data.node)
            .and_then(|node| node.comments)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "gh api graphql reviewThreadComments returned no data for thread '{}'",
                    thread.id
                )
            })?;

        extend_unique(&mut thread.comments.nodes, page.nodes);
        let page_info = page.page_info.unwrap_or(GqlPageInfo {
            has_next_page: false,
            end_cursor: None,
        });
        if !page_info.has_next_page {
            thread.comments.page_info = Some(page_info);
            return Ok(());
        }
        match page_info.end_cursor {
            Some(next) if !next.trim().is_empty() => {
                if next == cursor {
                    bail!(
                        "review thread '{}' reports another reply page but its cursor did not advance ({next})",
                        thread.id
                    );
                }
                cursor = next;
            }
            _ => bail!(
                "review thread '{}' reports another reply page without a usable advancing cursor",
                thread.id
            ),
        }
    }
    bail!(
        "exceeded maximum review reply pagination limit ({MAX_REPLY_PAGES} pages) for thread '{}'",
        thread.id
    )
}

/// Reads review threads for a PR via `GraphQL`.
///
/// # Errors
///
/// Returns an error when `gh api` fails.
pub fn review_threads(root: &Path, number: u64) -> Result<Vec<ReviewThread>> {
    const MAX_PAGES: usize = 100;
    let query = r#"query($number: Int!, $after: String) {
        repository(owner: "{owner}", name: "{repo}") {
            pullRequest(number: $number) {
                reviewThreads(first: 100, after: $after) {
                    pageInfo { hasNextPage endCursor }
                    nodes {
                        id isResolved isOutdated path line
                        comments(first: 100) {
                            pageInfo { hasNextPage endCursor }
                            nodes { id author { login } body createdAt url }
                        }
                    }
                }
            }
        }
    }"#;

    let mut all_threads = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();
    let mut cursor: Option<String> = None;
    let mut page_count = 0;

    loop {
        page_count += 1;
        if page_count > MAX_PAGES {
            bail!("exceeded maximum review thread pagination limit ({MAX_PAGES} pages)");
        }

        let number_arg = format!("number={number}");
        let query_arg = format!("query={query}");
        let mut args = vec!["api", "graphql", "-F", &number_arg];
        let after_arg;
        if let Some(ref c) = cursor {
            after_arg = format!("after={c}");
            args.push("-F");
            args.push(&after_arg);
        }
        args.push("-F");
        args.push(&query_arg);

        let output = crate::gh::output(root, &args, "api graphql reviewThreads")?;
        let res: GqlResponse<GqlRepoData> =
            serde_json::from_slice(&output.stdout).context("unexpected reviewThreads JSON")?;

        if let Some(error) = res.errors.first() {
            bail!(
                "gh api graphql reviewThreads returned an error: {}",
                error.message
            );
        }

        let threads_data = res
            .data
            .and_then(|d| d.repository)
            .and_then(|r| r.pull_request)
            .and_then(|p| p.review_threads)
            .ok_or_else(|| anyhow::anyhow!("gh api graphql reviewThreads returned no data"))?;

        for mut thread in threads_data.nodes {
            if seen_ids.insert(thread.id.clone()) {
                complete_replies(root, &mut thread)?;
                all_threads.push(thread);
            }
        }

        let page_info = threads_data.page_info.unwrap_or(GqlPageInfo {
            has_next_page: false,
            end_cursor: None,
        });

        if !page_info.has_next_page {
            break;
        }

        match page_info.end_cursor {
            Some(next_cursor) if !next_cursor.trim().is_empty() => {
                if cursor.as_deref() == Some(next_cursor.as_str()) {
                    bail!("hasNextPage is true but cursor did not advance ({next_cursor})");
                }
                cursor = Some(next_cursor);
            }
            _ => bail!("hasNextPage is true but no usable advancing cursor was provided"),
        }
    }

    Ok(all_threads)
}

//! The 'Try an accounting task' demo repositories and their generated
//! verification date line in `README.md`.
//!
//! `readme-check demos` reads each linked demo repository under
//! `## Try an accounting task` from the GitHub REST API, verifies it is
//! public and unarchived, finds the newest default-branch commit date in
//! Sydney time, and rewrites the block between `START` and `END`. Any failure
//! leaves `README.md` untouched.

use crate::net::{Outcome, Transport, fetch};
use crate::readme;
use crate::releases::{OWNER, parse_date, safe_name, split_markers, sydney_days};
use serde_json::Value;
use std::collections::HashSet;

pub const START: &str = "<!-- demo-verified:start -->";
pub const END: &str = "<!-- demo-verified:end -->";
const TASK_HEADING: &str = "## Try an accounting task";
const OWN_REPO_PREFIX: &str = "https://github.com/ryanduguid/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchIssue {
    pub transient: bool,
    pub message: String,
}

/// Formats the generated verification summary line inside `START..END`.
pub fn line(count: usize, date: &str) -> String {
    let noun = if count == 1 {
        "repository"
    } else {
        "repositories"
    };
    format!(
        "Demo repositories verified against live default branches ({count} {noun}, latest commit {date})."
    )
}

/// Extracts the section slice starting at `## Try an accounting task` through
/// the line before the next `## ` heading.
fn task_section(markdown: &str) -> Result<&str, String> {
    let mut at = 0;
    let mut start = None;
    for raw in markdown.split_inclusive('\n') {
        let trimmed = raw.trim_end_matches(['\r', '\n']);
        if let Some(begin) = start {
            if trimmed.starts_with("## ") || trimmed == "##" {
                return Ok(&markdown[begin..at]);
            }
        } else if trimmed == TASK_HEADING {
            start = Some(at);
        }
        at += raw.len();
    }
    start
        .map(|begin| &markdown[begin..])
        .ok_or_else(|| format!("demo verification: README.md has no '{TASK_HEADING}' section"))
}

fn is_forks_link(target: &str) -> bool {
    let base = target.split('#').next().unwrap_or(target);
    base == "FORKS.md" || base.ends_with("/FORKS.md")
}

/// Lists the demo repository names linked from the `FORKS.md` demo line inside
/// `## Try an accounting task` in `README.md`.
pub fn linked_repos(markdown: &str) -> Result<Vec<String>, String> {
    let shown = readme::visible(markdown);
    let section = task_section(&shown)?;
    let demo_lines: Vec<&str> = section
        .lines()
        .filter(|l| readme::links(l).iter().any(|target| is_forks_link(target)))
        .collect();
    let [demo_line] = demo_lines.as_slice() else {
        return Err(
            "demo verification: 'Try an accounting task' must hold one demo line linking FORKS.md"
                .into(),
        );
    };
    collect_repo_names(demo_line)
}

fn collect_repo_names(demo_line: &str) -> Result<Vec<String>, String> {
    let mut repos = Vec::new();
    let mut seen = HashSet::new();
    for target in readme::links(demo_line) {
        let Some(rest) = target.strip_prefix(OWN_REPO_PREFIX) else {
            continue;
        };
        let repo = rest.split(['/', '#']).next().unwrap_or_default();
        if repo == OWNER {
            continue;
        }
        if repo.is_empty() || !repo.chars().all(safe_name) {
            return Err(format!("demo verification: unexpected repository '{repo}'"));
        }
        if !seen.insert(repo.to_owned()) {
            return Err(format!("demo verification: duplicate repository '{repo}'"));
        }
        repos.push(repo.to_owned());
    }
    if repos.is_empty() {
        return Err("demo verification: demo line lists no ryanduguid demo repositories".into());
    }
    Ok(repos)
}

fn parse_line(text: &str) -> Option<(usize, &str)> {
    let rest = text.strip_prefix("Demo repositories verified against live default branches (")?;
    let (count_part, date_part) = rest.split_once(", latest commit ")?;
    let date = date_part.strip_suffix(").")?;
    let (num, noun) = count_part.split_once(' ')?;
    let count: usize = num.parse().ok()?;
    let expected = if count == 1 {
        "repository"
    } else {
        "repositories"
    };
    (noun == expected && parse_date(date).is_some()).then_some((count, date))
}

/// Checks the committed block structure, linked demo count and valid date
/// inside `## Try an accounting task`.
pub fn check_block(markdown: &str) -> Result<(usize, String), String> {
    let repos = linked_repos(markdown)?;
    let section = task_section(markdown)?;
    let missing =
        format!("demo verification: '{TASK_HEADING}' must hold {START} and {END} once each");
    split_markers(markdown, START, END, &missing)?;
    let (_, inner, _) = split_markers(section, START, END, &missing)?;
    let lines: Vec<&str> = inner
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let [only] = lines.as_slice() else {
        return Err("demo verification: block must contain exactly one line".into());
    };
    let (count, date) =
        parse_line(only).ok_or_else(|| format!("demo verification: unexpected line '{only}'"))?;
    if count != repos.len() {
        return Err(format!(
            "demo verification: README.md lists {} repositories, block says {count}",
            repos.len()
        ));
    }
    Ok((count, date.to_owned()))
}

fn fetch_json(transport: &mut dyn Transport, url: &str) -> Result<Value, FetchIssue> {
    let fail = |transient: bool, why: String| FetchIssue {
        transient,
        message: format!("Demo repository check: {url}: {why}"),
    };
    match fetch(transport, url) {
        Outcome::Ok(body) => serde_json::from_str(&body).map_err(|e| fail(false, e.to_string())),
        Outcome::Transient(why) => Err(fail(true, why)),
        Outcome::Dead(why) | Outcome::Refused(why) => Err(fail(false, why)),
    }
}

fn repo_commit_date(
    repo: &str,
    transport: &mut dyn Transport,
) -> Result<(i64, String), FetchIssue> {
    let err = |message: String| FetchIssue {
        transient: false,
        message,
    };
    let meta = fetch_json(
        transport,
        &format!("https://api.github.com/repos/{OWNER}/{repo}"),
    )?;
    let (Some(private), Some(archived)) = (meta["private"].as_bool(), meta["archived"].as_bool())
    else {
        return Err(err(format!(
            "demo verification: {repo}: metadata missing private or archived"
        )));
    };
    if private || archived {
        return Err(err(format!(
            "demo verification: {repo} is private or archived"
        )));
    }
    let branch = meta["default_branch"]
        .as_str()
        .filter(|b| !b.is_empty() && !b.chars().any(char::is_whitespace) && !b.contains(['?', '#']))
        .ok_or_else(|| {
            err(format!(
                "demo verification: {repo}: missing or invalid default_branch"
            ))
        })?;
    let commit = fetch_json(
        transport,
        &format!("https://api.github.com/repos/{OWNER}/{repo}/commits/{branch}"),
    )?;
    let iso = commit["commit"]["committer"]["date"]
        .as_str()
        .ok_or_else(|| {
            err(format!(
                "demo verification: {repo}: commit missing committer date"
            ))
        })?;
    sydney_days(iso).ok_or_else(|| {
        err(format!(
            "demo verification: {repo}: unexpected commit date '{iso}'"
        ))
    })
}

/// Verifies every demo repository via GitHub REST API and returns
/// `(count, latest_sydney_date)`.
pub fn latest(
    repos: &[String],
    transport: &mut dyn Transport,
) -> Result<(usize, String), FetchIssue> {
    let Some((first, rest)) = repos.split_first() else {
        return Err(FetchIssue {
            transient: false,
            message: "demo verification: no demo repositories to check".into(),
        });
    };
    let mut best = repo_commit_date(first, transport)?;
    for repo in rest {
        let candidate = repo_commit_date(repo, transport)?;
        if candidate.0 > best.0 {
            best = candidate;
        }
    }
    Ok((repos.len(), best.1))
}

/// Updates the `START..END` block in `markdown` from live GitHub API data.
pub fn update(markdown: &str, transport: &mut dyn Transport) -> Result<String, String> {
    let repos = linked_repos(markdown)?;
    let section = task_section(markdown)?;
    let missing =
        format!("demo verification: '{TASK_HEADING}' must hold {START} and {END} once each");
    split_markers(section, START, END, &missing)?;
    let (before, _, after) = split_markers(markdown, START, END, &missing)?;
    let (count, date) = latest(&repos, transport).map_err(|e| e.message)?;
    let updated = format!("{before}{START}\n\n{}\n\n{END}{after}", line(count, &date));
    check_block(&updated)?;
    Ok(updated)
}

/// Checks `markdown`'s committed block against live GitHub API state.
pub fn check(markdown: &str, transport: &mut dyn Transport) -> Result<(usize, String), FetchIssue> {
    let err = |message: String| FetchIssue {
        transient: false,
        message,
    };
    let (count, committed_date) = check_block(markdown).map_err(err)?;
    let repos = linked_repos(markdown).map_err(err)?;
    let (live_count, live_date) = latest(&repos, transport)?;
    if (count, committed_date.as_str()) != (live_count, live_date.as_str()) {
        return Err(err(format!(
            "Demo verification: README.md says '{count}' and '{committed_date}'; live repositories have '{live_count}' and '{live_date}'"
        )));
    }
    Ok((live_count, live_date))
}

#[cfg(test)]
mod tests {
    use super::{END, START, check, check_block, latest, line, linked_repos, update};
    use crate::net::fake::{Fake, status};

    const API: &str = "https://api.github.com/repos/ryanduguid/";

    fn sample_readme(demos: &str, inner: &str) -> String {
        format!(
            "# Me\n\n## Try an accounting task\n\n- Task.\n\n{demos}\n\n{START}\n\n{inner}\n\n{END}\n\n## Next\n"
        )
    }

    fn two_demos() -> &'static str {
        "Demos: [a](https://github.com/ryanduguid/demo-a), [b](https://github.com/ryanduguid/demo-b); see [forks](FORKS.md)."
    }

    fn mock_repo(net: Fake, name: &str, date: &str) -> Fake {
        net.ok(
            &format!("{API}{name}"),
            r#"{"private": false, "archived": false, "default_branch": "main"}"#,
        )
        .ok(
            &format!("{API}{name}/commits/main"),
            &format!(r#"{{"commit": {{"committer": {{"date": "{date}"}}}}}}"#),
        )
    }

    #[test]
    fn update_and_check_verify_multiple_repos_and_pick_newest_sydney_date() {
        let mut net = mock_repo(Fake::default(), "demo-a", "2026-11-28T01:00:00Z");
        net = mock_repo(net, "demo-b", "2026-11-29T20:00:00Z");
        let doc = sample_readme(two_demos(), "old");
        let updated = update(&doc, &mut net).unwrap();
        let expected = line(2, "30 November 2026");
        assert!(updated.contains(&expected));
        assert_eq!(
            check(&updated, &mut net),
            Ok((2, "30 November 2026".into()))
        );
        assert_eq!(update(&updated, &mut net).unwrap(), updated);
    }

    #[test]
    fn single_repo_uses_singular_noun() {
        let one = "Demo: [a](https://github.com/ryanduguid/demo-a), [self](https://github.com/ryanduguid/ryanduguid/blob/main/FORKS.md), [ext](https://example.test/x).";
        let mut net = mock_repo(Fake::default(), "demo-a", "2026-11-30T03:00:00Z");
        let doc = sample_readme(one, "old");
        let updated = update(&doc, &mut net).unwrap();
        assert!(updated.contains("1 repository, latest commit 30 November 2026"));
        assert_eq!(check_block(&updated), Ok((1, "30 November 2026".into())));
    }

    #[test]
    fn missing_sections_and_bad_demo_lines_fail() {
        for bad in [
            "# Me\n",
            "## Try an accounting task\n\nNo demo line.\n",
            "## Try an accounting task\n\n[a](FORKS.md)\n[b](FORKS.md)\n",
            "## Try an accounting task\n\nSee [forks](FORKS.md).\n",
            "## Try an accounting task\n\n[bad](https://github.com/ryanduguid/bad!repo) [forks](FORKS.md)\n",
            "## Try an accounting task\n\n[a](https://github.com/ryanduguid/a) [b](https://github.com/ryanduguid/a#top) [forks](FORKS.md)\n",
        ] {
            assert!(linked_repos(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn malformed_or_misplaced_blocks_fail() {
        assert!(
            check_block(&format!(
                "# Me\n\n## Try an accounting task\n\n{}\n",
                two_demos()
            ))
            .is_err()
        );
        let outside = format!(
            "# Me\n\n{START}\n\n{}\n\n{END}\n\n## Try an accounting task\n\n{}\n",
            line(2, "30 November 2026"),
            two_demos()
        );
        assert!(check_block(&outside).is_err());
        for inner in [
            "",
            "wrong text",
            &line(1, "30 November 2026"),
            "Demo repositories verified against live default branches (2 repository, latest commit 30 November 2026).",
            "Demo repositories verified against live default branches (1 repositories, latest commit 30 November 2026).",
        ] {
            assert!(
                check_block(&sample_readme(two_demos(), inner)).is_err(),
                "{inner}"
            );
        }
    }

    #[test]
    fn check_rejects_drift_and_api_errors() {
        let doc = sample_readme(two_demos(), &line(2, "30 November 2026"));
        let mut moved = mock_repo(Fake::default(), "demo-a", "2026-11-30T03:00:00Z");
        moved = mock_repo(moved, "demo-b", "2026-12-01T03:00:00Z");
        let issue = check(&doc, &mut moved).unwrap_err();
        assert!(!issue.transient && issue.message.contains("live repositories have"));

        let mut transient = mock_repo(Fake::default(), "demo-a", "2026-11-30T03:00:00Z")
            .script(&format!("{API}demo-b"), vec![status(503, "")]);
        assert!(check(&doc, &mut transient).unwrap_err().transient);

        let mut dead = mock_repo(Fake::default(), "demo-a", "2026-11-30T03:00:00Z")
            .script(&format!("{API}demo-b"), vec![status(404, "")]);
        assert!(!check(&doc, &mut dead).unwrap_err().transient);

        let mut refused = mock_repo(Fake::default(), "demo-a", "2026-11-30T03:00:00Z")
            .script(&format!("{API}demo-b"), vec![status(999, "")]);
        assert!(!check(&doc, &mut refused).unwrap_err().transient);

        assert!(latest(&[], &mut Fake::default()).is_err());
        assert!(check("# Me\n", &mut Fake::default()).is_err());
    }

    #[test]
    fn invalid_repo_or_commit_metadata_fails() {
        let doc = sample_readme(two_demos(), &line(2, "30 November 2026"));
        let commit_ok = r#"{"commit":{"committer":{"date":"2026-11-30T03:00:00Z"}}}"#;
        let meta_ok = r#"{"private":false,"archived":false,"default_branch":"main"}"#;
        let bad_cases = [
            ("not json", commit_ok),
            (r#"{"private":false,"default_branch":"main"}"#, commit_ok),
            (
                r#"{"private":true,"archived":false,"default_branch":"main"}"#,
                commit_ok,
            ),
            (
                r#"{"private":false,"archived":true,"default_branch":"main"}"#,
                commit_ok,
            ),
            (
                r#"{"private":false,"archived":false,"default_branch":"main?x=1"}"#,
                commit_ok,
            ),
            (meta_ok, r#"{"commit":{}}"#),
            (meta_ok, r#"{"commit":{"committer":{"date":"invalid"}}}"#),
        ];
        for (repo_json, commit_json) in bad_cases {
            let mut net = mock_repo(Fake::default(), "demo-a", "2026-11-30T03:00:00Z")
                .ok(&format!("{API}demo-b"), repo_json)
                .ok(&format!("{API}demo-b/commits/main"), commit_json);
            assert!(
                check(&doc, &mut net).is_err(),
                "{repo_json} | {commit_json}"
            );
        }
    }
}

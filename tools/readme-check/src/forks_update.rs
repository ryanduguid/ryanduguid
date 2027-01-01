//! Rebuilds `FORKS.md` from the GitHub REST API: its counts and date, its fork
//! and open pull request tables and its list of pull requests merged or closed
//! since 13 September 2026.
//!
//! `readme-check forks` keeps what GitHub cannot supply: all other text, the
//! row of a fork that stays without an open pull request, each label in the
//! closed list, an entry there with a note beside its date and an entry the
//! search no longer returns. Any failure, including a search that does not add
//! up, leaves the file untouched. The date moves only with another change.

use crate::forks::{
    ACTIVE_HEADING, API_REPOS_PREFIX, Document, FetchIssue, GITHUB_PREFIX, INACTIVE_HEADING, LABEL,
    LiveState, OWN_REPO_PREFIX, UPSTREAM_HEADING, fetch_json, is_pr_url, listed_pr, live_state,
    parse_document, pull_request, search, search_page, section, sources,
};
use crate::forks_totals::{Totals, words};
use crate::net::Transport;
use crate::releases::{OWNER, parse_date, sydney_date};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

const CLOSED_HEADING: &str = "## Recent contributions no longer open";

/// Stated as 2 counts, because its pull requests are too many to list.
const COUNTED: &str = "openaccountants/openaccountants";

const CLOSED_QUERY: &str = "is%3Apr+is%3Aclosed+author%3Aryanduguid+-user%3Aryanduguid+-user%3AyungSNAT+is%3Apublic+closed%3A%3E%3D2026-09-13+-repo%3Aopenaccountants%2Fopenaccountants";
const MERGED_QUERY: &str = "is%3Apr+is%3Amerged+author%3Aryanduguid+merged%3A%3E%3D2026-09-13";
const UNMERGED_QUERY: &str =
    "is%3Apr+is%3Aunmerged+is%3Aclosed+author%3Aryanduguid+closed%3A%3E%3D2026-09-13";

/// A pull request no longer open.
struct Closed {
    repo: String,
    number: u64,
    date: String,
    /// Its entry in the closed list, such as '[#1](url) merged 1 January 2027'.
    text: String,
    closed_at: String,
}

/// Closed pull requests by lower-case URL.
type ClosedPrs = BTreeMap<String, Closed>;

/// Repository name to its display label and numbered entries.
type History = BTreeMap<String, (String, BTreeMap<u64, String>)>;

/// `markdown` rebuilt from the API, dated `today` if anything else changed.
pub fn update(
    markdown: &str,
    today: &str,
    transport: &mut dyn Transport,
) -> Result<String, String> {
    let doc = parse_document(markdown)?;
    let old = sentences(&doc.totals).ok_or("FORKS.md: a summary count is missing")?;
    if let Some(lost) = old.iter().find(|s| markdown.matches(*s).count() != 1) {
        return Err(format!("FORKS.md must say '{lost}' once"));
    }
    let date = markdown
        .split_once(&old[0])
        .and_then(|(_, rest)| rest.split('.').next())
        .filter(|date| parse_date(date).is_some())
        .ok_or("FORKS.md: the summary has no date")?;

    let live = live_state(transport).map_err(|e| e.message)?;
    let closed = closed_prs(&doc, &live, transport).map_err(|e| e.message)?;
    let expected = expected(&live);
    let new_sentences = sentences(&expected.totals).unwrap_or_default();

    let mut new = markdown.to_owned();
    for (from, to) in old.iter().zip(&new_sentences) {
        new = new.replacen(from, to, 1);
    }
    let active = active_rows(&live, transport).map_err(|e| e.message)?;
    new = replace_lines(&new, ACTIVE_HEADING, "--- |\n", '|', |_| Ok(active))?;
    let direct = direct_rows(&live);
    new = replace_lines(&new, UPSTREAM_HEADING, "--- |\n", '|', |_| Ok(direct))?;
    new = replace_lines(&new, INACTIVE_HEADING, "--- |\n", '|', |rows| {
        idle_rows(rows, &expected.inactive_forks, &closed, transport).map_err(|e| e.message)
    })?;
    let counted = counted_line(transport).map_err(|e| e.message)?;
    new = replace_lines(&new, CLOSED_HEADING, ":\n\n", '-', |lines| {
        closed_lines(lines, &closed, &live, counted, transport)
    })?;
    if new == markdown {
        return Ok(new);
    }
    let summary = &new_sentences[0];
    new = new.replacen(&format!("{summary}{date}"), &format!("{summary}{today}"), 1);
    if parse_document(&new)? != expected {
        return Err("FORKS.md: the rebuilt file does not read back as GitHub's state".into());
    }
    Ok(new)
}

/// What the rebuilt file must parse to.
fn expected(live: &LiveState) -> Document {
    let inactive_forks: BTreeSet<String> = live
        .forks
        .iter()
        .filter(|fork| !live.active_forks.contains_key(*fork))
        .cloned()
        .collect();
    let active_prs = live.active_forks.values().map(BTreeSet::len).sum();
    let upstream_prs = live.upstream_branch_prs.len();
    Document {
        active_forks: live.active_forks.clone(),
        upstream_branch_prs: live.upstream_branch_prs.clone(),
        totals: Totals {
            public_forks: Some(live.forks.len()),
            open_prs: Some(active_prs + upstream_prs),
            active_forks: Some(live.active_forks.len()),
            active_prs: Some(active_prs),
            active_other_forks: Some(inactive_forks.len()),
            upstream_prs: Some(upstream_prs),
            inactive_forks: Some(inactive_forks.len()),
        },
        inactive_forks,
    }
}

/// The 4 sentences that state `totals`, the first up to its date.
fn sentences(totals: &Totals) -> Option<[String; 4]> {
    let count = |n: usize, noun: &str| format!("{n} {noun}{}", if n == 1 { "" } else { "s" });
    let active = totals.active_forks?;
    let mut held = words(active);
    held[..1].make_ascii_uppercase();
    let (direct, idle) = (totals.upstream_prs?, totals.inactive_forks?);
    let branches = if direct == 1 { "a branch" } else { "branches" };
    let (these, them) = if idle == 1 {
        ("this", "it")
    } else {
        ("these", "them")
    };
    Some([
        format!(
            "This account had {} and {} on ",
            count(totals.public_forks?, "public contribution fork"),
            count(totals.open_prs?, "open upstream pull request")
        ),
        format!(
            "{held} {} held {}. The [other {}](#forks-with-no-open-contribution) had none.",
            if active == 1 { "fork" } else { "forks" },
            count(totals.active_prs?, "open upstream pull request"),
            count(totals.active_other_forks?, "fork")
        ),
        format!(
            "The other {} came from {branches} in the upstream repository.",
            count(direct, "open pull request")
        ),
        format!(
            "Review {these} {} under the [retention rule](#retention-rule) before deciding whether to keep {them}.",
            count(idle, "fork")
        ),
    ])
}

/// `markdown` with the run of lines starting with `first` that follows `after`
/// in the section under `heading` replaced by `build` of those lines.
fn replace_lines(
    markdown: &str,
    heading: &str,
    after: &str,
    first: char,
    build: impl FnOnce(&str) -> Result<String, String>,
) -> Result<String, String> {
    let body = section(markdown, heading)?;
    let (before, rest) = body
        .split_once(after)
        .ok_or_else(|| format!("FORKS.md: nothing to rebuild under '{heading}'"))?;
    let end = rest
        .split_inclusive('\n')
        .take_while(|line| line.starts_with(first))
        .map(str::len)
        .sum();
    let (old, kept) = rest.split_at(end);
    if first == '-'
        && (old.is_empty()
            || kept.starts_with([' ', '\t'])
            || kept.lines().any(|line| line.trim_start().starts_with('-')))
    {
        return Err(format!("FORKS.md: broken list in '{heading}'"));
    }
    let new = format!("{before}{after}{}{kept}", build(old)?);
    Ok(markdown.replacen(body, &new, 1))
}

fn repo_and_number(url: &str) -> Option<(&str, u64)> {
    let (repo, number) = url.strip_prefix(GITHUB_PREFIX)?.split_once("/pull/")?;
    Some((repo, number.parse().ok()?))
}

/// Links to `urls`, newest first.
fn pr_links<'a>(urls: impl Iterator<Item = &'a String>) -> String {
    let mut prs: Vec<_> = urls
        .filter_map(|url| Some((repo_and_number(url)?.1, url)))
        .collect();
    prs.sort_by_key(|pr| Reverse(*pr));
    let links: Vec<String> = prs
        .iter()
        .map(|(n, url)| format!("[#{n}]({url})"))
        .collect();
    links.join("; ")
}

/// A fork's first 2 cells, and the repository it was forked from.
fn fork_cells(fork: &str, transport: &mut dyn Transport) -> Result<(String, String), FetchIssue> {
    let url = format!("{API_REPOS_PREFIX}{OWNER}/{fork}");
    let json = fetch_json(transport, &url)?;
    let parent = json["parent"]["full_name"]
        .as_str()
        .ok_or_else(|| format!("{LABEL}: {url}: missing parent.full_name"))?;
    let cells =
        format!("| [{fork}]({OWN_REPO_PREFIX}{fork}) | [{parent}]({GITHUB_PREFIX}{parent}) |");
    Ok((cells, parent.to_owned()))
}

fn active_rows(live: &LiveState, transport: &mut dyn Transport) -> Result<String, FetchIssue> {
    let mut rows = String::new();
    for (fork, prs) in &live.active_forks {
        // The fork list and the search are separate reads, so they can disagree.
        if !live.forks.contains(fork) {
            return Err(format!("{LABEL}: open pull requests from unlisted fork '{fork}'").into());
        }
        let (cells, _) = fork_cells(fork, transport)?;
        rows += &format!("{cells} {} |\n", pr_links(prs.iter()));
    }
    Ok(rows)
}

fn direct_rows(live: &LiveState) -> String {
    let mut by_repo: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
    let prs = live.upstream_branch_prs.iter();
    for (repo, url) in prs.filter_map(|url| Some((repo_and_number(url)?.0, url))) {
        by_repo.entry(repo).or_default().push(url);
    }
    by_repo
        .into_iter()
        .map(|(repo, urls)| {
            format!(
                "| [{repo}]({GITHUB_PREFIX}{repo}) | {} |\n",
                pr_links(urls.into_iter())
            )
        })
        .collect()
}

/// Keeps the row of a fork already listed, whose note is written by hand. A
/// fork new to the table is noted with its upstream's last closed pull requests.
fn idle_rows(
    old: &str,
    idle: &BTreeSet<String>,
    closed: &ClosedPrs,
    transport: &mut dyn Transport,
) -> Result<String, FetchIssue> {
    let mut rows = String::new();
    for fork in idle {
        let start = format!("| [{fork}](");
        if let Some(row) = old.split_inclusive('\n').find(|r| r.starts_with(&start)) {
            rows += row;
            continue;
        }
        let (cells, parent) = fork_cells(fork, transport)?;
        let mut prs: Vec<&Closed> = closed
            .values()
            .filter(|pr| pr.repo.eq_ignore_ascii_case(&parent))
            .collect();
        prs.sort_by_key(|pr| Reverse((&pr.closed_at, pr.number)));
        let last: Vec<&str> = prs
            .iter()
            .take_while(|pr| pr.date == prs[0].date)
            .map(|pr| pr.text.as_str())
            .collect();
        let note = if last.is_empty() {
            "No open pull request".to_owned()
        } else {
            last.join("; ")
        };
        rows += &format!("{cells} {note} |\n");
    }
    Ok(rows)
}

fn closed_pr(pr: &Value, merged_at: &Value) -> Result<Closed, FetchIssue> {
    let url = pr["html_url"].as_str().filter(|url| is_pr_url(url));
    let (Some(url), Some((repo, number))) = (url, url.and_then(repo_and_number)) else {
        return Err(format!("{LABEL}: unexpected pull request URL {}", pr["html_url"]).into());
    };
    let closed_at = pr["closed_at"].as_str().unwrap_or_default();
    let date = sydney_date(closed_at)
        .ok_or_else(|| format!("{LABEL}: {url}: no closing date, yet no search lists it open"))?;
    let state = if merged_at.is_null() {
        "closed"
    } else {
        "merged"
    };
    Ok(Closed {
        repo: repo.to_owned(),
        number,
        text: format!("[#{number}]({url}) {state} {date}"),
        date,
        closed_at: closed_at.to_owned(),
    })
}

/// Pull requests the search reports closed, and any `doc` lists as open that
/// neither search returns: GitHub's index lags and drops some pull requests.
fn closed_prs(
    doc: &Document,
    live: &LiveState,
    transport: &mut dyn Transport,
) -> Result<ClosedPrs, FetchIssue> {
    let key = |pr: &Value| pr["html_url"].as_str().unwrap_or_default().to_lowercase();
    let mut closed = ClosedPrs::new();
    for item in search(transport, CLOSED_QUERY)? {
        closed.insert(
            key(&item),
            closed_pr(&item, &item["pull_request"]["merged_at"])?,
        );
    }
    let open = open_urls(live);
    if let Some(url) = closed.keys().find(|url| open.contains(*url)) {
        return Err(format!("{LABEL}: GitHub lists {url} as both open and closed").into());
    }
    for (url, source) in sources(&doc.active_forks, &doc.upstream_branch_prs) {
        let listed = url.to_lowercase();
        if open.contains(&listed) || closed.contains_key(&listed) {
            continue;
        }
        let pr = listed_pr(transport, url, source)?;
        // A renamed repository answers with its new URL.
        if !open.contains(&key(&pr)) {
            closed.insert(key(&pr), closed_pr(&pr, &pr["merged_at"])?);
        }
    }
    Ok(closed)
}

fn open_urls(live: &LiveState) -> BTreeSet<String> {
    sources(&live.active_forks, &live.upstream_branch_prs)
        .map(|(url, _)| url.to_lowercase())
        .collect()
}

/// The closed list's line for `COUNTED`.
fn counted_line(transport: &mut dyn Transport) -> Result<String, FetchIssue> {
    let mut count = |query: &str| {
        let scoped = format!("{query}+repo%3A{}", COUNTED.replace('/', "%2F"));
        search_page(transport, &scoped, 1, 1).map(|(total, _)| total)
    };
    let (merged, unmerged) = (count(MERGED_QUERY)?, count(UNMERGED_QUERY)?);
    let pulls = format!("{GITHUB_PREFIX}{COUNTED}/pulls?q=");
    Ok(format!(
        "- openaccountants: [{merged} merged pull requests]({pulls}{MERGED_QUERY}) and [{unmerged} closed pull requests]({pulls}{UNMERGED_QUERY}) since 13 September 2026.\n"
    ))
}

/// Search can omit a contribution or return it under a new repository name.
fn current_url(
    url: &str,
    closed: &ClosedPrs,
    open: &BTreeSet<String>,
    transport: &mut dyn Transport,
) -> Result<String, String> {
    let key = url.to_lowercase();
    if closed.contains_key(&key) || open.contains(&key) {
        return Ok(url.to_owned());
    }
    let pr = pull_request(transport, url).map_err(|e| e.message)?;
    pr["html_url"]
        .as_str()
        .filter(|s| is_pr_url(s))
        .map(str::to_owned)
        .ok_or_else(|| format!("FORKS.md: no valid pull request URL for {url}"))
}

fn history(
    old: &str,
    closed: &ClosedPrs,
    live: &LiveState,
    transport: &mut dyn Transport,
) -> Result<History, String> {
    let open = open_urls(live);
    let mut repos = History::new();
    for line in old.lines() {
        if line.starts_with("- openaccountants: [") && line.contains(" merged pull requests](") {
            continue;
        }
        let bad = || format!("FORKS.md: unexpected closed pull request line '{line}'");
        let (label, entries) = line
            .strip_prefix("- ")
            .and_then(|l| l.split_once(": [#"))
            .ok_or_else(bad)?;
        for entry in entries.split("; [#") {
            let entry = entry.trim_end_matches([' ', ';', '.']);
            let (url, _) = entry
                .split_once("](")
                .and_then(|(_, rest)| rest.split_once(')'))
                .filter(|(_, state)| state.starts_with(" merged ") || state.starts_with(" closed "))
                .ok_or_else(bad)?;
            if !is_pr_url(url) {
                return Err(bad());
            }
            let current = current_url(url, closed, &open, transport)?;
            let (repo, number) = repo_and_number(&current).ok_or_else(bad)?;
            if !open.contains(&current.to_lowercase()) {
                let entries = &mut repos
                    .entry(repo.to_lowercase())
                    .or_insert_with(|| (label.to_owned(), BTreeMap::new()))
                    .1;
                let text = format!("[#{}", entry.replacen(url, &current, 1));
                if let Some(previous) = entries.get(&number)
                    && !is_plain(previous)
                {
                    if !is_plain(&text) && previous != &text {
                        return Err(format!("FORKS.md: conflicting notes for {current}"));
                    }
                } else {
                    entries.insert(number, text);
                }
            }
        }
    }
    Ok(repos)
}

/// One line for each upstream repository, its entries newest first.
fn closed_lines(
    old: &str,
    closed: &ClosedPrs,
    live: &LiveState,
    counted: String,
    transport: &mut dyn Transport,
) -> Result<String, String> {
    let mut repos = history(old, closed, live, transport)?;
    for pr in closed.values().filter(|pr| pr.repo != COUNTED) {
        let name = pr.repo.rsplit('/').next().unwrap_or_default();
        let (_, entries) = repos
            .entry(pr.repo.to_lowercase())
            .or_insert_with(|| (name.to_owned(), BTreeMap::new()));
        if entries.get(&pr.number).is_none_or(|text| is_plain(text)) {
            entries.insert(pr.number, pr.text.clone());
        }
    }
    let mut lines = BTreeMap::from([(("openaccountants".to_owned(), String::new()), counted)]);
    for (repo, (label, entries)) in repos {
        let entries: Vec<String> = entries.into_values().rev().collect();
        lines.insert(
            (label.to_lowercase(), repo),
            format!("- {label}: {}.\n", entries.join("; ")),
        );
    }
    Ok(lines.into_values().collect())
}

/// Whether an entry holds only a link, a state and a date, and no note.
fn is_plain(text: &str) -> bool {
    text.split_once(") ")
        .and_then(|(_, state)| state.split_once(' '))
        .is_some_and(|(_, date)| parse_date(date).is_some())
}

#[cfg(test)]
#[path = "forks_update_tests.rs"]
pub(crate) mod tests;

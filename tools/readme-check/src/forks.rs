//! Verifies `FORKS.md` against the GitHub REST API: every listed fork is public,
//! every listed pull request is `ryanduguid`'s and sits under the repository it
//! came from, and the stated totals match the tables. A list that is only
//! behind, because a fork or pull request is new or a listed pull request has
//! since closed, passes: `forks_update.rs` brings it up to date.

use crate::forks_totals::{self, Totals};
use crate::net::{Outcome, Transport, fetch};
use crate::readme;
use crate::releases::{OWNER, safe_name};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const PATH: &str = "FORKS.md";
pub(crate) const ACTIVE_HEADING: &str = "## Active forks";
pub(crate) const UPSTREAM_HEADING: &str = "## Open pull requests from upstream branches";
pub(crate) const INACTIVE_HEADING: &str = "## Forks with no open contribution";
pub(crate) const OWN_REPO_PREFIX: &str = "https://github.com/ryanduguid/";
pub(crate) const GITHUB_PREFIX: &str = "https://github.com/";
pub(crate) const API_REPOS_PREFIX: &str = "https://api.github.com/repos/";
const PAGE: usize = 100;
pub(crate) const LABEL: &str = "FORKS.md check";

pub(crate) const OPEN_PRS_QUERY: &str =
    "is%3Apr+is%3Aopen+author%3Aryanduguid+-user%3Aryanduguid+-user%3AyungSNAT+is%3Apublic";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchIssue {
    pub transient: bool,
    pub message: String,
}

impl From<String> for FetchIssue {
    fn from(message: String) -> Self {
        Self {
            transient: false,
            message,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Document {
    pub active_forks: BTreeMap<String, BTreeSet<String>>,
    pub upstream_branch_prs: BTreeSet<String>,
    pub inactive_forks: BTreeSet<String>,
    pub totals: Totals,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LiveState {
    pub forks: BTreeSet<String>,
    pub active_forks: BTreeMap<String, BTreeSet<String>>,
    pub upstream_branch_prs: BTreeSet<String>,
}

/// Parses `FORKS.md`'s fork tables, open-PR tables and stated summary totals.
pub fn parse_document(markdown: &str) -> Result<Document, String> {
    let shown = readme::visible(markdown);
    let active_section = section(&shown, ACTIVE_HEADING)?;
    let upstream_section = section(&shown, UPSTREAM_HEADING)?;
    let inactive_section = section(&shown, INACTIVE_HEADING)?;

    let mut doc = Document {
        totals: forks_totals::parse(&shown, active_section, upstream_section, inactive_section),
        ..Document::default()
    };
    parse_active_rows(active_section, &mut doc.active_forks)?;
    parse_upstream_rows(upstream_section, &mut doc.upstream_branch_prs)?;
    parse_inactive_rows(inactive_section, &doc.active_forks, &mut doc.inactive_forks)?;

    for prs in doc.active_forks.values() {
        for pr in prs {
            if doc.upstream_branch_prs.contains(pr) {
                return Err(format!(
                    "FORKS.md: pull request listed in both Active forks and upstream branches: {pr}"
                ));
            }
        }
    }
    Ok(doc)
}

fn parse_active_rows(
    body: &str,
    out: &mut BTreeMap<String, BTreeSet<String>>,
) -> Result<(), String> {
    for row in table_rows(body) {
        let [fork_cell, _, prs_cell] = row.as_slice() else {
            return Err("FORKS.md: Active forks row must have 3 columns".into());
        };
        let fork = extract_fork_name(fork_cell)?;
        let prs = extract_pr_urls(prs_cell)?;
        if out.insert(fork.clone(), prs).is_some() {
            return Err(format!("FORKS.md: duplicate fork '{fork}' in Active forks"));
        }
    }
    Ok(())
}

fn parse_upstream_rows(body: &str, out: &mut BTreeSet<String>) -> Result<(), String> {
    for row in table_rows(body) {
        let [_, prs_cell] = row.as_slice() else {
            return Err(
                "FORKS.md: Open pull requests from upstream branches row must have 2 columns"
                    .into(),
            );
        };
        for pr in extract_pr_urls(prs_cell)? {
            if !out.insert(pr.clone()) {
                return Err(format!("FORKS.md: duplicate upstream pull request '{pr}'"));
            }
        }
    }
    Ok(())
}

fn parse_inactive_rows(
    body: &str,
    active: &BTreeMap<String, BTreeSet<String>>,
    out: &mut BTreeSet<String>,
) -> Result<(), String> {
    for row in table_rows(body) {
        let Some(fork_cell) = row.first().filter(|_| row.len() >= 2) else {
            return Err(
                "FORKS.md: Forks with no open contribution row must have at least 2 columns".into(),
            );
        };
        let fork = extract_fork_name(fork_cell)?;
        if active.contains_key(&fork) {
            return Err(format!(
                "FORKS.md: fork '{fork}' appears in both Active forks and Forks with no open contribution"
            ));
        }
        if !out.insert(fork.clone()) {
            return Err(format!(
                "FORKS.md: duplicate fork '{fork}' in Forks with no open contribution"
            ));
        }
    }
    Ok(())
}

pub(crate) fn section<'a>(markdown: &'a str, heading: &str) -> Result<&'a str, String> {
    readme::section(markdown, heading)
        .ok_or_else(|| format!("FORKS.md: missing '{heading}' section"))
}

fn table_rows(body: &str) -> Vec<Vec<&str>> {
    let mut rows = Vec::new();
    let mut saw_separator = false;
    for line in body.lines().map(str::trim) {
        if !line.starts_with('|') {
            continue;
        }
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        if !saw_separator {
            let is_sep = cells
                .iter()
                .all(|cell| !cell.is_empty() && cell.chars().all(|c| matches!(c, '-' | ':' | ' ')));
            if is_sep {
                saw_separator = true;
            }
            continue;
        }
        rows.push(cells);
    }
    rows
}

fn extract_fork_name(cell: &str) -> Result<String, String> {
    let links: Vec<String> = readme::links(cell)
        .into_iter()
        .filter_map(|target| target.strip_prefix(OWN_REPO_PREFIX).map(str::to_owned))
        .collect();
    let [repo] = links.as_slice() else {
        return Err(format!("FORKS.md: expected one fork link in '{cell}'"));
    };
    if repo.is_empty() || repo == OWNER || !repo.chars().all(safe_name) {
        return Err(format!("FORKS.md: unexpected fork name '{repo}'"));
    }
    Ok(repo.clone())
}

fn extract_pr_urls(cell: &str) -> Result<BTreeSet<String>, String> {
    let links = readme::links(cell);
    if links.is_empty() || links.iter().any(|url| !is_pr_url(url)) {
        return Err(format!(
            "FORKS.md: expected pull request link(s) in '{cell}'"
        ));
    }
    Ok(links.into_iter().collect())
}

pub(crate) fn is_pr_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix(GITHUB_PREFIX) else {
        return false;
    };
    let mut parts = rest.split('/');
    let (Some(owner), Some(repo), Some("pull"), Some(num), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return false;
    };
    !owner.is_empty()
        && !repo.is_empty()
        && !num.is_empty()
        && num.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn fetch_json(transport: &mut dyn Transport, url: &str) -> Result<Value, FetchIssue> {
    let fail = |transient: bool, why: String| FetchIssue {
        transient,
        message: format!("{LABEL}: {url}: {why}"),
    };
    match fetch(transport, url) {
        Outcome::Ok(body) => serde_json::from_str(&body).map_err(|e| fail(false, e.to_string())),
        Outcome::Transient(why) => Err(fail(true, why)),
        Outcome::Dead(why) | Outcome::Refused(why) => Err(fail(false, why)),
    }
}

/// Fetches live public forks and open public upstream PRs from the GitHub API.
pub fn live_state(transport: &mut dyn Transport) -> Result<LiveState, FetchIssue> {
    let mut state = LiveState {
        forks: live_forks(transport)?,
        ..LiveState::default()
    };
    live_open_prs(transport, &mut state)?;
    Ok(state)
}

fn live_forks(transport: &mut dyn Transport) -> Result<BTreeSet<String>, FetchIssue> {
    let mut forks = BTreeSet::new();
    for page in 1.. {
        let url = format!(
            "https://api.github.com/users/{OWNER}/repos?type=owner&per_page={PAGE}&page={page}"
        );
        let listed = fetch_json(transport, &url)?;
        let items = listed
            .as_array()
            .ok_or_else(|| format!("{LABEL}: {url}: not a list"))?;
        for repo in items {
            let (Some(is_fork), Some(is_private)) =
                (repo["fork"].as_bool(), repo["private"].as_bool())
            else {
                return Err(format!("{LABEL}: {url}: repository missing fork or private").into());
            };
            let name = repo["name"]
                .as_str()
                .filter(|n| !n.is_empty() && n.chars().all(safe_name))
                .ok_or_else(|| format!("{LABEL}: {url}: unexpected repository name"))?;
            if is_fork && !is_private {
                forks.insert(name.to_owned());
            }
        }
        if items.len() < PAGE {
            break;
        }
    }
    Ok(forks)
}

fn live_open_prs(transport: &mut dyn Transport, state: &mut LiveState) -> Result<(), FetchIssue> {
    for item in search(transport, OPEN_PRS_QUERY)? {
        classify_open_pr(
            &item,
            transport,
            &mut state.active_forks,
            &mut state.upstream_branch_prs,
        )?;
    }
    Ok(())
}

fn incomplete(query: &str) -> FetchIssue {
    FetchIssue {
        transient: true,
        message: format!("{LABEL}: {query}: search results were incomplete"),
    }
}

/// One page of a GitHub search and the total it reports over all pages.
pub(crate) fn search_page(
    transport: &mut dyn Transport,
    query: &str,
    per_page: usize,
    page: usize,
) -> Result<(u64, Vec<Value>), FetchIssue> {
    let url =
        format!("https://api.github.com/search/issues?q={query}&per_page={per_page}&page={page}");
    let mut data = fetch_json(transport, &url)?;
    match data["incomplete_results"].as_bool() {
        Some(false) => {}
        Some(true) => return Err(incomplete(query)),
        None => return Err(format!("{LABEL}: {url}: missing incomplete_results flag").into()),
    }
    let (Some(total), Value::Array(items)) = (data["total_count"].as_u64(), data["items"].take())
    else {
        return Err(format!("{LABEL}: {url}: missing total_count or items list").into());
    };
    let remaining = total.saturating_sub(((page - 1) * per_page) as u64);
    if items.len() as u64 != remaining.min(per_page as u64) {
        return Err(incomplete(query));
    }
    Ok((total, items))
}

/// Every result of a GitHub search, or an error when the pages do not add up
/// to its total. The API refuses pages past 1,000 results, which also fails.
pub(crate) fn search(transport: &mut dyn Transport, query: &str) -> Result<Vec<Value>, FetchIssue> {
    let mut found = BTreeMap::new();
    let mut expected = None;
    let mut page = 1;
    loop {
        let (total, items) = search_page(transport, query, PAGE, page)?;
        if *expected.get_or_insert(total) != total {
            return Err(incomplete(query));
        }
        let last = items.len() < PAGE;
        found.extend(items.into_iter().map(|i| (i["html_url"].to_string(), i)));
        if last {
            return match found.len() as u64 == total {
                true => Ok(found.into_values().collect()),
                false => Err(incomplete(query)),
            };
        }
        page += 1;
    }
}

pub(crate) fn pull_request(
    transport: &mut dyn Transport,
    html_url: &str,
) -> Result<Value, FetchIssue> {
    let api_url = html_url
        .replacen(GITHUB_PREFIX, API_REPOS_PREFIX, 1)
        .replace("/pull/", "/pulls/");
    fetch_json(transport, &api_url)
}

/// Open contributions must be the owner's. Historical notes can credit other authors.
pub(crate) fn listed_pr(
    transport: &mut dyn Transport,
    html_url: &str,
    source: &str,
) -> Result<Value, FetchIssue> {
    let pr = pull_request(transport, html_url)?;
    if pr["user"]["login"] != OWNER {
        return Err(format!("{LABEL}: {html_url}: not a pull request by {OWNER}").into());
    }
    if pr_source(html_url, &pr)? != source {
        return Err(
            format!("{LABEL}: pull request listed under the wrong source: {html_url}").into(),
        );
    }
    Ok(pr)
}

/// Each open pull request with the fork it came from, or '' for a branch in
/// the upstream repository.
pub(crate) fn sources<'a>(
    active: &'a BTreeMap<String, BTreeSet<String>>,
    upstream: &'a BTreeSet<String>,
) -> impl Iterator<Item = (&'a str, &'a str)> {
    active
        .iter()
        .flat_map(|(fork, prs)| prs.iter().map(move |pr| (pr.as_str(), fork.as_str())))
        .chain(upstream.iter().map(|pr| (pr.as_str(), "")))
}

fn classify_open_pr(
    item: &Value,
    transport: &mut dyn Transport,
    active: &mut BTreeMap<String, BTreeSet<String>>,
    upstream: &mut BTreeSet<String>,
) -> Result<(), FetchIssue> {
    let html_url = item["html_url"]
        .as_str()
        .filter(|u| is_pr_url(u))
        .ok_or_else(|| format!("{LABEL}: search item has missing or invalid html_url"))?;
    let api_url = item["pull_request"]["url"]
        .as_str()
        .filter(|u| u.starts_with(API_REPOS_PREFIX))
        .ok_or_else(|| format!("{LABEL}: {html_url}: missing pull_request.url"))?;
    let pr = fetch_json(transport, api_url)?;
    let html_url = pr["html_url"].as_str().unwrap_or(html_url);
    if !is_pr_url(html_url) {
        return Err(format!("{LABEL}: invalid pull request URL {html_url}").into());
    }
    let source = pr_source(html_url, &pr)?;
    if source.is_empty() {
        upstream.insert(html_url.to_owned());
    } else {
        active
            .entry(source.to_owned())
            .or_default()
            .insert(html_url.to_owned());
    }
    Ok(())
}

fn pr_source<'a>(html_url: &str, pr: &'a Value) -> Result<&'a str, FetchIssue> {
    let base_full = pr["base"]["repo"]["full_name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{LABEL}: {html_url}: missing base.repo.full_name"))?;
    let head_repo = pr
        .get("head")
        .and_then(|h| h.get("repo"))
        .ok_or_else(|| format!("{LABEL}: {html_url}: missing head.repo"))?;
    if head_repo.is_null() {
        return Err(format!("{LABEL}: {html_url}: head repository was deleted").into());
    }
    let head_full = head_repo["full_name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{LABEL}: {html_url}: missing head.repo.full_name"))?;
    let Some((head_owner, head_name)) = head_full.split_once('/') else {
        return Err(
            format!("{LABEL}: {html_url}: unexpected head.repo.full_name '{head_full}'").into(),
        );
    };
    if head_owner.eq_ignore_ascii_case(OWNER) {
        if head_name.is_empty() || !head_name.chars().all(safe_name) {
            return Err(format!("{LABEL}: {html_url}: unexpected fork name '{head_name}'").into());
        }
        Ok(head_name)
    } else if head_full.eq_ignore_ascii_case(base_full) {
        Ok("")
    } else {
        Err(format!(
            "{LABEL}: {html_url}: unexpected source repository '{head_full}' (base '{base_full}')"
        )
        .into())
    }
}

/// Faults in parsed `FORKS.md` entries that no change on GitHub since it was
/// written explains, apart from a fork deleted since.
pub fn compare(doc: &Document, live: &LiveState) -> Vec<String> {
    let mut findings = Vec::new();
    let gone: Vec<&str> = doc
        .active_forks
        .keys()
        .chain(&doc.inactive_forks)
        .filter(|fork| !live.forks.contains(*fork))
        .map(String::as_str)
        .collect();
    if !gone.is_empty() {
        findings.push(format!(
            "FORKS.md: listed fork(s) no longer public: {}",
            gone.join(", ")
        ));
    }
    let open: BTreeMap<&str, &str> =
        sources(&live.active_forks, &live.upstream_branch_prs).collect();
    for (pr, source) in sources(&doc.active_forks, &doc.upstream_branch_prs) {
        if open.get(pr).is_some_and(|actual| *actual != source) {
            findings.push(format!(
                "FORKS.md: pull request listed under the wrong source: {pr}"
            ));
        }
    }
    forks_totals::compare(
        doc.totals,
        &doc.active_forks,
        &doc.upstream_branch_prs,
        &doc.inactive_forks,
        &mut findings,
    );
    findings
}

/// Checks `root/FORKS.md` against live GitHub forks and open upstream PRs.
pub fn check(
    root: &Path,
    transport: &mut dyn Transport,
) -> Result<(usize, usize), Vec<FetchIssue>> {
    let path = root.join(PATH);
    let text = std::fs::read_to_string(&path).map_err(|e| {
        vec![FetchIssue::from(format!(
            "FORKS.md: {}: {e}",
            path.display()
        ))]
    })?;
    let doc = parse_document(&text).map_err(|e| vec![FetchIssue::from(e)])?;
    let live = live_state(transport).map_err(|e| vec![e])?;
    let mut issues: Vec<FetchIssue> = compare(&doc, &live).into_iter().map(Into::into).collect();
    let open: BTreeMap<&str, &str> =
        sources(&live.active_forks, &live.upstream_branch_prs).collect();
    for (pr, source) in sources(&doc.active_forks, &doc.upstream_branch_prs) {
        if !open.contains_key(pr) {
            issues.extend(listed_pr(transport, pr, source).err());
        }
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    let open_prs: usize = live.active_forks.values().map(BTreeSet::len).sum::<usize>()
        + live.upstream_branch_prs.len();
    Ok((live.forks.len(), open_prs))
}

#[cfg(test)]
#[path = "forks_tests.rs"]
pub(crate) mod tests;

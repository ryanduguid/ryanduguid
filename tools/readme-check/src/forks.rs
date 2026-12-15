//! Verifies `FORKS.md` against the GitHub REST API: public forks owned by
//! `ryanduguid`, open upstream pull requests opened from fork branches and
//! open upstream pull requests opened from branches inside upstream projects.

use crate::demos::{FetchIssue, fetch_json_labelled};
use crate::net::Transport;
use crate::readme;
use crate::releases::{OWNER, safe_name};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const PATH: &str = "FORKS.md";
const ACTIVE_HEADING: &str = "## Active forks";
const UPSTREAM_HEADING: &str = "## Open pull requests from upstream branches";
const INACTIVE_HEADING: &str = "## Forks with no open contribution";
const OWN_REPO_PREFIX: &str = "https://github.com/ryanduguid/";
const GITHUB_PREFIX: &str = "https://github.com/";
const API_REPOS_PREFIX: &str = "https://api.github.com/repos/";
const PAGE: usize = 100;
const LABEL: &str = "FORKS.md check";

pub(crate) const OPEN_PRS_QUERY: &str =
    "is%3Apr+is%3Aopen+author%3Aryanduguid+-user%3Aryanduguid+-user%3AyungSNAT+is%3Apublic";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Document {
    pub active_forks: BTreeMap<String, BTreeSet<String>>,
    pub upstream_branch_prs: BTreeSet<String>,
    pub inactive_forks: BTreeSet<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LiveState {
    pub forks: BTreeSet<String>,
    pub active_forks: BTreeMap<String, BTreeSet<String>>,
    pub upstream_branch_prs: BTreeSet<String>,
}

/// Parses `FORKS.md`'s fork and open-PR tables.
pub fn parse_document(markdown: &str) -> Result<Document, String> {
    let shown = readme::visible(markdown);
    let active_section = section(&shown, ACTIVE_HEADING)?;
    let upstream_section = section(&shown, UPSTREAM_HEADING)?;
    let inactive_section = section(&shown, INACTIVE_HEADING)?;

    let mut doc = Document::default();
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

fn section<'a>(markdown: &'a str, heading: &str) -> Result<&'a str, String> {
    let mut at = 0;
    let mut start = None;
    for raw in markdown.split_inclusive('\n') {
        let trimmed = raw.trim_end_matches(['\r', '\n']);
        if let Some(begin) = start {
            if trimmed.starts_with("## ") || trimmed == "##" {
                return Ok(&markdown[begin..at]);
            }
        } else if trimmed == heading {
            start = Some(at);
        }
        at += raw.len();
    }
    start
        .map(|begin| &markdown[begin..])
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
        let listed = fetch_json_labelled(transport, &url, LABEL)?;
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
    for page in 1.. {
        let url = format!(
            "https://api.github.com/search/issues?q={OPEN_PRS_QUERY}&per_page={PAGE}&page={page}"
        );
        let data = fetch_json_labelled(transport, &url, LABEL)?;
        if data["incomplete_results"].as_bool() == Some(true) {
            return Err(FetchIssue {
                transient: true,
                message: format!("{LABEL}: {url}: search results were incomplete"),
            });
        }
        let items = data["items"]
            .as_array()
            .ok_or_else(|| format!("{LABEL}: {url}: missing items list"))?;
        for item in items {
            classify_open_pr(
                item,
                transport,
                &mut state.active_forks,
                &mut state.upstream_branch_prs,
            )?;
        }
        if items.len() < PAGE {
            break;
        }
    }
    Ok(())
}

fn classify_open_pr(
    item: &serde_json::Value,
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
    let pr = fetch_json_labelled(transport, api_url, LABEL)?;
    let fork_name = pr["head"]["repo"]["full_name"]
        .as_str()
        .and_then(|full| full.split_once('/'))
        .filter(|(owner, repo)| owner.eq_ignore_ascii_case(OWNER) && !repo.is_empty())
        .map(|(_, repo)| repo);
    match fork_name {
        Some(fork) => {
            active
                .entry(fork.to_owned())
                .or_default()
                .insert(html_url.to_owned());
        }
        None => {
            upstream.insert(html_url.to_owned());
        }
    }
    Ok(())
}

/// Compares parsed `FORKS.md` entries with live GitHub state.
pub fn compare(doc: &Document, live: &LiveState) -> Vec<String> {
    let mut findings = Vec::new();
    let doc_forks: BTreeSet<&str> = doc
        .active_forks
        .keys()
        .chain(&doc.inactive_forks)
        .map(String::as_str)
        .collect();
    let live_forks: BTreeSet<&str> = live.forks.iter().map(String::as_str).collect();
    push_set_diff(
        &mut findings,
        "missing public fork(s)",
        "listed fork(s) no longer public",
        &doc_forks,
        &live_forks,
    );
    let doc_pairs = fork_pr_pairs(&doc.active_forks);
    let live_pairs = fork_pr_pairs(&live.active_forks);
    push_set_diff(
        &mut findings,
        "open fork pull request(s) missing from Active forks",
        "Active forks lists pull request(s) no longer open from that fork",
        &doc_pairs.iter().map(String::as_str).collect(),
        &live_pairs.iter().map(String::as_str).collect(),
    );
    let doc_up: BTreeSet<&str> = doc.upstream_branch_prs.iter().map(String::as_str).collect();
    let live_up: BTreeSet<&str> = live
        .upstream_branch_prs
        .iter()
        .map(String::as_str)
        .collect();
    push_set_diff(
        &mut findings,
        "open upstream-branch pull request(s) missing",
        "upstream-branch pull request(s) no longer open",
        &doc_up,
        &live_up,
    );
    findings
}

fn push_set_diff(
    findings: &mut Vec<String>,
    missing_label: &str,
    extra_label: &str,
    doc: &BTreeSet<&str>,
    live: &BTreeSet<&str>,
) {
    push_diff(
        findings,
        missing_label,
        live.difference(doc).copied().collect(),
    );
    push_diff(
        findings,
        extra_label,
        doc.difference(live).copied().collect(),
    );
}

fn fork_pr_pairs(map: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<String> {
    map.iter()
        .flat_map(|(fork, prs)| prs.iter().map(move |pr| format!("{fork}: {pr}")))
        .collect()
}

fn push_diff(findings: &mut Vec<String>, label: &str, items: Vec<&str>) {
    if !items.is_empty() {
        findings.push(format!("FORKS.md: {label}: {}", items.join(", ")));
    }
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
    let findings = compare(&doc, &live);
    if !findings.is_empty() {
        return Err(findings.into_iter().map(FetchIssue::from).collect());
    }
    let open_prs: usize = live.active_forks.values().map(BTreeSet::len).sum::<usize>()
        + live.upstream_branch_prs.len();
    Ok((live.forks.len(), open_prs))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{OPEN_PRS_QUERY, check, compare, is_pr_url, live_state, parse_document};
    use crate::net::fake::{Fake, status};
    use crate::tests::scratch;
    use std::fs;

    const REPOS_URL: &str =
        "https://api.github.com/users/ryanduguid/repos?type=owner&per_page=100&page=1";
    const PR_A_HTML: &str = "https://github.com/upstream/demo/pull/1";
    const PR_A_API: &str = "https://api.github.com/repos/upstream/demo/pulls/1";
    const PR_B_HTML: &str = "https://github.com/upstream/main/pull/9";
    const PR_B_API: &str = "https://api.github.com/repos/upstream/main/pulls/9";

    fn search_url(page: usize) -> String {
        format!("https://api.github.com/search/issues?q={OPEN_PRS_QUERY}&per_page=100&page={page}")
    }

    pub(crate) fn sample_forks_md() -> String {
        format!(
            "# Contribution forks\n\n\
## Active forks\n\n\
| Fork | Upstream | Open contributions |\n\
| --- | --- | --- |\n\
| [demo](https://github.com/ryanduguid/demo) | [upstream/demo](https://github.com/upstream/demo) | [#1]({PR_A_HTML}) |\n\n\
## Open pull requests from upstream branches\n\n\
| Upstream | Open contributions |\n\
| --- | --- |\n\
| [upstream/main](https://github.com/upstream/main) | [#9]({PR_B_HTML}) |\n\n\
## Forks with no open contribution\n\n\
| Fork | Upstream | Notes |\n\
| --- | --- | --- |\n\
| [idle](https://github.com/ryanduguid/idle) | [upstream/idle](https://github.com/upstream/idle) | Merged |\n"
        )
    }

    fn matching_net() -> Fake {
        Fake::default()
            .ok(
                REPOS_URL,
                r#"[
                    {"name":"demo","fork":true,"private":false},
                    {"name":"idle","fork":true,"private":false},
                    {"name":"secret","fork":true,"private":true},
                    {"name":"Ozzit","fork":false,"private":false}
                ]"#,
            )
            .ok(
                &search_url(1),
                &format!(
                    r#"{{"incomplete_results":false,"items":[
                        {{"html_url":"{PR_A_HTML}","pull_request":{{"url":"{PR_A_API}"}}}},
                        {{"html_url":"{PR_B_HTML}","pull_request":{{"url":"{PR_B_API}"}}}}
                    ]}}"#
                ),
            )
            .ok(
                PR_A_API,
                r#"{"head":{"repo":{"full_name":"ryanduguid/demo"}}}"#,
            )
            .ok(
                PR_B_API,
                r#"{"head":{"repo":{"full_name":"upstream/main"}}}"#,
            )
    }

    #[test]
    fn matching_forks_file_passes_check() {
        let dir = scratch("forks-match");
        fs::write(dir.join("FORKS.md"), sample_forks_md()).unwrap();
        assert_eq!(check(&dir, &mut matching_net()), Ok((2, 2)));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn parse_document_rejects_missing_sections_and_bad_rows() {
        for bad in [
            "# Empty\n",
            "## Active forks\n",
            "## Active forks\n\n## Open pull requests from upstream branches\n",
            "## Active forks\n\n| Fork | Upstream |\n| --- | --- |\n| a | b |\n\
             ## Open pull requests from upstream branches\n\n## Forks with no open contribution\n",
            "## Active forks\n\n| Fork | Upstream | Open |\n| --- | --- | --- |\n\
             | plain | u | [#1](https://github.com/o/r/pull/1) |\n\
             ## Open pull requests from upstream branches\n\n## Forks with no open contribution\n",
            "## Active forks\n\n| Fork | Upstream | Open |\n| --- | --- | --- |\n\
             | [bad](https://github.com/ryanduguid/ryanduguid) | u | [#1](https://github.com/o/r/pull/1) |\n\
             ## Open pull requests from upstream branches\n\n## Forks with no open contribution\n",
            "## Active forks\n\n| Fork | Upstream | Open |\n| --- | --- | --- |\n\
             | [a](https://github.com/ryanduguid/a) | u | [not-pr](https://github.com/o/r/issues/1) |\n\
             ## Open pull requests from upstream branches\n\n## Forks with no open contribution\n",
            "## Active forks\n\n| Fork | Upstream | Open |\n| --- | --- | --- |\n\
             | [a](https://github.com/ryanduguid/a) | u | [#1](https://github.com/o/r/pull/1) |\n\
             | [a](https://github.com/ryanduguid/a) | u | [#2](https://github.com/o/r/pull/2) |\n\
             ## Open pull requests from upstream branches\n\n## Forks with no open contribution\n",
            "## Active forks\n\n## Open pull requests from upstream branches\n\n\
             | Upstream |\n| --- |\n| only-one |\n\
             ## Forks with no open contribution\n",
            "## Active forks\n\n## Open pull requests from upstream branches\n\n\
             | Upstream | Open |\n| --- | --- |\n\
             | u | [#1](https://github.com/o/r/pull/1) |\n\
             | u | [#1](https://github.com/o/r/pull/1) |\n\
             ## Forks with no open contribution\n",
            "## Active forks\n\n## Open pull requests from upstream branches\n\n\
             ## Forks with no open contribution\n\n| Fork |\n| --- |\n| one |\n",
            "## Active forks\n\n| Fork | Upstream | Open |\n| --- | --- | --- |\n\
             | [a](https://github.com/ryanduguid/a) | u | [#1](https://github.com/o/r/pull/1) |\n\
             ## Open pull requests from upstream branches\n\n\
             ## Forks with no open contribution\n\n| Fork | Upstream |\n| --- | --- |\n\
             | [a](https://github.com/ryanduguid/a) | u |\n",
            "## Active forks\n\n## Open pull requests from upstream branches\n\n\
             ## Forks with no open contribution\n\n| Fork | Upstream |\n| --- | --- |\n\
             | [a](https://github.com/ryanduguid/a) | u |\n\
             | [a](https://github.com/ryanduguid/a) | u |\n",
            "## Active forks\n\n| Fork | Upstream | Open |\n| --- | --- | --- |\n\
             | [a](https://github.com/ryanduguid/a) | u | [#1](https://github.com/o/r/pull/1) |\n\
             ## Open pull requests from upstream branches\n\n| Upstream | Open |\n| --- | --- |\n\
             | u | [#1](https://github.com/o/r/pull/1) |\n\
             ## Forks with no open contribution\n",
        ] {
            assert!(parse_document(bad).is_err(), "{bad}");
        }
        assert!(!is_pr_url("https://example.test/o/r/pull/1"));
        assert!(!is_pr_url("https://github.com/o/r/pull/abc"));
    }

    #[test]
    fn compare_reports_all_drift_categories_and_check_handles_errors() {
        let dir = scratch("forks-drift");
        assert!(check(&dir, &mut matching_net()).is_err());

        fs::write(dir.join("FORKS.md"), "# Bad\n").unwrap();
        assert!(check(&dir, &mut matching_net()).is_err());

        fs::write(dir.join("FORKS.md"), sample_forks_md()).unwrap();
        let mut drifted = Fake::default()
            .ok(
                REPOS_URL,
                r#"[{"name":"demo","fork":true,"private":false},{"name":"extra","fork":true,"private":false}]"#,
            )
            .ok(
                &search_url(1),
                r#"{"incomplete_results":false,"items":[
                    {"html_url":"https://github.com/upstream/demo/pull/2","pull_request":{"url":"https://api.github.com/repos/upstream/demo/pulls/2"}},
                    {"html_url":"https://github.com/upstream/main/pull/10","pull_request":{"url":"https://api.github.com/repos/upstream/main/pulls/10"}}
                ]}"#,
            )
            .ok(
                "https://api.github.com/repos/upstream/demo/pulls/2",
                r#"{"head":{"repo":{"full_name":"ryanduguid/demo"}}}"#,
            )
            .ok(
                "https://api.github.com/repos/upstream/main/pulls/10",
                r#"{"head":{"repo":null}}"#,
            );
        let issues = check(&dir, &mut drifted).unwrap_err();
        let combined: String = issues
            .iter()
            .map(|i| i.message.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(combined.contains("missing public fork(s): extra"));
        assert!(combined.contains("listed fork(s) no longer public: idle"));
        assert!(
            combined.contains(
                "missing from Active forks: demo: https://github.com/upstream/demo/pull/2"
            )
        );
        assert!(combined.contains(
            "no longer open from that fork: demo: https://github.com/upstream/demo/pull/1"
        ));
        assert!(combined.contains(
            "upstream-branch pull request(s) missing: https://github.com/upstream/main/pull/10"
        ));
        assert!(combined.contains("upstream-branch pull request(s) no longer open: https://github.com/upstream/main/pull/9"));

        let doc = parse_document(&sample_forks_md()).unwrap();
        let live = live_state(&mut matching_net()).unwrap();
        assert!(compare(&doc, &live).is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn live_state_handles_pagination_incomplete_results_and_bad_json() {
        let page1: Vec<String> = (0..100)
            .map(|n| format!(r#"{{"name":"r{n}","fork":false,"private":false}}"#))
            .collect();
        let pr_items: Vec<String> = (0..100)
            .map(|n| {
                format!(
                    r#"{{"html_url":"https://github.com/o/r/pull/{n}","pull_request":{{"url":"https://api.github.com/repos/o/r/pulls/{n}"}}}}"#
                )
            })
            .collect();
        let mut net = Fake::default()
            .ok(REPOS_URL, &format!("[{}]", page1.join(",")))
            .ok(
                "https://api.github.com/users/ryanduguid/repos?type=owner&per_page=100&page=2",
                r#"[{"name":"demo","fork":true,"private":false}]"#,
            )
            .ok(
                &search_url(1),
                &format!(
                    r#"{{"incomplete_results":false,"items":[{}]}}"#,
                    pr_items.join(",")
                ),
            )
            .ok(&search_url(2), r#"{"incomplete_results":false,"items":[]}"#);
        for n in 0..100 {
            net = net.ok(
                &format!("https://api.github.com/repos/o/r/pulls/{n}"),
                r#"{"head":{"repo":{"full_name":"o/r"}}}"#,
            );
        }
        let state = live_state(&mut net).unwrap();
        assert_eq!(
            (state.forks.len(), state.upstream_branch_prs.len()),
            (1, 100)
        );

        let mut incomplete =
            matching_net().ok(&search_url(1), r#"{"incomplete_results":true,"items":[]}"#);
        assert!(live_state(&mut incomplete).unwrap_err().transient);

        let mut down = matching_net().script(REPOS_URL, vec![status(503, "")]);
        assert!(live_state(&mut down).unwrap_err().transient);

        for mut bad in [
            matching_net().ok(REPOS_URL, "{}"),
            matching_net().ok(REPOS_URL, r#"[{"name":"x"}]"#),
            matching_net().ok(REPOS_URL, r#"[{"name":"bad!","fork":true,"private":false}]"#),
            matching_net().ok(&search_url(1), "{}"),
            matching_net().ok(&search_url(1), r#"{"incomplete_results":false,"items":[{"html_url":"bad"}]}"#),
            matching_net().ok(&search_url(1), &format!(r#"{{"incomplete_results":false,"items":[{{"html_url":"{PR_A_HTML}","pull_request":{{"url":"https://evil.test/1"}}}}]}}"#)),
        ] {
            assert!(!live_state(&mut bad).unwrap_err().transient);
        }
    }
}

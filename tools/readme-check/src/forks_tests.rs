use super::{FetchIssue, OPEN_PRS_QUERY, check, compare, is_pr_url, live_state, parse_document};
use crate::net::fake::{Fake, status};
use crate::tests::scratch;
use std::fs;

pub(crate) const REPOS_URL: &str =
    "https://api.github.com/users/ryanduguid/repos?type=owner&per_page=100&page=1";
pub(crate) const PR_A_HTML: &str = "https://github.com/upstream/demo/pull/1";
pub(crate) const PR_A_API: &str = "https://api.github.com/repos/upstream/demo/pulls/1";
pub(crate) const PR_B_HTML: &str = "https://github.com/upstream/main/pull/9";
pub(crate) const PR_B_API: &str = "https://api.github.com/repos/upstream/main/pulls/9";

pub(crate) fn search_url(page: usize) -> String {
    format!("https://api.github.com/search/issues?q={OPEN_PRS_QUERY}&per_page=100&page={page}")
}

pub(crate) fn sample_forks_md() -> String {
    format!(
        "# Contribution forks\n\n\
This account had 2 public contribution forks and 2 open upstream pull requests on 30 December 2026.\n\n\
## Active forks\n\n\
One fork held 1 open upstream pull request. The [other 1 fork](#forks-with-no-open-contribution) had none.\n\n\
| Fork | Upstream | Open contributions |\n\
| --- | --- | --- |\n\
| [demo](https://github.com/ryanduguid/demo) | [upstream/demo](https://github.com/upstream/demo) | [#1]({PR_A_HTML}) |\n\n\
## Open pull requests from upstream branches\n\n\
The other 1 open pull request came from a branch in the upstream repository.\n\n\
| Upstream | Open contributions |\n\
| --- | --- |\n\
| [upstream/main](https://github.com/upstream/main) | [#9]({PR_B_HTML}) |\n\n\
## Forks with no open contribution\n\n\
Review this 1 fork under the [retention rule](#retention-rule) before deciding whether to keep it.\n\n\
| Fork | Upstream | Notes |\n\
| --- | --- | --- |\n\
| [idle](https://github.com/ryanduguid/idle) | [upstream/idle](https://github.com/upstream/idle) | Merged |\n"
    )
}

pub(crate) fn matching_net() -> Fake {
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
                r#"{{"total_count":2,"incomplete_results":false,"items":[
                    {{"html_url":"{PR_A_HTML}","pull_request":{{"url":"{PR_A_API}"}}}},
                    {{"html_url":"{PR_B_HTML}","pull_request":{{"url":"{PR_B_API}"}}}}
                ]}}"#
            ),
        )
        .ok(
            PR_A_API,
            r#"{"head":{"repo":{"full_name":"ryanduguid/demo"}},"base":{"repo":{"full_name":"upstream/demo"}}}"#,
        )
        .ok(
            PR_B_API,
            r#"{"head":{"repo":{"full_name":"upstream/main"}},"base":{"repo":{"full_name":"upstream/main"}}}"#,
        )
}

#[test]
fn matching_forks_file_passes_check() {
    let dir = scratch("forks-match");
    fs::write(dir.join("FORKS.md"), sample_forks_md()).unwrap();
    assert_eq!(check(&dir, &mut matching_net()), Ok((2, 2)));
    let doc = parse_document(&sample_forks_md()).unwrap();
    let live = live_state(&mut matching_net()).unwrap();
    assert!(compare(&doc, &live).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn parse_document_rejects_missing_sections_and_bad_active_rows() {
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
    ] {
        assert!(parse_document(bad).is_err(), "{bad}");
    }
    assert!(!is_pr_url("https://example.test/o/r/pull/1"));
    assert!(!is_pr_url("https://github.com/o/r/pull/abc"));
}

#[test]
fn parse_document_rejects_bad_upstream_inactive_and_overlap_rows() {
    for bad in [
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
}

#[test]
fn check_rejects_missing_malformed_and_drifted_forks_files() {
    let dir = scratch("forks-drift");
    assert!(check(&dir, &mut matching_net()).is_err());

    fs::write(dir.join("FORKS.md"), "# Bad\n").unwrap();
    assert!(check(&dir, &mut matching_net()).is_err());

    // A deleted fork and a pull request listed under the wrong fork.
    fs::write(
        dir.join("FORKS.md"),
        sample_forks_md().replace("/ryanduguid/demo)", "/ryanduguid/typo)"),
    )
    .unwrap();
    let messages = failures(check(&dir, &mut matching_net()));
    for expected in [
        "listed fork(s) no longer public: typo",
        "listed under the wrong source: https://github.com/upstream/demo/pull/1",
    ] {
        assert!(messages.contains(expected), "{expected}: {messages}");
    }
    fs::remove_dir_all(&dir).unwrap();
}

fn failures(result: Result<(usize, usize), Vec<FetchIssue>>) -> String {
    let messages: Vec<String> = result.unwrap_err().into_iter().map(|i| i.message).collect();
    messages.join("\n")
}

/// GitHub after both listed pull requests closed, and a new fork opened one.
fn moved_on() -> Fake {
    matching_net()
        .ok(
            REPOS_URL,
            r#"[{"name":"demo","fork":true,"private":false},
                {"name":"idle","fork":true,"private":false},
                {"name":"extra","fork":true,"private":false}]"#,
        )
        .ok(
            &search_url(1),
            r#"{"total_count":1,"incomplete_results":false,"items":[
                {"html_url":"https://github.com/upstream/extra/pull/2","pull_request":{"url":"https://api.github.com/repos/upstream/extra/pulls/2"}}
            ]}"#,
        )
        .ok(
            "https://api.github.com/repos/upstream/extra/pulls/2",
            r#"{"head":{"repo":{"full_name":"ryanduguid/extra"}},"base":{"repo":{"full_name":"upstream/extra"}}}"#,
        )
        .ok(PR_A_API, r#"{"user":{"login":"ryanduguid"},"state":"closed","head":{"repo":{"full_name":"ryanduguid/demo"}},"base":{"repo":{"full_name":"upstream/demo"}}}"#)
        .ok(PR_B_API, r#"{"user":{"login":"ryanduguid"},"state":"closed","head":{"repo":{"full_name":"upstream/main"}},"base":{"repo":{"full_name":"upstream/main"}}}"#)
}

#[test]
fn a_list_that_is_only_behind_passes() {
    let dir = scratch("forks-behind");
    fs::write(dir.join("FORKS.md"), sample_forks_md()).unwrap();
    assert_eq!(check(&dir, &mut moved_on()), Ok((3, 1)));
    let swapped = sample_forks_md()
        .replace(PR_A_HTML, "PLACEHOLDER")
        .replace(PR_B_HTML, PR_A_HTML)
        .replace("PLACEHOLDER", PR_B_HTML);
    fs::write(dir.join("FORKS.md"), swapped).unwrap();
    assert_eq!(
        failures(check(&dir, &mut moved_on()))
            .matches("wrong source")
            .count(),
        2
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_listed_pull_request_must_exist_and_be_the_owners() {
    let dir = scratch("forks-invented");
    fs::write(dir.join("FORKS.md"), sample_forks_md()).unwrap();
    let mut net = moved_on()
        .script(PR_A_API, vec![status(404, "")])
        .ok(PR_B_API, r#"{"user":{"login":"someone"}}"#);
    let messages = failures(check(&dir, &mut net));
    assert!(
        messages.contains(&format!("{PR_A_API}: HTTP 404")),
        "{messages}"
    );
    assert!(
        messages.contains(&format!("{PR_B_HTML}: not a pull request by ryanduguid")),
        "{messages}"
    );
    let mut down = moved_on().script(PR_A_API, vec![status(503, "")]);
    let issues = check(&dir, &mut down).unwrap_err();
    assert!(issues.len() == 1 && issues[0].transient, "{issues:?}");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn live_state_paginates_repos_and_open_prs() {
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
                r#"{{"total_count":100,"incomplete_results":false,"items":[{}]}}"#,
                pr_items.join(",")
            ),
        )
        .ok(
            &search_url(2),
            r#"{"total_count":100,"incomplete_results":false,"items":[]}"#,
        );
    for n in 0..100 {
        net = net.ok(
            &format!("https://api.github.com/repos/o/r/pulls/{n}"),
            r#"{"head":{"repo":{"full_name":"o/r"}},"base":{"repo":{"full_name":"o/r"}}}"#,
        );
    }
    let state = live_state(&mut net).unwrap();
    assert_eq!(
        (state.forks.len(), state.upstream_branch_prs.len()),
        (1, 100)
    );
    let changed = format!(
        r#"{{"total_count":101,"incomplete_results":false,"items":[{}]}}"#,
        pr_items.join(",")
    );
    assert!(
        live_state(&mut net.ok(&search_url(1), &changed))
            .unwrap_err()
            .transient
    );
}

#[test]
fn live_state_rejects_incomplete_transient_and_malformed_json() {
    let mut incomplete =
        matching_net().ok(&search_url(1), r#"{"incomplete_results":true,"items":[]}"#);
    assert!(live_state(&mut incomplete).unwrap_err().transient);
    // A page that holds fewer results than the search's total.
    let mut short = matching_net().ok(
        &search_url(1),
        r#"{"total_count":1,"incomplete_results":false,"items":[]}"#,
    );
    assert!(live_state(&mut short).unwrap_err().transient);
    let mut repeated = matching_net().ok(
        &search_url(1),
        r#"{"total_count":2,"incomplete_results":false,"items":[{"html_url":"same"},{"html_url":"same"}]}"#,
    );
    assert!(live_state(&mut repeated).unwrap_err().transient);

    let mut down = matching_net().script(REPOS_URL, vec![status(503, "")]);
    assert!(live_state(&mut down).unwrap_err().transient);

    for mut bad in [
        matching_net().script(REPOS_URL, vec![status(404, "")]),
        matching_net().script(REPOS_URL, vec![status(999, "")]),
        matching_net().ok(REPOS_URL, "not json"),
        matching_net().ok(REPOS_URL, "{}"),
        matching_net().ok(REPOS_URL, r#"[{"name":"x"}]"#),
        matching_net().ok(REPOS_URL, r#"[{"name":"bad!","fork":true,"private":false}]"#),
        matching_net().ok(&search_url(1), "{}"),
        matching_net().ok(&search_url(1), r#"{"total_count":0,"items":[]}"#),
        matching_net().ok(&search_url(1), r#"{"incomplete_results":false,"items":[]}"#),
        matching_net().ok(&search_url(1), r#"{"total_count":1,"incomplete_results":false,"items":[{"html_url":"bad"}]}"#),
        matching_net().ok(&search_url(1), &format!(r#"{{"total_count":1,"incomplete_results":false,"items":[{{"html_url":"{PR_A_HTML}","pull_request":{{"url":"https://evil.test/1"}}}}]}}"#)),
    ] {
        assert!(!live_state(&mut bad).unwrap_err().transient);
    }
}

#[test]
fn live_state_rejects_deleted_malformed_and_third_party_pr_heads() {
    for (body, expected) in [
        ("{}", "missing base.repo.full_name"),
        (
            r#"{"base":{"repo":{"full_name":"upstream/demo"}}}"#,
            "missing head.repo",
        ),
        (
            r#"{"head":{"repo":null},"base":{"repo":{"full_name":"upstream/demo"}}}"#,
            "head repository was deleted",
        ),
        (
            r#"{"head":{"repo":{}},"base":{"repo":{"full_name":"upstream/demo"}}}"#,
            "missing head.repo.full_name",
        ),
        (
            r#"{"head":{"repo":{"full_name":"noslash"}},"base":{"repo":{"full_name":"upstream/demo"}}}"#,
            "unexpected head.repo.full_name",
        ),
        (
            r#"{"head":{"repo":{"full_name":"ryanduguid/bad!fork"}},"base":{"repo":{"full_name":"upstream/demo"}}}"#,
            "unexpected fork name",
        ),
        (
            r#"{"head":{"repo":{"full_name":"other/demo"}},"base":{"repo":{"full_name":"upstream/demo"}}}"#,
            "unexpected source repository",
        ),
    ] {
        let mut net = matching_net().ok(PR_A_API, body);
        let issue = live_state(&mut net).unwrap_err();
        assert!(
            !issue.transient && issue.message.contains(expected),
            "{issue:?}"
        );
    }
}

#[path = "forks_summary_tests.rs"]
mod summary;

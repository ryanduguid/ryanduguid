use super::{CLOSED_QUERY, MERGED_QUERY, UNMERGED_QUERY, update};
use crate::forks::tests::{
    PR_A_API, PR_A_HTML, PR_B_API, PR_B_HTML, REPOS_URL, matching_net, sample_forks_md, search_url,
};
use crate::net::fake::{Fake, status};

const TODAY: &str = "2 January 2027";
const DEMO_URL: &str = "https://api.github.com/repos/ryanduguid/demo";
const ZOO_API: &str = "https://api.github.com/repos/gone/zoo/pulls/3";
const SEARCH: &str = "https://api.github.com/search/issues?q=";
const COUNTED_LINE: &str = "- openaccountants: [3 merged pull requests](https://github.com/openaccountants/openaccountants/pulls?q=is%3Apr+is%3Amerged+author%3Aryanduguid+merged%3A%3E%3D2026-09-13) and [2 closed pull requests](https://github.com/openaccountants/openaccountants/pulls?q=is%3Apr+is%3Aunmerged+is%3Aclosed+author%3Aryanduguid+closed%3A%3E%3D2026-09-13) since 13 September 2026.\n";

fn closed_url() -> String {
    format!("{SEARCH}{CLOSED_QUERY}&per_page=100&page=1")
}

/// The sample file with a closed list: a renamed label, a hand-written note and
/// an entry no search returns.
pub(crate) fn sample() -> String {
    sample_forks_md()
        .replace(
            "30 December 2026.",
            "30 December 2026. The tables are mine.",
        )
        .replace(
            "## Forks with no open contribution\n",
            &format!(
                "## Recent contributions no longer open\n\n\
Pull requests merged or closed since 13 September 2026:\n\n\
- Alias: [#5](https://github.com/upstream/renamed/pull/5) merged upstream 1 December 2026; [#4](https://github.com/upstream/renamed/pull/4) merged 1 December 2026.\n\
{COUNTED_LINE}\
- zoo: [#3](https://github.com/gone/zoo/pull/3) closed 15 November 2026, by its maintainer.\n\n\
A closing note.\n\n\
## Forks with no open contribution\n"
            ),
        )
}

fn closed_item(repo: &str, number: u64, closed_at: &str, merged: bool) -> String {
    let merged_at = if merged {
        format!("\"{closed_at}\"")
    } else {
        "null".into()
    };
    format!(
        r#"{{"html_url":"https://github.com/{repo}/pull/{number}","closed_at":"{closed_at}","pull_request":{{"merged_at":{merged_at}}}}}"#
    )
}

fn closed(net: Fake, items: &[String]) -> Fake {
    net.ok(
        &closed_url(),
        &format!(
            r#"{{"total_count":{},"incomplete_results":false,"items":[{}]}}"#,
            items.len(),
            items.join(",")
        ),
    )
}

fn renamed_items() -> Vec<String> {
    vec![
        closed_item("upstream/renamed", 5, "2026-11-30T14:00:00Z", true),
        closed_item("upstream/renamed", 4, "2026-11-30T14:00:00Z", true),
    ]
}

/// GitHub exactly as `sample` lists it.
fn current() -> Fake {
    let mut net = matching_net();
    for (query, total) in [(MERGED_QUERY, 3), (UNMERGED_QUERY, 2)] {
        net = net.ok(
            &format!("{SEARCH}{query}+repo%3Aopenaccountants%2Fopenaccountants&per_page=1&page=1"),
            &format!(r#"{{"total_count":{total},"incomplete_results":false,"items":[{{}}]}}"#),
        );
    }
    for fork in ["demo", "extra"] {
        net = net.ok(
            &format!("https://api.github.com/repos/ryanduguid/{fork}"),
            &format!(r#"{{"parent":{{"full_name":"upstream/{fork}"}}}}"#),
        );
    }
    closed(net, &renamed_items()).ok(
        ZOO_API,
        r#"{"html_url":"https://github.com/gone/zoo/pull/3","user":{"login":"maintainer"}}"#,
    )
}

fn open(net: Fake, prs: &[(&str, &str)]) -> Fake {
    let items: Vec<String> = prs
        .iter()
        .map(|(html, api)| format!(r#"{{"html_url":"{html}","pull_request":{{"url":"{api}"}}}}"#))
        .collect();
    net.ok(
        &search_url(1),
        &format!(
            r#"{{"total_count":{},"incomplete_results":false,"items":[{}]}}"#,
            items.len(),
            items.join(",")
        ),
    )
}

const PR_C_HTML: &str = "https://github.com/upstream/extra/pull/12";
const PR_C_API: &str = "https://api.github.com/repos/upstream/extra/pulls/12";

fn with_extra_fork(net: Fake) -> Fake {
    net.ok(
        REPOS_URL,
        r#"[{"name":"demo","fork":true,"private":false},
            {"name":"idle","fork":true,"private":false,"archived":true},
            {"name":"extra","fork":true,"private":false,"archived":true}]"#,
    )
}

/// GitHub after a new archived fork opened a pull request.
pub(crate) fn behind() -> Fake {
    open(
        with_extra_fork(current()),
        &[
            (PR_A_HTML, PR_A_API),
            (PR_B_HTML, PR_B_API),
            (PR_C_HTML, PR_C_API),
        ],
    )
    .ok(
        PR_C_API,
        r#"{"head":{"repo":{"full_name":"ryanduguid/extra"}},"base":{"repo":{"full_name":"upstream/extra"}}}"#,
    )
}

/// The update, which a second run on its own result must leave alone.
fn settled(mut net: Fake) -> String {
    let new = update(&sample(), TODAY, &mut net).unwrap();
    assert_eq!(update(&new, "3 January 2027", &mut net).unwrap(), new);
    new
}

#[test]
fn a_change_of_date_alone_changes_nothing() {
    assert_eq!(settled(current()), sample());
}

#[test]
fn a_renamed_repository_keeps_its_note_without_a_duplicate() {
    let stale = sample()
        .replace("upstream/renamed/pull/5", "before/move/pull/5")
        .replace(
            "merged upstream",
            "merged after [#2](https://github.com/other/project/pull/2) on",
        );
    let mut net = current().ok(
        "https://api.github.com/repos/before/move/pulls/5",
        r#"{"html_url":"https://github.com/upstream/renamed/pull/5"}"#,
    );
    let new = update(&stale, TODAY, &mut net).unwrap();
    assert_eq!(new.matches("/renamed/pull/5)").count(), 1);
    assert!(!new.contains("before/move"));
    assert!(new.contains("merged after [#2](https://github.com/other/project/pull/2) on"));
    assert_eq!(update(&new, "3 January 2027", &mut net).unwrap(), new);
    let duplicate = stale.replace(
        "; [#4]",
        "; [#5](https://github.com/upstream/renamed/pull/5) merged 1 December 2026; [#4]",
    );
    assert_eq!(update(&duplicate, TODAY, &mut net).unwrap(), new);
    let conflict = duplicate.replace(
        "merged 1 December 2026; [#4]",
        "merged 1 December 2026, another note; [#4]",
    );
    assert!(
        update(&conflict, TODAY, &mut net)
            .unwrap_err()
            .contains("conflicting notes")
    );
}

#[test]
fn open_links_use_the_pull_requests_own_url_in_numeric_order() {
    let api = "https://api.github.com/repos/old/demo/pulls/12";
    let net = open(current(), &[
        (PR_A_HTML, PR_A_API), (PR_B_HTML, PR_B_API),
        ("https://github.com/old/demo/pull/12", api),
    ]).ok(api, r#"{"html_url":"https://github.com/upstream/demo/pull/12","head":{"repo":{"full_name":"ryanduguid/demo"}},"base":{"repo":{"full_name":"upstream/demo"}}}"#);
    let new = settled(net);
    assert!(new.contains(&format!(
        "[#12](https://github.com/upstream/demo/pull/12); [#1]({PR_A_HTML})"
    )));
    assert!(!new.contains("old/demo"));
}

#[test]
fn an_idle_fork_lists_only_the_latest_days_contributions_in_order() {
    let mut items = renamed_items();
    for (n, date) in [
        (1, "2027-01-01T14:00:00Z"),
        (3, "2027-01-01T14:00:00Z"),
        (8, "2026-12-31T01:00:00Z"),
    ] {
        items.push(closed_item("upstream/demo", n, date, true));
    }
    let net = open(current(), &[(PR_B_HTML, PR_B_API)]);
    let new = settled(closed(net, &items));
    assert!(new.contains(&format!(
        "| [#3](https://github.com/upstream/demo/pull/3) merged 2 January 2027; [#1]({PR_A_HTML}) merged 2 January 2027 |"
    )));
}

#[test]
fn a_new_pull_request_from_an_archived_fork_is_listed_and_dated() {
    let expected = sample()
        .replace(
            "2 public contribution forks and 2 open upstream pull requests on 30 December 2026",
            "3 public contribution forks and 3 open upstream pull requests on 2 January 2027",
        )
        .replace(
            "One fork held 1 open upstream pull request.",
            "Two forks held 2 open upstream pull requests.",
        )
        .replace(
            "pull/1) |\n",
            &format!(
                "pull/1) |\n| [extra](https://github.com/ryanduguid/extra) | [upstream/extra](https://github.com/upstream/extra) | [#12]({PR_C_HTML}) |\n"
            ),
        );
    assert_eq!(settled(behind()), expected);
}

#[test]
fn a_pull_request_that_changed_state_between_searches_stops_the_update() {
    let mut items = renamed_items();
    items.push(closed_item(
        "upstream/demo",
        1,
        "2027-01-01T20:00:00Z",
        true,
    ));
    let error = update(&sample(), TODAY, &mut closed(current(), &items)).unwrap_err();
    assert!(error.contains("both open and closed"));
}

#[test]
fn merged_and_closed_pull_requests_move_to_the_closed_list() {
    let mut items = renamed_items();
    items.push(closed_item(
        "upstream/demo",
        1,
        "2027-01-01T20:00:00Z",
        true,
    ));
    items.push(closed_item(
        "upstream/main",
        9,
        "2026-12-31T20:00:00Z",
        false,
    ));
    let new = settled(closed(open(current(), &[]), &items));
    for expected in [
        "2 public contribution forks and 0 open upstream pull requests on 2 January 2027. The tables are mine.",
        "Zero forks held 0 open upstream pull requests. The [other 2 forks](#forks-with-no-open-contribution) had none.",
        "The other 0 open pull requests came from branches in the upstream repository.",
        "Review these 2 forks under the [retention rule](#retention-rule) before deciding whether to keep them.",
        &format!(
            "- demo: [#1]({PR_A_HTML}) merged 2 January 2027.\n- main: [#9]({PR_B_HTML}) closed 1 January 2027.\n{COUNTED_LINE}"
        ),
        &format!(
            "| [demo](https://github.com/ryanduguid/demo) | [upstream/demo](https://github.com/upstream/demo) | [#1]({PR_A_HTML}) merged 2 January 2027 |\n"
        ),
        // Hand-written text, and an entry no search returns, stay as they were.
        "merged upstream 1 December 2026; [#4]",
        "closed 15 November 2026, by its maintainer.\n\nA closing note.\n",
        "| [idle](https://github.com/ryanduguid/idle) | [upstream/idle](https://github.com/upstream/idle) | Merged |\n",
    ] {
        assert!(new.contains(expected), "{expected}: {new}");
    }
}

#[test]
fn a_fork_with_no_pull_request_says_so() {
    let new = settled(with_extra_fork(current()));
    assert!(new.contains("| [extra](https://github.com/ryanduguid/extra) | [upstream/extra](https://github.com/upstream/extra) | No open pull request |\n"));
}

#[test]
fn closed_entries_keep_their_label_and_correct_their_date() {
    let mut items = renamed_items();
    items[1] = closed_item("Upstream/renamed", 4, "2026-12-01T14:00:00Z", false);
    items.push(closed_item(
        "upstream/renamed",
        11,
        "2026-12-03T00:00:00Z",
        false,
    ));
    // A reopened pull request leaves the closed list.
    items.push(closed_item(
        "upstream/demo",
        2,
        "2026-12-03T00:00:00Z",
        false,
    ));
    let markdown = sample().replace(
        "- zoo:",
        &format!("- demo: [#1]({PR_A_HTML}) closed 1 December 2026.\n- zoo:"),
    );
    let new = update(&markdown, TODAY, &mut closed(current(), &items)).unwrap();
    assert!(
        new.contains(
            "- Alias: [#11](https://github.com/upstream/renamed/pull/11) closed 3 December 2026; \
[#5](https://github.com/upstream/renamed/pull/5) merged upstream 1 December 2026; \
[#4](https://github.com/Upstream/renamed/pull/4) closed 2 December 2026.\n\
- demo: [#2](https://github.com/upstream/demo/pull/2) closed 3 December 2026.\n"
        ),
        "{new}"
    );
}

#[test]
fn a_listed_pull_request_no_search_returns_is_read_itself() {
    let only_b = || open(current(), &[(PR_B_HTML, PR_B_API)]);
    let pr = |html: &str, closed_at: &str| {
        format!(
            r#"{{"user":{{"login":"ryanduguid"}},"html_url":"{html}","closed_at":{closed_at},"merged_at":null,"head":{{"repo":{{"full_name":"ryanduguid/demo"}}}},"base":{{"repo":{{"full_name":"upstream/demo"}}}}}}"#
        )
    };
    let gone = only_b().ok(PR_A_API, &pr(PR_A_HTML, r#""2027-01-01T00:00:00Z""#));
    assert!(settled(gone).contains(&format!(
        "- demo: [#1]({PR_A_HTML}) closed 1 January 2027.\n"
    )));
    // A renamed repository answers with a URL the open search does list.
    let renamed = only_b().ok(PR_A_API, &pr(PR_B_HTML, "null"));
    assert!(!settled(renamed).contains(PR_A_HTML));
    // One still open means the open search left it out.
    let mut still_open = only_b().ok(PR_A_API, &pr(PR_A_HTML, "null"));
    let error = update(&sample(), TODAY, &mut still_open).unwrap_err();
    assert!(error.contains("no closing date, yet no search lists it open"));
}

#[test]
fn unreadable_or_incomplete_sources_are_errors() {
    let second = closed_url().replace("&page=1", "&page=2");
    let full: Vec<String> = (1..=100)
        .map(|n| closed_item("upstream/many", n, "2026-12-01T00:00:00Z", true))
        .collect();
    for (name, mut net) in [
        ("forks", current().script(REPOS_URL, vec![status(503, "")])),
        ("open", current().script(&search_url(1), vec![status(403, "")])),
        ("closed", current().script(&closed_url(), vec![status(403, "")])),
        ("incomplete", current().ok(&closed_url(), r#"{"total_count":0,"incomplete_results":true,"items":[]}"#)),
        ("short", current().ok(&closed_url(), r#"{"total_count":4,"incomplete_results":false,"items":[]}"#)),
        ("second page", closed(current(), &full).script(&second, vec![status(422, "")])),
        ("bad url", current().ok(&closed_url(), r#"{"total_count":1,"incomplete_results":false,"items":[{"html_url":"x"}]}"#)),
        ("invalid open URL", current().ok(PR_A_API, r#"{"html_url":"bad"}"#)),
        ("invalid history URL", current().ok(ZOO_API, "{}")),
        ("missing history", current().script(ZOO_API, vec![status(503, "")])),
        ("overflow", current().ok(ZOO_API, r#"{"html_url":"https://github.com/gone/zoo/pull/99999999999999999999"}"#)),
        ("counts", current().script(&format!("{SEARCH}{MERGED_QUERY}+repo%3Aopenaccountants%2Fopenaccountants&per_page=1&page=1"), vec![status(403, "")])),
        ("empty count page", current().ok(&format!("{SEARCH}{MERGED_QUERY}+repo%3Aopenaccountants%2Fopenaccountants&per_page=1&page=1"), r#"{"total_count":1,"incomplete_results":false,"items":[]}"#)),
        ("parent", current().ok(DEMO_URL, "{}")),
        ("idle parent", with_extra_fork(current()).ok("https://api.github.com/repos/ryanduguid/extra", "{}")),
        ("unlisted fork", behind().ok(REPOS_URL, r#"[{"name":"demo","fork":true,"private":false}]"#)),
    ] {
        assert!(update(&sample(), TODAY, &mut net).is_err(), "{name}");
    }
}

#[test]
fn a_malformed_file_is_an_error_before_any_request() {
    for (from, to) in [
        ("## Active forks", "## Forks"),
        ("2 public contribution forks", "some forks"),
        ("This account had", "We had"),
        ("30 December 2026", "a day"),
    ] {
        let mut net = current();
        assert!(
            update(&sample().replace(from, to), TODAY, &mut net).is_err(),
            "{to}"
        );
        assert!(net.calls.is_empty(), "{to}");
    }
}

#[test]
fn text_the_rebuild_could_lose_is_an_error() {
    for (from, to) in [
        ("## Recent contributions no longer open", "## Recent"),
        ("2026:\n\n- Alias", "2026.\n\n- Alias"),
        ("- Alias: ", "- Alias "),
        ("- Alias: ", "\n- Alias: "),
        ("- zoo: ", "\n- zoo: "),
        ("- zoo: ", "comment\n  - zoo: "),
        ("- zoo: ", "  - zoo: "),
        ("- openaccountants:", "\t- openaccountants:"),
        ("upstream/renamed/pull/5", "upstream/renamed/issues/5"),
        (") merged upstream 1", ") see 1"),
        ("renamed/pull/5", "renamed/pull/99999999999999999999"),
    ] {
        let markdown = sample().replace(from, to);
        assert!(update(&markdown, TODAY, &mut current()).is_err(), "{to}");
    }
    // The table in a comment would be rebuilt instead of the real one.
    let hidden = sample().replace(
        "## Active forks\n",
        "<!--\n## Active forks\n\n| --- |\n-->\n\n## Active forks\n",
    );
    let error = update(&hidden, TODAY, &mut behind()).unwrap_err();
    assert!(error.contains("does not read back"), "{error}");
}

use super::{OWN_BLOB, OWN_RAW, run};
use crate::demos::{
    END as DEMO_END, START as DEMO_START, check_block as check_demo_block, line as demo_line,
    linked_repos as linked_demo_repos, tests::mock_repo,
};
use crate::facts::{
    CALCULATORS_PAGE, FACTS, Fact, OZZIT_LATEST_RELEASE, REVIEW_GATE_PAGE, REVIEW_GATE_RECORD,
    ozzit_functions_csv, review_gate_repro_url,
};
use crate::forks::{self, OPEN_PRS_QUERY};
use crate::llms;
use crate::net::fake::{Fake, status};
use crate::releases::{civil_from_days, days_from_civil, parse_date};
use crate::verified::{
    DATA_PATH as VT_DATA_PATH, END as VT_END, START as VT_START, line as vt_line,
    read_summary as read_vt_summary,
};
use crate::{html, readme};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const BADGE: &str = "https://badgen.net/github/release/ryanduguid/Ozzit/stable";
const LOST: &str = "https://duguid.com.au/croft-manor/";
const SAMPLE_REVIEW_GATE_RECORD: &str = "\
Release: review-ready-gate/v1.5.0
  exit 2: NOT_READY; 3 findings; 1 control not run (paygw_control_gl)
  exit 0: READY; 0 findings; 2 controls not run (paygw_control_gl, prior_findings)
";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn today() -> i64 {
    days_from_civil(2026, 11, 24)
}

fn csv(functions: u32, help: u32) -> String {
    let mut csv = String::from("function,module,previous_name,signature,description\n");
    for n in 0..functions {
        writeln!(csv, "oz.Fn{n}λ,Finance,\"Does {n}, quoted\"").unwrap();
    }
    for n in 0..help {
        writeln!(csv, "oz.About{n}λ,Help,Help table").unwrap();
    }
    csv
}

/// A network where Ozzit's release has the given counts and every fact page
/// shows its wording inside the section the README links to.
fn world(functions: u32, help: u32) -> Fake {
    world_at(functions, help, &root())
}

fn world_at(functions: u32, help: u32, dir: &Path) -> Fake {
    world_linked_from_at(functions, help, "", "", dir)
}

/// `world`, where each page `markdown` or `llms_text` links to a fragment of
/// also has an element with that id, so only a missing local file or heading
/// can fail.
fn world_linked_from(functions: u32, help: u32, markdown: &str, llms_text: &str) -> Fake {
    world_linked_from_at(functions, help, markdown, llms_text, &root())
}

fn world_linked_from_at(
    functions: u32,
    help: u32,
    markdown: &str,
    llms_text: &str,
    dir: &Path,
) -> Fake {
    let mut net = Fake::default()
        .ok(OZZIT_LATEST_RELEASE, r#"{"tag_name": "v9.9.9"}"#)
        .ok(&ozzit_functions_csv("v9.9.9"), &csv(functions, help))
        .ok(CALCULATORS_PAGE, "<body>Calculators</body>")
        .ok(REVIEW_GATE_RECORD, SAMPLE_REVIEW_GATE_RECORD);
    net = seed_demo_repos(net, markdown);
    net = seed_forks(net, dir);
    let mut pages: HashMap<String, String> = HashMap::new();
    pages.insert(
        "https://duguid.com.au/tools/workpaper-review-gate/".into(),
        r#"<section id="worked-example"></section>"#.into(),
    );
    for fact in FACTS {
        let section = fact_section(fact, &fact.page.join(" and "));
        pages
            .entry(fact.url.to_owned())
            .or_default()
            .push_str(&section);
    }
    let all_links = readme::links(&readme::visible(markdown))
        .into_iter()
        .chain(llms::links(llms_text));
    for link in all_links {
        let Some((url, id)) = link.split_once('#') else {
            continue;
        };
        if url.starts_with("https://") {
            let page = pages.entry(url.to_owned()).or_default();
            if !html::has_anchor(page, id) {
                write!(page, "<p id=\"{id}\"></p>").unwrap();
            }
        }
    }
    for (url, page) in pages {
        net = net.ok(&url, &format!("<body>{page}</body>"));
    }
    net
}

fn seed_forks(mut net: Fake, dir: &Path) -> Fake {
    let Ok(text) = std::fs::read_to_string(dir.join(forks::PATH)) else {
        return net;
    };
    let Ok(doc) = forks::parse_document(&text) else {
        return net;
    };
    let repos: Vec<String> = doc
        .active_forks
        .keys()
        .chain(&doc.inactive_forks)
        .map(|name| format!(r#"{{"name":"{name}","fork":true,"private":false}}"#))
        .collect();
    net = net.ok(
        "https://api.github.com/users/ryanduguid/repos?type=owner&per_page=100&page=1",
        &format!("[{}]", repos.join(",")),
    );
    let mut items = Vec::new();
    for (fork, prs) in &doc.active_forks {
        for html_url in prs {
            net = mock_open_pr(net, &mut items, html_url, &format!("ryanduguid/{fork}"));
        }
    }
    for html_url in &doc.upstream_branch_prs {
        let base = html_url
            .strip_prefix("https://github.com/")
            .unwrap()
            .split("/pull/")
            .next()
            .unwrap();
        net = mock_open_pr(net, &mut items, html_url, base);
    }
    net.ok(
        &format!("https://api.github.com/search/issues?q={OPEN_PRS_QUERY}&per_page=100&page=1"),
        &format!(
            r#"{{"incomplete_results":false,"items":[{}]}}"#,
            items.join(",")
        ),
    )
}

fn mock_open_pr(net: Fake, items: &mut Vec<String>, html_url: &str, head_repo: &str) -> Fake {
    let rest = html_url.strip_prefix("https://github.com/").unwrap();
    let (repo, num) = rest.split_once("/pull/").unwrap();
    let api_url = format!("https://api.github.com/repos/{repo}/pulls/{num}");
    items.push(format!(
        r#"{{"html_url":"{html_url}","pull_request":{{"url":"{api_url}"}}}}"#
    ));
    net.ok(
        &api_url,
        &format!(
            r#"{{"head":{{"repo":{{"full_name":"{head_repo}"}}}},"base":{{"repo":{{"full_name":"{repo}"}}}}}}"#
        ),
    )
}

fn seed_demo_repos(mut net: Fake, markdown: &str) -> Fake {
    let iso = if let Ok((_, date)) = check_demo_block(markdown) {
        let days = parse_date(&date).unwrap_or_else(today);
        let (y, m, d) = civil_from_days(days);
        format!("{y:04}-{m:02}-{d:02}T01:00:00Z")
    } else {
        "2026-11-24T01:00:00Z".into()
    };
    let mut seeded = false;
    if let Ok(repos) = linked_demo_repos(markdown) {
        for repo in repos {
            net = mock_repo(net, &repo, &iso);
            seeded = true;
        }
    }
    if !seeded {
        net = mock_repo(net, "demo-repo", &iso);
    }
    net
}

fn fact_section(fact: &Fact, text: &str) -> String {
    format!("<section id=\"{}\"><p>{text}</p></section>", fact.section)
}

fn fact_link(fact: &Fact) -> String {
    format!("{}#{}", fact.url, fact.section)
}

/// A README that states every fact and links each fact's source.
fn fixture_readme(extra: &str) -> String {
    let facts: Vec<String> = FACTS
        .iter()
        .map(|f| format!("[{}]({}) {}", f.name, fact_link(f), f.readme.join(", ")))
        .collect();
    let vt = read_vt_summary(&root()).expect("verified-tests.json");
    let flagships: Vec<String> = vt
        .repositories
        .iter()
        .map(|r| format!("[{r}](https://github.com/ryanduguid/{r})"))
        .collect();
    let repro = review_gate_repro_url("v1.5.0");
    format!(
        "[Ozzit](https://github.com/ryanduguid/Ozzit): 150 native Excel LAMBDA functions plus 5 help tables.\n\
The [worked BAS example]({REVIEW_GATE_PAGE}) checks 2 fictional packs with Workpaper Review Gate v1.5.0. \
The incomplete pack returns `NOT_READY` with 3 findings. The corrected pack returns `READY` with no findings. \
Two controls did not run because the pack omitted the PAYG withholding control account and prior findings. \
[Reproduce v1.5.0]({repro}).\n\
Run [browser tax and business calculators]({CALCULATORS_PAGE}).\n\
[badge]({BADGE}) [notes]({OWN_BLOB}AGENTS.md#reusing-this-code) [llms]({OWN_BLOB}llms.txt)\n{}\n\
## Flagship tools by domain\n\n\
{}\n\n\
{VT_START}\n\n{}\n\n{VT_END}\n\n\
## Try an accounting task\n\n\
Demos: [demo-repo](https://github.com/ryanduguid/demo-repo); see [FORKS.md]({OWN_BLOB}FORKS.md).\n\n\
{DEMO_START}\n\n{}\n\n{DEMO_END}\n{extra}\n",
        facts.join(". "),
        flagships.join(", "),
        vt_line(vt.total, vt.repositories.len(), &vt.verified_date),
        demo_line(1, "24 November 2026")
    )
}

fn fixture_llms(extra_optional: &str) -> String {
    let facts: Vec<String> = FACTS
        .iter()
        .map(|f| format!("{} ({})", f.readme.join(", "), fact_link(f)))
        .collect();
    let vt = read_vt_summary(&root()).expect("verified-tests.json");
    let repos: Vec<String> = vt
        .repositories
        .iter()
        .map(|r| format!("- [{r}](https://github.com/ryanduguid/{r}): flagship."))
        .collect();
    let repro = review_gate_repro_url("v1.5.0");
    format!(
        "# Ryan Duguid\n\n\
> Summary with browser tax and business calculators.\n\n\
- Credentials: {}\n\n\
## Start here\n\n\
- [Browser tax and business calculators]({CALCULATORS_PAGE}): business, individual tax and standalone Australian calculators.\n\
- [Workpaper Review Gate worked example]({REVIEW_GATE_PAGE}): checks 2 fictional packs with Workpaper Review Gate v1.5.0. \
The incomplete pack returns `NOT_READY` with 3 findings. The corrected pack returns `READY` with no findings. \
Two controls did not run because the pack omitted the PAYG withholding control account and prior findings. Reproduce v1.5.0: {repro}.\n\
- [Evidence](https://duguid.com.au/evidence/): evidence.\n\n\
## Repositories\n\n\
{}\n\n\
## Reuse\n\n\
- [Reusing this material]({OWN_BLOB}AGENTS.md#reusing-this-code): CC BY 4.0.\n\n\
## Optional\n\n\
- [demo-repo](https://github.com/ryanduguid/demo-repo): contribution fork.\n\
- [Contribution forks]({OWN_RAW}FORKS.md): forks.\n\
{extra_optional}",
        facts.join("; "),
        repos.join("\n")
    )
}

fn drift_with(net: &mut Fake, markdown: &str, llms_text: &str, day: i64) -> (i32, String) {
    let report = run(markdown, llms_text, &root(), day, net);
    let messages: Vec<String> = report.findings.iter().map(|(_, m)| m.clone()).collect();
    (report.exit_code(), messages.join("\n"))
}

fn drift(net: &mut Fake, markdown: &str) -> (i32, String) {
    drift_with(net, markdown, &fixture_llms(""), today())
}

fn temp_repo(name: &str) -> (PathBuf, PathBuf) {
    let outer = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&outer);
    let repo = outer.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::write(repo.join("AGENTS.md"), "## Reusing this code\n").unwrap();
    std::fs::write(repo.join("llms.txt"), "placeholder\n").unwrap();
    std::fs::write(repo.join("FORKS.md"), forks::tests::sample_forks_md()).unwrap();
    let vt_dest = repo.join(VT_DATA_PATH);
    std::fs::create_dir_all(vt_dest.parent().unwrap()).unwrap();
    std::fs::copy(root().join(VT_DATA_PATH), vt_dest).unwrap();
    (outer, repo)
}

#[test]
fn a_matching_readme_is_clean() {
    assert_eq!(
        drift(&mut world(150, 5), &fixture_readme("")),
        (0, String::new())
    );
}

#[test]
fn a_hard_coded_calculator_count_or_breakdown_is_drift() {
    let counted = fixture_readme("").replace(
        "Run [browser tax and business calculators]",
        "Run 83 Australian calculators: [83 browser tax and business calculators]",
    );
    let (code, messages) = drift(&mut world(150, 5), &counted);
    assert_eq!(code, 1);
    assert_eq!(
        messages,
        format!(
            "Calculators: README.md states a count ([83, 83]); {CALCULATORS_PAGE} shows the current one, so link it instead"
        )
    );

    let broken_down = fixture_llms("").replace(
        "Summary with browser",
        "Summary with 77 calculators: 58 business, 17 individual tax and 2 standalone browser",
    );
    let (code, messages) = drift_with(
        &mut world(150, 5),
        &fixture_readme(""),
        &broken_down,
        today(),
    );
    assert_eq!(code, 1);
    assert_eq!(
        messages,
        format!(
            "Calculators: llms.txt states a count ([77]); {CALCULATORS_PAGE} shows the current one, so link it instead\n\
Calculators: llms.txt states a breakdown (58 business, 17 individual tax, 2 standalone); {CALCULATORS_PAGE} shows the current one, so link it instead"
        )
    );
}

#[test]
fn a_count_hidden_in_a_comment_is_not_stated() {
    let commented = fixture_readme("<!-- 77 browser tax and business calculators -->");
    assert_eq!(drift(&mut world(150, 5), &commented), (0, String::new()));
}

#[test]
fn a_readme_that_stops_linking_the_calculators_page_is_drift() {
    let unlinked = fixture_readme("").replace(&format!("({CALCULATORS_PAGE})"), "");
    let (code, messages) = drift(&mut world(150, 5), &unlinked);
    assert_eq!(code, 1);
    assert!(messages.contains(&format!(
        "Calculators: README.md no longer links {CALCULATORS_PAGE}"
    )));
}

#[test]
fn a_wrong_function_count_is_drift() {
    let (code, messages) = drift(&mut world(151, 5), &fixture_readme(""));
    assert_eq!(code, 1);
    assert!(messages.contains(
        "README says 150 functions plus 5 help tables; functions.csv at v9.9.9 has 151 plus 5"
    ));
}

#[test]
fn a_dead_link_is_drift() {
    let mut net = world(150, 5).script(LOST, vec![status(404, "")]);
    let (code, messages) = drift_with(
        &mut net,
        &fixture_readme(&format!("[Croft Manor]({LOST})")),
        &fixture_llms(&format!("- [Croft Manor]({LOST}): lost.\n")),
        today(),
    );
    assert_eq!(
        (code, messages),
        (1, format!("Dead link: {LOST}: HTTP 404"))
    );
}

#[test]
fn a_missing_file_or_anchor_is_drift() {
    let extra = format!("![x](assets/croft-manor.png) [y]({OWN_BLOB}AGENTS.md#croft-manor)");
    let (code, messages) = drift(&mut world(150, 5), &fixture_readme(&extra));
    assert_eq!(code, 1);
    assert!(messages.contains("Dead link: assets/croft-manor.png"));
    assert!(messages.contains("AGENTS.md#croft-manor: no such heading"));
}

#[test]
fn a_rate_limited_badge_is_inconclusive_not_drift() {
    let mut net = world(150, 5).script(BADGE, vec![status(429, "")]);
    assert_eq!(drift(&mut net, &fixture_readme("")).0, 2);
}

#[test]
fn a_999_refusal_is_checked_not_a_finding() {
    const REFUSED: &str = "https://www.linkedin.com/in/croft-manor/";
    let mut net = world(150, 5).script(REFUSED, vec![status(999, "")]);
    let report = run(
        &fixture_readme(&format!("[Profile]({REFUSED})")),
        &fixture_llms(""),
        &root(),
        today(),
        &mut net,
    );
    assert_eq!(report.exit_code(), 0, "{:?}", report.findings);
    assert!(report.findings.is_empty());
    assert!(report.checked.iter().any(|item| item.contains(REFUSED)));
}

#[test]
fn a_changed_figure_on_the_site_is_drift() {
    let fact = &FACTS[0];
    let mut net = world(150, 5).ok(
        fact.url,
        &format!("<body>{}</body>", fact_section(fact, "($99,999)")),
    );
    let (code, messages) = drift(&mut net, &fixture_readme(""));
    assert_eq!(code, 1);
    let expected: Vec<String> = fact
        .page
        .iter()
        .map(|wording| {
            format!(
                "{}: {} no longer shows '{wording}'",
                fact.name,
                fact_link(fact)
            )
        })
        .collect();
    assert_eq!(messages, expected.join("\n"));
}

#[test]
fn a_figure_dropped_from_the_readme_is_drift() {
    let wording = FACTS[0].readme[0];
    let markdown = fixture_readme("").replace(wording, "Croft Manor");
    let (code, messages) = drift(&mut world(150, 5), &markdown);
    assert_eq!(code, 1);
    assert!(messages.contains(&format!("the README no longer says '{wording}'")));
}

/// The real README and llms.txt pass offline: their local files and anchors
/// exist, they state the Ozzit counts and every fact's wording, link every
/// fact page, stay in sync and hold a valid release block.
#[test]
fn the_real_readme_passes_against_a_matching_world() {
    let markdown = std::fs::read_to_string(root().join("README.md")).unwrap();
    let llms_text = std::fs::read_to_string(root().join("llms.txt")).unwrap();
    let (functions, help) =
        readme::ozzit_counts(&readme::visible(&markdown)).expect("Ozzit counts");
    let mut net = world_linked_from(functions, help, &markdown, &llms_text);
    assert_eq!(
        drift_with(&mut net, &markdown, &llms_text, llms::today_utc_days()),
        (0, String::new())
    );
    crate::releases::check_block(&markdown).expect("the Recent releases block");
}

#[test]
fn a_fact_whose_source_link_changed_is_drift() {
    let fact = &FACTS[0];
    let moved = format!("{}?croft-manor#{}", fact.url, fact.section);
    let markdown =
        fixture_readme("").replace(&format!("({})", fact_link(fact)), &format!("({moved})"));
    let (code, messages) = drift(&mut world(150, 5), &markdown);
    assert_eq!(code, 1);
    assert!(messages.contains(&format!("the README no longer links {}", fact_link(fact))));
}

#[test]
fn a_figure_kept_only_in_a_comment_is_drift() {
    let wording = FACTS[0].readme[0];
    let markdown = fixture_readme("").replace(wording, &format!("<!-- {wording} -->"));
    let (code, messages) = drift(&mut world(150, 5), &markdown);
    assert_eq!(code, 1);
    assert!(messages.contains(&format!("the README no longer says '{wording}'")));
}

#[test]
fn llms_txt_dead_link_missing_local_file_and_stale_date_are_drift() {
    let mut net = world(150, 5).script(LOST, vec![status(404, "")]);
    let llms_doc = fixture_llms(&format!(
        "- [Croft]({LOST}): dead.\n- [Gone]({OWN_RAW}CROFT.md): missing.\n"
    ));
    let (code, messages) = drift_with(
        &mut net,
        &fixture_readme(""),
        &llms_doc,
        days_from_civil(2027, 7, 2),
    );
    assert_eq!(code, 1);
    assert!(messages.contains(&format!("Dead link: {LOST}: HTTP 404")));
    assert!(messages.contains("CROFT.md: no such file in the repository"));
    assert!(messages.contains("stale date 'valid until 1 July 2027' has passed"));
}

#[test]
fn pr_local_own_raw_file_passes_even_when_remote_main_is_404() {
    let (outer, repo) = temp_repo("pr-local-raw-test");
    std::fs::write(repo.join("NEW_DOC.md"), "# New\n").unwrap();
    let new_url = format!("{OWN_RAW}NEW_DOC.md");
    let mut net = world_at(150, 5, &repo).script(&new_url, vec![status(404, "")]);
    let llms_doc = fixture_llms(&format!("- [New]({new_url}): added in PR.\n"));
    let report = run(&fixture_readme(""), &llms_doc, &repo, today(), &mut net);
    std::fs::remove_dir_all(&outer).unwrap();
    assert_eq!(report.exit_code(), 0, "{:?}", report.findings);
    assert!(!net.calls.iter().any(|u| u == &new_url));
}

#[test]
fn own_raw_absolute_and_parent_paths_outside_repo_are_rejected() {
    let (outer, repo) = temp_repo("own-raw-abs-test");
    let outside = outer.join("outside.md");
    std::fs::write(&outside, "# Outside\n").unwrap();
    let abs_posix = outside.to_string_lossy().replace('\\', "/");
    let abs_url = if abs_posix.starts_with('/') {
        format!("{OWN_RAW}{abs_posix}")
    } else {
        format!("{OWN_RAW}/{abs_posix}")
    };
    let parent_url = format!("{OWN_RAW}../outside.md");
    let llms_doc = fixture_llms(&format!(
        "- [Abs]({abs_url}): absolute.\n- [Parent]({parent_url}): traversal.\n"
    ));
    let mut net = world_at(150, 5, &repo);
    let report = run(&fixture_readme(""), &llms_doc, &repo, today(), &mut net);
    std::fs::remove_dir_all(&outer).unwrap();
    assert_eq!(report.exit_code(), 1);
    let messages: String = report
        .findings
        .iter()
        .map(|(_, m)| m.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(messages.contains(&format!(
        "Dead link: {abs_url}: no such file in the repository"
    )));
    assert!(messages.contains(&format!(
        "Dead link: {parent_url}: no such file in the repository"
    )));
    assert!(!net.calls.iter().any(|u| u == &abs_url || u == &parent_url));
}

#[test]
fn own_raw_symlink_escaping_repo_is_rejected() {
    let (outer, repo) = temp_repo("own-raw-symlink-test");
    let outside = outer.join("outside.md");
    std::fs::write(&outside, "# Outside\n").unwrap();
    let link = repo.join("escape.md");
    #[cfg(unix)]
    let created = std::os::unix::fs::symlink(&outside, &link);
    #[cfg(windows)]
    let created = std::os::windows::fs::symlink_file(&outside, &link);
    if let Err(err) = created {
        std::fs::remove_dir_all(&outer).unwrap();
        #[cfg(windows)]
        if err.raw_os_error() == Some(1314) {
            return;
        }
        panic!("could not create test symlink: {err}");
    }
    let escape_url = format!("{OWN_RAW}escape.md");
    let llms_doc = fixture_llms(&format!("- [Escape]({escape_url}): symlink.\n"));
    let mut net = world_at(150, 5, &repo);
    let report = run(&fixture_readme(""), &llms_doc, &repo, today(), &mut net);
    std::fs::remove_dir_all(&outer).unwrap();
    assert_eq!(report.exit_code(), 1);
    assert!(report.findings.iter().any(|(_, m)| {
        m.contains(&format!(
            "Dead link: {escape_url}: no such file in the repository"
        ))
    }));
    assert!(!net.calls.iter().any(|u| u == &escape_url));
}

#[test]
fn resolve_repo_file_handles_empty_root_as_current_directory() {
    assert!(super::resolve_repo_file(Path::new(""), "Cargo.toml").is_some());
    assert!(super::resolve_repo_file(Path::new(""), "../Cargo.toml").is_none());
}

#[test]
fn other_schemes_are_skipped_and_a_same_page_anchor_needs_a_heading() {
    let readme = fixture_readme(
        "[mail](mailto:someone@example.test)\n\n## Croft Manor\n\n[here](#croft-manor)",
    );
    assert_eq!(drift(&mut world(150, 5), &readme), (0, String::new()));
    let (code, messages) = drift(&mut world(150, 5), &fixture_readme("[lost](#croft-manor)"));
    assert_eq!(
        (code, messages),
        (
            1,
            "Missing anchor: #croft-manor: no such heading".to_owned()
        )
    );
}

#[test]
fn ozzit_sources_that_fail_or_change_shape_are_drift() {
    let release_csv = ozzit_functions_csv("v9.9.9");
    let unstated = fixture_readme("").replace(
        "150 native Excel LAMBDA functions plus 5 help tables",
        "Excel functions",
    );
    let cases: [(Fake, String, &str); 5] = [
        (world(150, 5), unstated, "Ozzit: the README no longer says"),
        (
            world(150, 5).script(OZZIT_LATEST_RELEASE, vec![status(404, "")]),
            fixture_readme(""),
            "Ozzit's latest release: https://api.github.com/",
        ),
        (
            world(150, 5).ok(OZZIT_LATEST_RELEASE, "{}"),
            fixture_readme(""),
            "Ozzit: the latest release has no tag_name",
        ),
        (
            world(150, 5).script(&release_csv, vec![status(404, "")]),
            fixture_readme(""),
            "Ozzit's functions.csv: ",
        ),
        (
            world(150, 5).ok(&release_csv, "name,module\n"),
            fixture_readme(""),
            "Ozzit: v9.9.9: functions.csv starts with",
        ),
    ];
    for (mut net, readme, expected) in cases {
        let (code, messages) = drift(&mut net, &readme);
        assert_eq!(code, 1, "{expected}");
        assert!(messages.contains(expected), "{expected}: {messages}");
    }
}

#[test]
fn a_fact_page_that_fails_or_lost_its_section_is_a_finding() {
    let fact = &FACTS[0];
    let mut down = world(150, 5).script(fact.url, vec![status(503, "")]);
    let (code, messages) = drift(&mut down, &fixture_readme(""));
    assert_eq!(code, 2);
    assert!(messages.contains(&format!("{}: {}: HTTP 503", fact.name, fact.url)));

    let mut moved = world(150, 5).ok(fact.url, "<body><p>Moved.</p></body>");
    let (code, messages) = drift(&mut moved, &fixture_readme(""));
    assert_eq!(code, 1);
    assert!(messages.contains(&format!("{}: {} not found", fact.name, fact_link(fact))));
}

#[test]
fn demo_verification_failures_classify_transient_and_drift() {
    let mut transient = world(150, 5).script(
        "https://api.github.com/repos/ryanduguid/demo-repo",
        vec![status(503, "")],
    );
    let (code, messages) = drift(&mut transient, &fixture_readme(""));
    assert_eq!(code, 2);
    assert!(messages.contains("Demo repository check:"));

    let mut moved = world(150, 5).ok(
        "https://api.github.com/repos/ryanduguid/demo-repo/commits/main",
        r#"{"commit": {"committer": {"date": "2026-12-01T01:00:00Z"}}}"#,
    );
    let (code, messages) = drift(&mut moved, &fixture_readme(""));
    assert_eq!(code, 1);
    assert!(messages.contains("Demo verification: README.md says"));
}

#[test]
fn verified_tests_drift_is_reported() {
    let stale = fixture_readme("").replace("passing across", "failing across");
    let (code, messages) = drift(&mut world(150, 5), &stale);
    assert_eq!(code, 1);
    assert!(messages.contains("verified tests: README.md says"));
}

#[test]
fn review_gate_record_drift_and_transient_failures_are_reported() {
    let mut down = world(150, 5).script(REVIEW_GATE_RECORD, vec![status(503, "")]);
    let (code, messages) = drift(&mut down, &fixture_readme(""));
    assert_eq!(code, 2);
    assert!(messages.contains("Workpaper Review Gate record:"));

    let mut bad = world(150, 5).ok(REVIEW_GATE_RECORD, "not a record");
    let (code, messages) = drift(&mut bad, &fixture_readme(""));
    assert_eq!(code, 1);
    assert!(messages.contains("Workpaper Review Gate: record.txt is missing"));

    let bumped_record = SAMPLE_REVIEW_GATE_RECORD.replace("v1.5.0", "v1.6.0");
    let mut bumped = world(150, 5).ok(REVIEW_GATE_RECORD, &bumped_record);
    let (code, messages) = drift(&mut bumped, &fixture_readme(""));
    assert_eq!(code, 1);
    assert!(messages.contains("README.md does not say 'Workpaper Review Gate v1.6.0'"));
    assert!(messages.contains("llms.txt does not say 'Workpaper Review Gate v1.6.0'"));
}

#[test]
fn forks_check_reports_transient_and_drift_failures() {
    let repos_url = "https://api.github.com/users/ryanduguid/repos?type=owner&per_page=100&page=1";
    let mut down = world(150, 5).script(repos_url, vec![status(503, "")]);
    let (code, messages) = drift(&mut down, &fixture_readme(""));
    assert_eq!(code, 2);
    assert!(messages.contains("FORKS.md check:"));

    let mut drifted = world(150, 5).ok(repos_url, "[]");
    let (code, messages) = drift(&mut drifted, &fixture_readme(""));
    assert_eq!(code, 1);
    assert!(messages.contains("FORKS.md: listed fork(s) no longer public:"));
}

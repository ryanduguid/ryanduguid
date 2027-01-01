use super::{PR_A_HTML, PR_B_HTML, matching_net, sample_forks_md};
use crate::forks::{check, compare, live_state, parse_document};
use crate::tests::scratch;
use std::fs;

const TOTAL_DRIFT_CASES: [(&str, &str, &str); 7] = [
    (
        "2 public contribution forks",
        "3 public contribution forks",
        "headline public contribution forks total says 3; parsed rows give 2",
    ),
    (
        "2 open upstream pull requests",
        "4 open upstream pull requests",
        "headline open upstream pull requests total says 4; parsed rows give 2",
    ),
    (
        "One fork held",
        "Two forks held",
        "Active forks count says 2; parsed rows give 1",
    ),
    (
        "1 open upstream pull request.",
        "3 open upstream pull requests.",
        "Active forks open pull requests total says 3; parsed rows give 1",
    ),
    (
        "other 1 fork",
        "other 5 forks",
        "Active forks inactive-fork cross-reference says 5; parsed rows give 1",
    ),
    (
        "The other 1 open pull request",
        "The other 3 open pull requests",
        "Open pull requests from upstream branches total says 3; parsed rows give 1",
    ),
    (
        "Review this 1 fork",
        "Review these 4 forks",
        "Forks with no open contribution count says 4; parsed rows give 1",
    ),
];

#[test]
fn compare_rejects_mismatched_totals() {
    let live = live_state(&mut matching_net()).expect("live fixture state");
    let baseline = sample_forks_md();
    for (from, to, expected) in TOTAL_DRIFT_CASES {
        let doc = parse_document(&baseline.replacen(from, to, 1)).expect("parse mutated totals");
        assert_eq!(
            compare(&doc, &live),
            vec![format!("FORKS.md: {expected}")],
            "{from} -> {to}"
        );
    }
}

#[test]
fn compare_rejects_malformed_numbers_and_plural_drift() {
    let live = live_state(&mut matching_net()).expect("live fixture state");
    let baseline = sample_forks_md();
    for bad in [
        "+2 public contribution forks",
        "002 public contribution forks",
        "1.2 public contribution forks",
        "1,002 public contribution forks",
        "1 2 public contribution forks",
        "2 public contribution fork",
        "1 public contribution forks",
    ] {
        let doc = parse_document(&baseline.replacen("2 public contribution forks", bad, 1))
            .expect("parse malformed count");
        assert_eq!(
            compare(&doc, &live),
            vec!["FORKS.md: missing headline public contribution forks total (parsed rows give 2)"],
            "must reject {bad}"
        );
    }
}

#[test]
fn compare_rejects_cross_sentence_and_compound_totals() {
    let live = live_state(&mut matching_net()).expect("live fixture state");
    // Sentence/wrapper boundaries block pairing across punctuation, `)` or `(`,
    // unhyphenated compound words are rejected, and an earlier `## ` stops intro.
    let cross_sentence = sample_forks_md()
        .replacen("One fork held", "On 30 December (2026) forks held", 1)
        .replacen(
            "Review this 1 fork",
            "Updated 2026 [(forks listed below)](#note)",
            1,
        )
        .replacen(
            "1 open upstream pull request.",
            "Twenty one open upstream pull requests.",
            1,
        )
        .replacen(
            "This account had 2 public contribution forks",
            "## Summary\n\nThis account had 2 public contribution forks",
            1,
        );
    let doc = parse_document(&cross_sentence).expect("parse cross-sentence");
    let findings = compare(&doc, &live);
    for expected in [
        "missing headline public contribution forks total",
        "missing Active forks count",
        "missing Active forks open pull requests total",
        "missing Forks with no open contribution count",
    ] {
        assert!(
            findings.iter().any(|m| m.contains(expected)),
            "{expected}: {findings:?}"
        );
    }
}

#[test]
fn parse_totals_accepts_no_other_forks_wrappers_and_strips_link_targets() {
    let mut doc_text = sample_forks_md()
        .replacen(
            "2 open upstream pull requests on 30 December 2026.",
            "(2 open upstream pull requests).",
            1,
        )
        .replacen(
            "The [other 1 fork](#forks-with-no-open-contribution) had none.",
            "No other forks.",
            1,
        )
        .replacen(
            "Review this 1 fork under the [retention rule](#retention-rule)",
            "Review this 1 fork under the [retention rule](https://example.test/99/forks) [unclosed](#note",
            1,
        );
    let doc = parse_document(&doc_text).expect("parse no other forks");
    assert_eq!(doc.totals.open_prs, Some(2));
    assert_eq!(doc.totals.active_other_forks, Some(0));
    assert_eq!(doc.totals.inactive_forks, Some(1));
    // Verify `No other forks` and digit `0` pass cleanly when inactive_forks is 0.
    let idle_row = "| [idle](https://github.com/ryanduguid/idle) \
        | [upstream/idle](https://github.com/upstream/idle) | Merged |\n";
    doc_text = doc_text
        .replacen(
            "2 public contribution forks",
            "1 public contribution fork",
            1,
        )
        .replacen("Review this 1 fork", "Review 0 forks", 1)
        .replacen(idle_row, "", 1);
    let zero_doc = parse_document(&doc_text).expect("parse zero inactive");
    let mut live = live_state(&mut matching_net()).expect("live state");
    live.forks.remove("idle");
    assert!(
        compare(&zero_doc, &live).is_empty(),
        "{:?}",
        compare(&zero_doc, &live)
    );
}

#[test]
fn compare_rejects_missing_hidden_and_ambiguous_totals() {
    let live = live_state(&mut matching_net()).expect("live fixture state");
    let table_only = format!(
        "# Contribution forks\n\n\
<!-- 2 public contribution forks and 2 open upstream pull requests -->\n\n\
## Active forks\n\n\
| Fork | Upstream | Open contributions |\n\
| --- | --- | --- |\n\
| [demo](https://github.com/ryanduguid/demo) | [upstream/demo](https://github.com/upstream/demo) | [#1]({PR_A_HTML}) |\n\n\
## Open pull requests from upstream branches\n\n\
| Upstream | Open contributions |\n\
| --- | --- | --- |\n\
| [upstream/main](https://github.com/upstream/main) | [#9]({PR_B_HTML}) |\n\n\
## Forks with no open contribution\n\n\
| Fork | Upstream | Notes |\n\
| --- | --- | --- |\n\
| [idle](https://github.com/ryanduguid/idle) | [upstream/idle](https://github.com/upstream/idle) | Merged |\n"
    );
    let doc = parse_document(&table_only).expect("parse table-only FORKS.md");
    let findings = compare(&doc, &live);
    assert_eq!(
        findings.len(),
        7,
        "all 7 missing totals must be reported: {findings:?}"
    );

    let ambiguous = sample_forks_md()
        .replacen(
            "2 public contribution forks",
            "2 public contribution forks and 3 public contribution forks",
            1,
        )
        .replacen("One fork held", "Twenty-zero forks held", 1);
    let doc = parse_document(&ambiguous).expect("parse ambiguous FORKS.md");
    let findings = compare(&doc, &live);
    assert_eq!(
        findings,
        vec![
            "FORKS.md: missing headline public contribution forks total (parsed rows give 2)",
            "FORKS.md: missing Active forks count (parsed rows give 1)",
        ],
        "ambiguous or invalid totals must be flagged"
    );
}

#[test]
fn check_rejects_stale_totals_and_word_counts_in_forks_file() {
    let dir = scratch("forks-stale-totals");
    let stale = sample_forks_md()
        .replacen(
            "2 open upstream pull requests",
            "42 open upstream pull requests",
            1,
        )
        .replacen("One fork held", "Twenty-one forks held", 1)
        .replacen(
            "The other 1 open pull request",
            "The other Twenty open pull requests",
            1,
        )
        .replacen("Review this 1 fork", "Review No forks", 1);
    fs::write(dir.join("FORKS.md"), stale).expect("write stale FORKS.md");
    let issues = check(&dir, &mut matching_net()).expect_err("stale totals must fail check");
    let combined = issues
        .iter()
        .map(|issue| issue.message.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for expected in [
        "headline open upstream pull requests total says 42; parsed rows give 2",
        "Active forks count says 21; parsed rows give 1",
        "Open pull requests from upstream branches total says 20; parsed rows give 1",
        "Forks with no open contribution count says 0; parsed rows give 1",
    ] {
        assert!(combined.contains(expected), "{expected}: {combined}");
    }
    fs::remove_dir_all(&dir).expect("clean scratch dir");
}

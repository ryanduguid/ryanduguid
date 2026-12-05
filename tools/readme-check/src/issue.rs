//! `readme-check issue <status> <run URL> <report> [<earlier report> <earlier report>]`
//! prints the body of the tracking issue that readme-check.yml keeps on main,
//! or nothing when the issue is to be left as it is.
//!
//! `<status>` is the check's exit code and `<report>` its output in this run;
//! the earlier reports are those of the 2 runs on main before it. A source that
//! is inconclusive in all 3 counts as drift. Exit 0 once the body (or nothing)
//! is printed, 1 when an argument is missing or a report cannot be read.

use std::collections::BTreeSet;
use std::io::Write;

const INTRO: &str = "The README check found statements that no longer match their sources.\n\
Fix README.md, llms.txt, the source or tools/readme-check/src/facts.rs, then dispatch readme-check.yml on main; a clean run closes this issue.\n";

/// Reads the reports named in `args` and prints the body to `out`.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let [status, run_url, report, earlier @ ..] = args else {
        let _ = writeln!(
            err,
            "readme-check issue: usage: readme-check issue <status> <run URL> <report> [<earlier report>...]"
        );
        return 1;
    };
    let texts = std::iter::once(report)
        .chain(earlier)
        .map(|path| std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}")))
        .collect::<Result<Vec<_>, _>>();
    match texts {
        Ok(texts) => {
            let _ = write!(out, "{}", body(status, run_url, &texts[0], &texts[1..]));
            0
        }
        Err(why) => {
            let _ = writeln!(err, "readme-check issue: {why}");
            1
        }
    }
}

/// The issue body, or empty for a clean run and for an inconclusive one in
/// which no source has been unreadable 3 runs in a row.
fn body(status: &str, run_url: &str, report: &str, earlier: &[String]) -> String {
    let streak = streak(report, earlier);
    if status == "0" || (status == "2" && streak.is_empty()) {
        return String::new();
    }
    let mut body = format!("{INTRO}\n");
    for line in report
        .split('\n')
        .filter(|line| line.starts_with("DRIFT: ") || line.starts_with("INCONCLUSIVE: "))
    {
        body.push_str(&format!("- {line}\n"));
    }
    if !streak.is_empty() {
        body.push_str("\nUnreadable in this run and the 2 runs before it, so treated as drift:\n");
        for source in &streak {
            body.push_str(&format!("- {source}\n"));
        }
    }
    body.push_str(&format!("\nLast checked: {run_url}\n"));
    body
}

/// The sources inconclusive in `report` and in each earlier report, in byte
/// order; none unless there are exactly 2 earlier reports.
fn streak<'a>(report: &'a str, earlier: &[String]) -> BTreeSet<&'a str> {
    if earlier.len() != 2 {
        return BTreeSet::new();
    }
    let mut streak = sources(report);
    for text in earlier {
        let theirs = sources(text);
        streak.retain(|source| theirs.contains(source));
    }
    streak
}

fn sources(report: &str) -> BTreeSet<&str> {
    report
        .split('\n')
        .filter_map(|line| source(line.strip_prefix("INCONCLUSIVE: ")?))
        .collect()
}

/// The check and URL that key an inconclusive finding, as
/// `sed -E 's/^INCONCLUSIVE: (.+ [^ ]+): .*$/\1/'` reads them: the longest
/// text before a `": "` that ends in a word after a space.
fn source(finding: &str) -> Option<&str> {
    finding
        .rmatch_indices(": ")
        .map(|(end, _)| &finding[..end])
        .find(|key| matches!(key.rfind(' '), Some(space) if space > 0 && space + 1 < key.len()))
}

#[cfg(test)]
mod tests {
    use super::{body, run, source};
    use std::path::Path;

    const URL: &str = "https://github.com/o/r/actions/runs/1";
    const SLOW: &str = "INCONCLUSIVE: Dead link: https://slow.example: HTTP 503";
    const GONE: &str = "INCONCLUSIVE: Dead link: https://gone.example: timed out";
    const DRIFT: &str = "DRIFT: Ozzit: the README no longer says 12 functions";

    fn earlier(reports: &[&str]) -> Vec<String> {
        reports.iter().map(|text| (*text).to_owned()).collect()
    }

    fn intro() -> &'static str {
        super::INTRO
    }

    #[test]
    fn a_source_is_the_text_before_the_last_colon_after_a_word() {
        let cases = [
            (
                "Dead link: https://slow.example: HTTP 503",
                Some("Dead link: https://slow.example"),
            ),
            ("a b: c: d e: f", Some("a b: c: d e")),
            ("a b: ", Some("a b")),
            ("a b:c", None),
            ("ab: c", None),
            (" b: c", None),
            ("a : c", None),
            ("", None),
        ];
        for (finding, key) in cases {
            assert_eq!(source(finding), key, "{finding}");
        }
    }

    #[test]
    fn a_clean_run_has_no_body() {
        assert_eq!(body("0", URL, DRIFT, &earlier(&[DRIFT, DRIFT])), "");
    }

    #[test]
    fn drift_lists_each_finding_and_the_run() {
        let report = format!("{DRIFT}\n{SLOW}\nChecked: links\n");
        let want = format!("{}\n- {DRIFT}\n- {SLOW}\n\nLast checked: {URL}\n", intro());
        assert_eq!(body("1", URL, &report, &[]), want);
    }

    #[test]
    fn an_inconclusive_run_without_a_streak_leaves_the_issue() {
        let report = format!("{SLOW}\n{GONE}\n");
        // Fewer than 2 earlier reports, or one without the source, breaks the streak.
        assert_eq!(body("2", URL, &report, &earlier(&[&report])), "");
        assert_eq!(body("2", URL, &report, &earlier(&[&report, ""])), "");
        assert_eq!(body("2", URL, SLOW, &earlier(&[SLOW, GONE])), "");
    }

    #[test]
    fn a_source_inconclusive_3_runs_in_a_row_counts_as_drift() {
        let report = format!("{SLOW}\n{GONE}\n");
        let want = format!(
            "{}\n- {SLOW}\n- {GONE}\n\nUnreadable in this run and the 2 runs before it, so treated as drift:\n\
             - Dead link: https://gone.example\n\nLast checked: {URL}\n",
            intro()
        );
        assert_eq!(body("2", URL, &report, &earlier(&[&report, GONE])), want);
        // Drift with a streak lists both.
        let drift = format!("{DRIFT}\n{report}");
        assert!(
            body("1", URL, &drift, &earlier(&[GONE, GONE]))
                .contains("so treated as drift:\n- Dead link: https://gone.example\n")
        );
    }

    #[test]
    fn the_streak_is_sorted_and_unique() {
        let report = format!("{SLOW}\n{GONE}\n{SLOW}\n");
        let list = body("2", URL, &report, &earlier(&[&report, &report]));
        assert!(list.ends_with(
            "drift:\n- Dead link: https://gone.example\n- Dead link: https://slow.example\n\nLast checked: https://github.com/o/r/actions/runs/1\n"
        ));
    }

    fn outcome(args: &[&str]) -> (i32, String, String) {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, &mut out, &mut err);
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
        (code, text(out), text(err))
    }

    #[test]
    fn run_reads_the_reports_it_is_given() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("issue-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let report = dir.join("report.txt");
        std::fs::write(&report, format!("{DRIFT}\n")).unwrap();
        let report = report.to_str().unwrap();

        let (code, out, err) = outcome(&["1", URL, report]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert_eq!(
            out,
            format!("{}\n- {DRIFT}\n\nLast checked: {URL}\n", intro())
        );

        let missing = dir.join("missing.txt");
        let (code, out, err) = outcome(&["1", URL, report, missing.to_str().unwrap()]);
        assert_eq!((code, out.as_str()), (1, ""));
        assert!(
            err.starts_with("readme-check issue: ") && err.contains("missing.txt"),
            "{err}"
        );

        let (code, out, err) = outcome(&["1", URL]);
        assert_eq!((code, out.as_str()), (1, ""));
        assert!(err.contains("usage: readme-check issue"), "{err}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

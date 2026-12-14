//! The verified automated test count block under `## Flagship tools by domain`
//! in `README.md`, sourced from `tools/readme-check/verified-tests.json`.
//!
//! `readme-check verified-tests` validates the data file, checks that its
//! repositories match the flagship repositories linked under
//! `## Flagship tools by domain`, and rewrites only the lines between `START`
//! and `END`. Any failure leaves `README.md` untouched.

use crate::check::OWN_BLOB;
use crate::readme;
use crate::releases::{OWNER, parse_date, safe_name, split_markers};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;

pub const DATA_PATH: &str = "tools/readme-check/verified-tests.json";
pub const START: &str = "<!-- verified-tests:start -->";
pub const END: &str = "<!-- verified-tests:end -->";
const FLAGSHIP_HEADING: &str = "## Flagship tools by domain";
const OWN_REPO_PREFIX: &str = "https://github.com/ryanduguid/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub total: u64,
    pub repositories: Vec<String>,
    pub verified_date: String,
}

/// Formats `n` with ASCII thousands commas (for example, `14404` -> `"14,404"`).
pub fn format_count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Formats the generated verified-tests summary line inside `START..END`.
pub fn line(total: u64, repo_count: usize, date: &str) -> String {
    let (scope, run_phrase) = if repo_count == 1 {
        (
            "1 flagship repository".to_owned(),
            "its latest `main` CI run",
        )
    } else {
        (
            format!("all {repo_count} flagship repositories"),
            "their latest `main` CI runs",
        )
    };
    format!(
        "Verified automated tests: {} passing across {scope} (verified {date} against {run_phrase}; [source counts]({OWN_BLOB}{DATA_PATH})).",
        format_count(total)
    )
}

/// Reads and validates `tools/readme-check/verified-tests.json` under `root`.
pub fn read_summary(root: &Path) -> Result<Summary, String> {
    let path = root.join(DATA_PATH);
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("verified tests: {}: {e}", path.display()))?;
    parse_summary(&raw)
}

/// Parses and validates the JSON contents of `verified-tests.json`.
pub fn parse_summary(json_text: &str) -> Result<Summary, String> {
    let data: Value = serde_json::from_str(json_text)
        .map_err(|e| format!("verified tests: invalid JSON: {e}"))?;
    let verified_date = data["verified_date"]
        .as_str()
        .filter(|d| parse_date(d).is_some())
        .ok_or_else(|| "verified tests: missing or invalid verified_date".to_owned())?
        .to_owned();
    let entries = data["repositories"]
        .as_array()
        .filter(|arr| !arr.is_empty())
        .ok_or_else(|| "verified tests: repositories must be a non-empty list".to_owned())?;
    let mut seen = HashSet::new();
    let mut repositories = Vec::with_capacity(entries.len());
    let mut total: u64 = 0;
    for entry in entries {
        let (name, tests) = parse_entry(entry)?;
        if !seen.insert(name.clone()) {
            return Err(format!("verified tests: duplicate repository '{name}'"));
        }
        total = total
            .checked_add(tests)
            .ok_or_else(|| "verified tests: total count overflow".to_owned())?;
        repositories.push(name);
    }
    Ok(Summary {
        total,
        repositories,
        verified_date,
    })
}

fn parse_entry(entry: &Value) -> Result<(String, u64), String> {
    let name = entry["name"]
        .as_str()
        .filter(|n| !n.is_empty() && n.chars().all(safe_name))
        .ok_or_else(|| "verified tests: repository entry has invalid name".to_owned())?;
    let tests = entry["tests"]
        .as_u64()
        .filter(|&n| n > 0)
        .ok_or_else(|| format!("verified tests: {name}: tests must be a positive integer"))?;
    if entry["commit"]
        .as_str()
        .is_none_or(|c| !(7..=40).contains(&c.len()) || !c.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err(format!(
            "verified tests: {name}: commit must be a 7-40 hex SHA"
        ));
    }
    let prefix = format!("https://github.com/{OWNER}/{name}/actions/runs/");
    let run = entry["workflow_run"]
        .as_str()
        .and_then(|u| u.strip_prefix(&prefix))
        .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()));
    if run.is_none() {
        return Err(format!(
            "verified tests: {name}: workflow_run must start with {prefix}<run-id>"
        ));
    }
    Ok((name.to_owned(), tests))
}

/// Extracts the section slice starting at `## Flagship tools by domain`
/// through the line before the next `## ` heading.
fn flagship_section(markdown: &str) -> Result<&str, String> {
    let mut at = 0;
    let mut start = None;
    for raw in markdown.split_inclusive('\n') {
        let trimmed = raw.trim_end_matches(['\r', '\n']);
        if let Some(begin) = start {
            if trimmed.starts_with("## ") || trimmed == "##" {
                return Ok(&markdown[begin..at]);
            }
        } else if trimmed == FLAGSHIP_HEADING {
            start = Some(at);
        }
        at += raw.len();
    }
    start
        .map(|begin| &markdown[begin..])
        .ok_or_else(|| format!("verified tests: README.md has no '{FLAGSHIP_HEADING}' section"))
}

/// Lists unique `ryanduguid` flagship repository names linked from
/// `## Flagship tools by domain`.
pub fn linked_flagships(markdown: &str) -> Result<Vec<String>, String> {
    let shown = readme::visible(markdown);
    let section = flagship_section(&shown)?;
    let mut repos = Vec::new();
    let mut seen = HashSet::new();
    for target in readme::links(section) {
        let Some(rest) = target.strip_prefix(OWN_REPO_PREFIX) else {
            continue;
        };
        let repo = rest.split(['/', '#']).next().unwrap_or_default();
        if repo.is_empty() || repo == OWNER || !repo.chars().all(safe_name) {
            continue;
        }
        if seen.insert(repo.to_owned()) {
            repos.push(repo.to_owned());
        }
    }
    if repos.is_empty() {
        return Err(format!(
            "verified tests: '{FLAGSHIP_HEADING}' links no ryanduguid repositories"
        ));
    }
    Ok(repos)
}

fn check_repo_match(flagships: &[String], data_repos: &[String]) -> Result<(), String> {
    let fset: HashSet<&str> = flagships.iter().map(String::as_str).collect();
    let dset: HashSet<&str> = data_repos.iter().map(String::as_str).collect();
    if fset != dset {
        return Err(format!(
            "verified tests: {DATA_PATH} repositories ({data_repos:?}) do not match '{FLAGSHIP_HEADING}' ({flagships:?})"
        ));
    }
    Ok(())
}

struct Prepared<'a> {
    summary: Summary,
    before: &'a str,
    inner: &'a str,
    after: &'a str,
    expected: String,
}

fn prepare<'a>(markdown: &'a str, root: &Path) -> Result<Prepared<'a>, String> {
    let summary = read_summary(root)?;
    let flagships = linked_flagships(markdown)?;
    check_repo_match(&flagships, &summary.repositories)?;
    let section = flagship_section(markdown)?;
    let missing =
        format!("verified tests: '{FLAGSHIP_HEADING}' must hold {START} and {END} once each");
    split_markers(section, START, END, &missing)?;
    let (before, inner, after) = split_markers(markdown, START, END, &missing)?;
    let expected = line(
        summary.total,
        summary.repositories.len(),
        &summary.verified_date,
    );
    Ok(Prepared {
        summary,
        before,
        inner,
        after,
        expected,
    })
}

/// Rebuilds the `START..END` block in `markdown` from `verified-tests.json`.
pub fn update(markdown: &str, root: &Path) -> Result<String, String> {
    let p = prepare(markdown, root)?;
    Ok(format!(
        "{}{START}\n\n{}\n\n{END}{}",
        p.before, p.expected, p.after
    ))
}

/// Verifies that `README.md`'s committed verified-tests block matches
/// `tools/readme-check/verified-tests.json` and `## Flagship tools by domain`.
pub fn check(markdown: &str, root: &Path) -> Result<Summary, String> {
    let p = prepare(markdown, root)?;
    let lines: Vec<&str> = p
        .inner
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let [only] = lines.as_slice() else {
        return Err("verified tests: block must contain exactly one line".into());
    };
    if *only != p.expected {
        return Err(format!(
            "verified tests: README.md says '{only}'; {DATA_PATH} produces '{}'",
            p.expected
        ));
    }
    Ok(p.summary)
}

#[cfg(test)]
mod tests {
    use super::{
        DATA_PATH, END, START, check, format_count, line, linked_flagships, parse_summary, update,
    };
    use crate::tests::scratch;
    use std::fs;
    use std::path::Path;

    fn write_data(root: &Path, json: &str) {
        let path = root.join(DATA_PATH);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, json).unwrap();
    }

    fn sample_json(date: &str, entries: &[(&str, u64)]) -> String {
        let items: Vec<String> = entries
            .iter()
            .map(|(name, tests)| {
                format!(
                    r#"{{"name":"{name}","tests":{tests},"commit":"abcdef12","workflow_run":"https://github.com/ryanduguid/{name}/actions/runs/12345"}}"#
                )
            })
            .collect();
        format!(
            r#"{{"verified_date":"{date}","repositories":[{}]}}"#,
            items.join(",")
        )
    }

    fn sample_readme(repos: &[&str], inner: &str) -> String {
        let links: Vec<String> = repos
            .iter()
            .map(|r| format!("[{r}](https://github.com/ryanduguid/{r})"))
            .collect();
        format!(
            "# Me\n\n## Flagship tools by domain\n\n{}\n\n{START}\n\n{inner}\n\n{END}\n\n## Next\n",
            links.join(", ")
        )
    }

    #[test]
    fn format_count_adds_thousands_commas() {
        assert_eq!(format_count(7), "7");
        assert_eq!(format_count(999), "999");
        assert_eq!(format_count(1000), "1,000");
        assert_eq!(format_count(14_404), "14,404");
        assert_eq!(format_count(1_234_567), "1,234,567");
    }

    #[test]
    fn update_and_check_round_trip_for_single_and_multiple_repos() {
        let dir = scratch("verified-tests-roundtrip");
        write_data(
            &dir,
            &sample_json("14 December 2026", &[("Ozzit", 1210), ("DrDebits", 723)]),
        );
        let doc = sample_readme(&["Ozzit", "DrDebits"], "old");
        let updated = update(&doc, &dir).unwrap();
        assert!(updated.contains("1,933 passing across all 2 flagship repositories"));
        let summary = check(&updated, &dir).unwrap();
        assert_eq!(summary.total, 1933);
        assert_eq!(summary.verified_date, "14 December 2026");
        assert_eq!(update(&updated, &dir).unwrap(), updated);

        // Single repository uses singular phrasing.
        write_data(&dir, &sample_json("14 December 2026", &[("Ozzit", 1210)]));
        let one = sample_readme(&["Ozzit"], "old");
        let one_updated = update(&one, &dir).unwrap();
        assert!(one_updated.contains(
            "1,210 passing across 1 flagship repository (verified 14 December 2026 against its latest `main` CI run"
        ));
        assert_eq!(check(&one_updated, &dir).unwrap().total, 1210);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn parse_summary_rejects_malformed_data() {
        let bad_cases = [
            "not json".to_owned(),
            r#"{"verified_date":"31 November 2026","repositories":[]}"#.to_owned(),
            r#"{"verified_date":"14 December 2026","repositories":[]}"#.to_owned(),
            r#"{"verified_date":"14 December 2026","repositories":[{"name":"bad/name","tests":1,"commit":"abcdef1","workflow_run":"https://github.com/ryanduguid/bad/actions/runs/1"}]}"#.to_owned(),
            r#"{"verified_date":"14 December 2026","repositories":[{"name":"Ozzit","tests":0,"commit":"abcdef1","workflow_run":"https://github.com/ryanduguid/Ozzit/actions/runs/1"}]}"#.to_owned(),
            r#"{"verified_date":"14 December 2026","repositories":[{"name":"Ozzit","tests":1,"commit":"short","workflow_run":"https://github.com/ryanduguid/Ozzit/actions/runs/1"}]}"#.to_owned(),
            r#"{"verified_date":"14 December 2026","repositories":[{"name":"Ozzit","tests":1,"commit":"abcdef1","workflow_run":"https://example.test/runs/1"}]}"#.to_owned(),
            r#"{"verified_date":"14 December 2026","repositories":[{"name":"Ozzit","tests":1,"commit":"abcdef1","workflow_run":"https://github.com/ryanduguid/Ozzit/actions/runs/abc"}]}"#.to_owned(),
            sample_json("14 December 2026", &[("Ozzit", 1), ("Ozzit", 2)]),
            sample_json("14 December 2026", &[("Ozzit", u64::MAX), ("DrDebits", 1)]),
        ];
        for bad in bad_cases {
            assert!(parse_summary(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn linked_flagships_filters_non_flagship_links_and_handles_end_of_file() {
        let md = "## Flagship tools by domain\n\n\
            [site](https://duguid.com.au/) [self](https://github.com/ryanduguid/ryanduguid) \
            [bad](https://github.com/ryanduguid/bad!name) \
            [Ozzit](https://github.com/ryanduguid/Ozzit) \
            [again](https://github.com/ryanduguid/Ozzit#top)\n";
        assert_eq!(linked_flagships(md).unwrap(), ["Ozzit"]);
        assert!(linked_flagships("# Me\n").is_err());
        assert!(linked_flagships("## Flagship tools by domain\n\nNo links.\n").is_err());
    }

    #[test]
    fn check_and_update_reject_missing_file_mismatch_and_drift() {
        let dir = scratch("verified-tests-errors");
        let doc = sample_readme(&["Ozzit"], &line(10, 1, "14 December 2026"));
        // Missing data file.
        assert!(check(&doc, &dir).is_err());
        assert!(update(&doc, &dir).is_err());

        // Mismatched repository set.
        write_data(&dir, &sample_json("14 December 2026", &[("DrDebits", 10)]));
        assert!(check(&doc, &dir).is_err());
        assert!(update(&doc, &dir).is_err());

        // Matching data, but malformed/drifted README blocks.
        write_data(&dir, &sample_json("14 December 2026", &[("Ozzit", 10)]));
        let no_markers =
            "## Flagship tools by domain\n\n[Ozzit](https://github.com/ryanduguid/Ozzit)\n";
        assert!(check(no_markers, &dir).is_err());
        assert!(update(no_markers, &dir).is_err());

        let empty_block = sample_readme(&["Ozzit"], "");
        assert!(check(&empty_block, &dir).is_err());

        let stale_block = sample_readme(&["Ozzit"], &line(9, 1, "14 December 2026"));
        assert!(check(&stale_block, &dir).is_err());

        let outside = format!(
            "# Me\n\n{START}\n\n{}\n\n{END}\n\n## Flagship tools by domain\n\n[Ozzit](https://github.com/ryanduguid/Ozzit)\n",
            line(10, 1, "14 December 2026")
        );
        assert!(check(&outside, &dir).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}

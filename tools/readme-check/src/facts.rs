//! Figures the README quotes from the website. Each fact names the README's
//! wording and the wording the section its link points to must still show.
//! When a figure changes on purpose, change it in the README, on the site and
//! here.

pub struct Fact {
    pub name: &'static str,
    pub readme: &'static [&'static str],
    pub url: &'static str,
    pub section: &'static str,
    pub page: &'static [&'static str],
}

pub const FACTS: &[Fact] = &[Fact {
    name: "Xero certificate expiry",
    readme: &["valid until 1 July 2027"],
    url: "https://duguid.com.au/evidence/",
    section: "xero-certification",
    page: &["Valid until 1 July 2027"],
}];

pub const OZZIT_LATEST_RELEASE: &str =
    "https://api.github.com/repos/ryanduguid/Ozzit/releases/latest";

pub const CALCULATORS_PAGE: &str = "https://duguid.com.au/tools/business-calculators/";

pub const REVIEW_GATE_RECORD: &str = "https://duguid.com.au/assets/examples/review-gate/record.txt";
pub const REVIEW_GATE_PAGE: &str =
    "https://duguid.com.au/tools/workpaper-review-gate/#worked-example";

pub fn review_gate_repro_url(version: &str) -> String {
    format!(
        "https://github.com/ryanduguid/accounting-review-pipeline/blob/review-ready-gate/{version}/packages/review-ready-gate/examples/README.md"
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewGateRecord {
    pub version: String,
    pub not_ready_findings: u32,
    pub ready_findings: u32,
    pub ready_skipped: u32,
    pub ready_controls: Vec<String>,
}

/// Parses `duguid.com.au/assets/examples/review-gate/record.txt` for the
/// release version, `NOT_READY` findings, `READY` findings and skipped controls.
pub fn parse_review_gate_record(text: &str) -> Result<ReviewGateRecord, String> {
    let version = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("Release: review-ready-gate/"))
        .map(str::trim)
        .filter(|v| v.starts_with('v') && !v.chars().any(char::is_whitespace))
        .ok_or_else(|| "record.txt is missing 'Release: review-ready-gate/<version>'".to_owned())?;
    let (_, not_ready_rest) = text
        .lines()
        .find_map(|line| line.split_once(": NOT_READY; "))
        .ok_or_else(|| "record.txt is missing a NOT_READY run line".to_owned())?;
    let (not_ready_findings, _, _) = parse_gate_summary(not_ready_rest, "NOT_READY")?;
    let (_, ready_rest) = text
        .lines()
        .find_map(|line| line.split_once(": READY; "))
        .ok_or_else(|| "record.txt is missing a READY run line".to_owned())?;
    let (ready_findings, ready_skipped, ready_controls) = parse_gate_summary(ready_rest, "READY")?;
    Ok(ReviewGateRecord {
        version: version.to_owned(),
        not_ready_findings,
        ready_findings,
        ready_skipped,
        ready_controls,
    })
}

fn parse_gate_summary(rest: &str, status: &str) -> Result<(u32, u32, Vec<String>), String> {
    let (findings_part, skipped_part) = rest
        .split_once(';')
        .ok_or_else(|| format!("record.txt {status} line is missing ';': '{rest}'"))?;
    let findings = parse_leading_count(findings_part.trim(), "finding").ok_or_else(|| {
        format!("record.txt {status} line has unreadable findings: '{findings_part}'")
    })?;
    let skipped_trimmed = skipped_part.trim();
    let skipped = parse_leading_count(skipped_trimmed, "control").ok_or_else(|| {
        format!("record.txt {status} line has unreadable skipped controls: '{skipped_trimmed}'")
    })?;
    let controls = parse_control_list(skipped_trimmed, skipped, status)?;
    Ok((findings, skipped, controls))
}

fn parse_leading_count(text: &str, singular: &str) -> Option<u32> {
    let (num, tail) = text.split_once(' ')?;
    let count: u32 = num.parse().ok()?;
    let word = tail.split_whitespace().next()?;
    (word == singular || word == format!("{singular}s")).then_some(count)
}

fn parse_control_list(
    skipped_trimmed: &str,
    skipped: u32,
    status: &str,
) -> Result<Vec<String>, String> {
    if skipped == 0 {
        return Ok(Vec::new());
    }
    let controls: Vec<String> = skipped_trimmed
        .split_once("not run (")
        .and_then(|(_, after)| after.strip_suffix(')'))
        .map(|inner| {
            inner
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if controls.len() != skipped as usize {
        return Err(format!(
            "record.txt {status} line lists {} skipped control names for count {skipped}",
            controls.len()
        ));
    }
    Ok(controls)
}

const SENTENCE_COUNTS: &[&str] = &[
    "No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten",
];

fn findings_phrase(count: u32) -> String {
    match count {
        0 => "no findings".into(),
        1 => "1 finding".into(),
        n => format!("{n} findings"),
    }
}

fn skipped_clause(count: u32) -> String {
    let noun = if count == 1 { "control" } else { "controls" };
    let head = SENTENCE_COUNTS
        .get(count as usize)
        .map_or_else(|| count.to_string(), |word| (*word).to_owned());
    format!("{head} {noun} did not run")
}

fn control_label(id: &str) -> Option<&'static str> {
    match id {
        "paygw_control_gl" => Some("PAYG withholding control account"),
        "prior_findings" => Some("prior findings"),
        _ => None,
    }
}

/// Checks each `(file, visible_text, links)` document against `record`.
pub fn check_review_gate(
    record: &ReviewGateRecord,
    docs: &[(&str, &str, &[String])],
) -> Vec<String> {
    let mut drift = Vec::new();
    let mut labels = Vec::new();
    for id in &record.ready_controls {
        match control_label(id) {
            Some(label) => labels.push((label, id.as_str())),
            None => drift.push(format!(
                "Workpaper Review Gate: record.txt lists unmapped skipped control '{id}'; update tools/readme-check/src/facts.rs"
            )),
        }
    }
    for &(file, text, links) in docs {
        check_review_gate_doc(record, &labels, file, text, links, &mut drift);
    }
    drift
}

fn check_review_gate_doc(
    record: &ReviewGateRecord,
    labels: &[(&str, &str)],
    file: &str,
    text: &str,
    links: &[String],
    drift: &mut Vec<String>,
) {
    let repro = review_gate_repro_url(&record.version);
    for url in [REVIEW_GATE_PAGE, repro.as_str()] {
        if !links.iter().any(|link| link == url) {
            drift.push(format!(
                "Workpaper Review Gate: {file} no longer links {url}"
            ));
        }
    }
    let expected = [
        format!("Workpaper Review Gate {}", record.version),
        format!(
            "incomplete pack returns `NOT_READY` with {}",
            findings_phrase(record.not_ready_findings)
        ),
        format!(
            "corrected pack returns `READY` with {}",
            findings_phrase(record.ready_findings)
        ),
        skipped_clause(record.ready_skipped),
    ];
    for phrase in expected {
        if !text.contains(&phrase) {
            drift.push(format!(
                "Workpaper Review Gate: {file} does not say '{phrase}' (record.txt has {})",
                record.version
            ));
        }
    }
    for &(label, id) in labels {
        if !text.contains(label) {
            drift.push(format!(
                "Workpaper Review Gate: {file} does not name skipped control '{label}' ({id})"
            ));
        }
    }
}

pub fn ozzit_functions_csv(tag: &str) -> String {
    format!("https://raw.githubusercontent.com/ryanduguid/Ozzit/{tag}/functions.csv")
}

/// Counts in Ozzit's `functions.csv`: (functions, help tables). Help tables are
/// the `oz.About…` rows. Quoted fields may hold commas, quotes and line breaks.
pub fn csv_counts(csv: &str) -> Result<(u32, u32), String> {
    let names = first_fields(csv);
    let Some((header, rows)) = names.split_first() else {
        return Err("functions.csv is empty".into());
    };
    if !header.eq_ignore_ascii_case("function") {
        return Err(format!(
            "functions.csv starts with '{header}', not 'function'"
        ));
    }
    let help = rows
        .iter()
        .filter(|name| name.starts_with("oz.About"))
        .count();
    // A count past u32::MAX saturates; no catalogue comes near it.
    let to_u32 = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    Ok((to_u32(rows.len() - help), to_u32(help)))
}

/// The first field of every non-blank record.
fn first_fields(csv: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut field = String::new();
    let (mut quoted, mut first, mut blank) = (false, true, true);
    let mut chars = csv.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' => quoted = !quoted,
            '\n' if !quoted => {
                if !blank {
                    names.push(std::mem::take(&mut field));
                }
                field.clear();
                (first, blank) = (true, true);
                continue;
            }
            '\r' if !quoted => continue,
            ',' if !quoted => first = false,
            _ if first => field.push(c),
            _ => {}
        }
        blank = false;
    }
    if !blank {
        names.push(field);
    }
    names
}

#[cfg(test)]
mod tests {
    use super::{
        REVIEW_GATE_PAGE, ReviewGateRecord, check_review_gate, csv_counts,
        parse_review_gate_record, review_gate_repro_url, skipped_clause,
    };

    const SAMPLE_RECORD: &str = "\
Workpaper Review Gate example outputs

Release: review-ready-gate/v1.3.1
Run on 13 December 2026:
  exit 2: NOT_READY; 3 findings; 1 control not run (paygw_control_gl)
  exit 0: READY; 0 findings; 2 controls not run (paygw_control_gl, prior_findings)
";

    #[test]
    fn counts_split_functions_from_help_tables() {
        let csv = "function,module,description\r\n\
oz.GSTExtractλ,GST,\"Extract GST, from a \"\"wholly\"\" taxable amount\nover lines\"\r\n\
oz.AboutGSTλ,Help,Help table\r\n\
\r\n\
\"oz.NPVλ\",Finance,NPV\r\n";
        assert_eq!(csv_counts(csv), Ok((2, 1)));
        // The last record counts without a closing newline.
        assert_eq!(csv_counts("function,module\noz.NPVλ,Finance"), Ok((1, 0)));
    }

    #[test]
    fn an_unexpected_header_is_an_error() {
        assert!(csv_counts("name,module\nx,y\n").is_err());
        assert!(csv_counts("").is_err());
    }

    #[test]
    fn review_gate_record_parses_version_findings_and_skipped_controls() {
        let parsed = parse_review_gate_record(SAMPLE_RECORD).unwrap();
        assert_eq!(
            parsed,
            ReviewGateRecord {
                version: "v1.3.1".into(),
                not_ready_findings: 3,
                ready_findings: 0,
                ready_skipped: 2,
                ready_controls: vec!["paygw_control_gl".into(), "prior_findings".into()],
            }
        );
        let zero_skipped = "Release: review-ready-gate/v1.4.0\n\
            exit 2: NOT_READY; 1 finding; 0 controls not run\n\
            exit 0: READY; 0 findings; 0 controls not run\n";
        let parsed = parse_review_gate_record(zero_skipped).unwrap();
        assert_eq!(
            (
                parsed.not_ready_findings,
                parsed.ready_skipped,
                parsed.ready_controls.len()
            ),
            (1, 0, 0)
        );
    }

    #[test]
    fn malformed_review_gate_records_are_rejected() {
        for bad in [
            "",
            "Release: review-ready-gate/1.3.1\n",
            "Release: review-ready-gate/v1.3.1\n",
            "Release: review-ready-gate/v1.3.1\n  exit 2: NOT_READY; 3 findings\n",
            "Release: review-ready-gate/v1.3.1\n  exit 2: NOT_READY; three findings; 1 control not run (a)\n",
            "Release: review-ready-gate/v1.3.1\n  exit 2: NOT_READY; 3 findings; one control not run (a)\n",
            "Release: review-ready-gate/v1.3.1\n  exit 2: NOT_READY; 3 findings; 2 controls not run (a)\n",
            "Release: review-ready-gate/v1.3.1\n  exit 2: NOT_READY; 3 findings; 1 control not run (a)\n",
        ] {
            assert!(parse_review_gate_record(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn check_review_gate_catches_version_findings_links_and_control_drift() {
        let rec = parse_review_gate_record(SAMPLE_RECORD).unwrap();
        let links = vec![REVIEW_GATE_PAGE.into(), review_gate_repro_url("v1.3.1")];
        let good = "Checks with Workpaper Review Gate v1.3.1. The incomplete pack returns `NOT_READY` \
            with 3 findings. The corrected pack returns `READY` with no findings. Two controls did not \
            run because the pack omitted the PAYG withholding control account and prior findings.";
        assert!(check_review_gate(&rec, &[("README.md", good, &links)]).is_empty());

        assert_eq!(skipped_clause(1), "One control did not run");
        assert_eq!(skipped_clause(12), "12 controls did not run");

        let drifted = ReviewGateRecord {
            version: "v1.4.0".into(),
            not_ready_findings: 1,
            ready_findings: 1,
            ready_skipped: 1,
            ready_controls: vec!["bank_rec".into(), "paygw_control_gl".into()],
        };
        let findings = check_review_gate(&drifted, &[("README.md", "plain text", &[])]);
        assert!(
            findings
                .iter()
                .any(|m| m.contains("unmapped skipped control 'bank_rec'"))
        );
        assert!(findings.iter().any(|m| m.contains("no longer links")));
        assert!(
            findings
                .iter()
                .any(|m| m.contains("Workpaper Review Gate v1.4.0"))
        );
        assert!(findings.iter().any(|m| m.contains("with 1 finding")));
        assert!(
            findings
                .iter()
                .any(|m| m.contains("One control did not run"))
        );
        assert!(
            findings
                .iter()
                .any(|m| m.contains("PAYG withholding control account"))
        );
    }
}

//! Parses and verifies summary counts stated in `FORKS.md`'s intro and section
//! prose against the counts derived from its parsed tables.

use std::collections::{BTreeMap, BTreeSet};

const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 8] = [
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

/// Summary counts stated in `FORKS.md`'s intro and section prose.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    pub public_forks: Option<usize>,
    pub open_prs: Option<usize>,
    pub active_forks: Option<usize>,
    pub active_prs: Option<usize>,
    pub active_other_forks: Option<usize>,
    pub upstream_prs: Option<usize>,
    pub inactive_forks: Option<usize>,
}

/// Parses the 7 summary counts stated before the tables in `FORKS.md`.
pub(crate) fn parse(
    shown: &str,
    active_section: &str,
    upstream_section: &str,
    inactive_section: &str,
) -> Totals {
    let intro = prose_tokens(shown, 0, |line| line.starts_with("## ") || line == "##");
    let active = section_tokens(active_section);
    let upstream = section_tokens(upstream_section);
    let inactive = section_tokens(inactive_section);
    Totals {
        public_forks: count_matching(&intro, &[(&[], &["public", "contribution", "fork(s)"])]),
        open_prs: count_matching(
            &intro,
            &[(&[], &["open", "upstream", "pull", "request(s)"])],
        ),
        active_forks: count_matching(&active, &[(&[], &["fork(s)", "held"])]),
        active_prs: count_matching(
            &active,
            &[(&[], &["open", "upstream", "pull", "request(s)"])],
        ),
        active_other_forks: count_matching(
            &active,
            &[(&["other"], &["fork(s)"]), (&[], &["other", "fork(s)"])],
        ),
        upstream_prs: count_matching(&upstream, &[(&[], &["open", "pull", "request(s)"])]),
        inactive_forks: count_matching(&inactive, &[(&[], &["fork(s)"])]),
    }
}

/// Compares stated prose totals against counts derived from parsed table rows.
pub(crate) fn compare(
    totals: Totals,
    active_forks: &BTreeMap<String, BTreeSet<String>>,
    upstream_branch_prs: &BTreeSet<String>,
    inactive_forks: &BTreeSet<String>,
    findings: &mut Vec<String>,
) {
    for (label, stated, expected) in
        checks(totals, active_forks, upstream_branch_prs, inactive_forks)
    {
        match stated {
            Some(actual) if actual == expected => {}
            Some(actual) => findings.push(format!(
                "FORKS.md: {label} says {actual}; parsed rows give {expected}"
            )),
            None => findings.push(format!(
                "FORKS.md: missing {label} (parsed rows give {expected})"
            )),
        }
    }
}

fn checks(
    totals: Totals,
    active_forks_map: &BTreeMap<String, BTreeSet<String>>,
    upstream_branch_prs: &BTreeSet<String>,
    inactive_forks_set: &BTreeSet<String>,
) -> [(&'static str, Option<usize>, usize); 7] {
    let active_forks = active_forks_map.len();
    let active_prs: usize = active_forks_map.values().map(BTreeSet::len).sum();
    let upstream_prs = upstream_branch_prs.len();
    let inactive_forks = inactive_forks_set.len();
    [
        (
            "headline public contribution forks total",
            totals.public_forks,
            active_forks + inactive_forks,
        ),
        (
            "headline open upstream pull requests total",
            totals.open_prs,
            active_prs + upstream_prs,
        ),
        ("Active forks count", totals.active_forks, active_forks),
        (
            "Active forks open pull requests total",
            totals.active_prs,
            active_prs,
        ),
        (
            "Active forks inactive-fork cross-reference",
            totals.active_other_forks,
            inactive_forks,
        ),
        (
            "Open pull requests from upstream branches total",
            totals.upstream_prs,
            upstream_prs,
        ),
        (
            "Forks with no open contribution count",
            totals.inactive_forks,
            inactive_forks,
        ),
    ]
}

fn section_tokens(section: &str) -> Vec<String> {
    prose_tokens(section, 1, |line| line.trim_start().starts_with('|'))
}

fn prose_tokens(text: &str, skip: usize, stop: impl Fn(&str) -> bool) -> Vec<String> {
    let mut tokens = Vec::new();
    let lines = text.lines().skip(skip).take_while(|line| !stop(line));
    for line in lines {
        if line.trim().is_empty() {
            tokens.push(String::new());
            continue;
        }
        let clean = strip_link_targets(line);
        for raw in clean.split_whitespace() {
            let open = raw.trim_start_matches(['[', ']', '(', ')', '\'', '"']);
            let word = open
                .trim_end_matches(['.', ',', ';', ':', '!', '?', '[', ']', '(', ')', '\'', '"']);
            if raw[..raw.len() - open.len()].contains(['(', ')', '\'', '"', ']']) {
                tokens.push(String::new());
            }
            tokens.push(word.to_ascii_lowercase());
            if word.len() < open.len() {
                tokens.push(String::new());
            }
        }
    }
    tokens
}

fn strip_link_targets(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((before, after)) = rest.split_once("](") {
        let Some((_, tail)) = after.split_once(')') else {
            break;
        };
        out.push_str(before);
        rest = tail;
    }
    out.push_str(rest);
    out
}

fn count_matching(tokens: &[String], patterns: &[(&[&str], &[&str])]) -> Option<usize> {
    let mut found = None;
    for (i, token) in tokens.iter().enumerate() {
        let Some(count) = parse_count(token) else {
            continue;
        };
        for &(prefix, suffix) in patterns {
            if i < prefix.len() || i + 1 + suffix.len() > tokens.len() {
                continue;
            }
            if prefix.is_empty() && i > 0 && parse_count(&tokens[i - 1]).is_some() {
                continue;
            }
            let prefix_ok = tokens[i - prefix.len()..i]
                .iter()
                .zip(prefix)
                .all(|(actual, expected)| token_matches(actual, expected, count));
            let suffix_ok = tokens[i + 1..i + 1 + suffix.len()]
                .iter()
                .zip(suffix)
                .all(|(actual, expected)| token_matches(actual, expected, count));
            if prefix_ok && suffix_ok && found.replace(count).is_some() {
                return None;
            }
        }
    }
    found
}

fn token_matches(actual: &str, expected: &str, count: usize) -> bool {
    match expected.strip_suffix("(s)") {
        Some(stem) if count == 1 => actual == stem,
        Some(stem) => actual.strip_suffix('s') == Some(stem),
        None => actual == expected,
    }
}

/// A count in words below 100, as `parse_count` reads it, otherwise in digits.
pub(crate) fn words(n: usize) -> String {
    match (n / 10, n % 10) {
        (0 | 1, _) => ONES[n].to_owned(),
        (tens @ 2..=9, 0) => TENS[tens - 2].to_owned(),
        (tens @ 2..=9, ones) => format!("{}-{}", TENS[tens - 2], ONES[ones]),
        _ => n.to_string(),
    }
}

fn parse_count(word: &str) -> Option<usize> {
    if !word.is_empty()
        && word.bytes().all(|b| b.is_ascii_digit())
        && (word == "0" || !word.starts_with('0'))
    {
        return word.parse().ok();
    }
    if word == "no" {
        return Some(0);
    }
    if let Some(n) = ONES.iter().position(|&w| w == word) {
        return Some(n);
    }
    let (tens_word, ones_word) = match word.split_once('-') {
        Some((tens, ones)) => (tens, Some(ones)),
        None => (word, None),
    };
    let tens = (TENS.iter().position(|&w| w == tens_word)? + 2) * 10;
    match ones_word {
        None => Some(tens),
        Some(ones) => Some(tens + ONES[1..10].iter().position(|&w| w == ones)? + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_count, words};

    #[test]
    fn counts_in_words_read_back() {
        for n in 0..=120 {
            assert_eq!(parse_count(&words(n)), Some(n), "{}", words(n));
        }
        assert_eq!(
            [words(30), words(31), words(100)],
            ["thirty", "thirty-one", "100"]
        );
    }
}

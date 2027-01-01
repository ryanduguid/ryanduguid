//! The README's 'Recent releases' block: the latest published release of each
//! of the owner's public repositories, the 3 newest first, dated in Sydney
//! time. One line per repository, so one busy repository cannot fill it.
//!
//! `readme-check releases` rebuilds the block from the GitHub REST API and
//! rewrites only the lines between its markers. Any failure, including an
//! unreadable repository or no releases at all, leaves README.md untouched
//! rather than writing a wrong list. Forks, archived repositories, the Homebrew
//! tap (its releases hold bottles), those with no release and drafts or
//! prereleases are left out.

use crate::net::{Outcome, Transport, fetch};
use serde_json::Value;

pub(crate) const OWNER: &str = "ryanduguid";

/// Its releases hold the bottles for the other tools' releases, not a tool.
pub(crate) const BOTTLES: &str = "homebrew-tap";

/// How many releases the block lists.
pub const LIMIT: usize = 3;

/// The largest page the repository list API serves.
const PAGE: usize = 100;

pub const START: &str = "<!-- recent-releases:start -->";
pub const END: &str = "<!-- recent-releases:end -->";

pub(crate) const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub repo: String,
    pub tag: String,
    /// `published_at` as the API gives it, RFC 3339 in UTC.
    pub published: String,
    pub date: String,
}

/// The README with its release block rebuilt from the API.
pub fn update(markdown: &str, transport: &mut dyn Transport) -> Result<String, String> {
    // Bad markers fail before any API request.
    split(markdown)?;
    let lines: Vec<String> = latest(transport)?
        .iter()
        .map(|r| line(&r.repo, &r.tag, &r.date))
        .collect();
    let new = replace(markdown, &lines)?;
    check_block(&new)?;
    Ok(new)
}

/// The latest release of each public repository with one, newest first,
/// cut to `LIMIT`. Equal publish times sort by repository name.
pub fn latest(transport: &mut dyn Transport) -> Result<Vec<Release>, String> {
    let mut found = Vec::new();
    for repo in repositories(transport)? {
        let url = format!("https://api.github.com/repos/{OWNER}/{repo}/releases/latest");
        // The API answers 404 for a repository with no published release.
        let latest = match fetch(transport, &url) {
            Outcome::Dead(why) if why == "HTTP 404" => continue,
            outcome => parse(outcome, &url)?,
        };
        found.extend(release(repo, &latest)?);
    }
    if found.is_empty() {
        return Err("no repository has a published release".into());
    }
    found.sort_by(|a, b| b.published.cmp(&a.published).then(a.repo.cmp(&b.repo)));
    found.truncate(LIMIT);
    Ok(found)
}

/// The owner's public repositories that are neither forks nor archived nor the
/// bottle repository, read page by page until a page is short.
fn repositories(transport: &mut dyn Transport) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for page in 1.. {
        let url = format!(
            "https://api.github.com/users/{OWNER}/repos?type=owner&per_page={PAGE}&page={page}"
        );
        let listed = parse(fetch(transport, &url), &url)?;
        let listed = listed
            .as_array()
            .ok_or_else(|| format!("{url}: not a list"))?;
        for repo in listed {
            let flag = |name: &str| {
                repo[name]
                    .as_bool()
                    .ok_or_else(|| format!("{url}: a repository has no '{name}' field"))
            };
            let name = repo["name"]
                .as_str()
                .filter(|n| !n.is_empty() && n.chars().all(safe_name))
                .ok_or_else(|| format!("{url}: unexpected repository name {}", repo["name"]))?;
            if !(flag("fork")? || flag("archived")? || flag("private")? || name == BOTTLES) {
                names.push(name.to_owned());
            }
        }
        if listed.len() < PAGE {
            break;
        }
    }
    Ok(names)
}

pub(crate) fn safe_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || "._-".contains(c)
}

pub(crate) fn parse(outcome: Outcome, url: &str) -> Result<Value, String> {
    match outcome {
        Outcome::Ok(body) => serde_json::from_str(&body).map_err(|e| format!("{url}: {e}")),
        Outcome::Dead(why) | Outcome::Transient(why) | Outcome::Refused(why) => {
            Err(format!("{url}: {why}"))
        }
    }
}

/// The release, or none when it is a draft or prerelease.
fn release(repo: String, json: &Value) -> Result<Option<Release>, String> {
    let field = |name: &str| {
        json[name]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("{repo}: the latest release has no {name}"))
    };
    let flag = |name: &str| {
        json[name]
            .as_bool()
            .ok_or_else(|| format!("{repo}: the latest release has no {name}"))
    };
    if flag("draft")? || flag("prerelease")? {
        return Ok(None);
    }
    let tag = field("tag_name")?;
    let safe = |c: char| c.is_ascii_alphanumeric() || "._-/+".contains(c);
    if tag.is_empty() || !tag.chars().all(safe) {
        return Err(format!("{repo}: unexpected tag name '{tag}'"));
    }
    let published = field("published_at")?;
    let date = sydney_date(&published)
        .ok_or_else(|| format!("{repo}: unexpected published_at '{published}'"))?;
    Ok(Some(Release {
        repo,
        tag,
        published,
        date,
    }))
}

fn line(repo: &str, tag: &str, date: &str) -> String {
    format!("- **{repo}** [{tag}](https://github.com/{OWNER}/{repo}/releases/tag/{tag}), {date}")
}

/// `markdown` with the lines between the markers replaced by `lines`.
fn replace(markdown: &str, lines: &[String]) -> Result<String, String> {
    let (before, _, after) = split(markdown)?;
    Ok(format!(
        "{before}{START}\n\n{}\n\n{END}{after}",
        lines.join("\n")
    ))
}

/// The text before `start`, between `start` and `end`, and after `end`.
pub(crate) fn split_markers<'a>(
    markdown: &'a str,
    start: &str,
    end: &str,
    missing: &str,
) -> Result<(&'a str, &'a str, &'a str), String> {
    if markdown.matches(start).count() != 1 || markdown.matches(end).count() != 1 {
        return Err(missing.to_owned());
    }
    let (before, rest) = markdown.split_once(start).unwrap_or_default();
    let (inner, after) = rest
        .split_once(end)
        .ok_or_else(|| format!("{end} comes before {start}"))?;
    Ok((before, inner, after))
}

/// The text before the start marker, between the markers and after the end one.
fn split(markdown: &str) -> Result<(&str, &str, &str), String> {
    let missing = format!("README.md must hold {START} and {END} once each");
    split_markers(markdown, START, END, &missing)
}

/// Checks the block as committed: each line in the generated format, each
/// repository at most once and plainly named, dates valid and newest first,
/// at most `LIMIT` lines.
pub fn check_block(markdown: &str) -> Result<usize, String> {
    let (_, inner, _) = split(markdown)?;
    let mut seen: Vec<&str> = Vec::new();
    let mut previous = None;
    for text in inner.lines().filter(|l| !l.trim().is_empty()) {
        let bad = || format!("release block: unexpected line '{text}'");
        let (repo, tag, date) = parse_line(text).ok_or_else(bad)?;
        let day = parse_date(date).ok_or_else(bad)?;
        let plain = !repo.is_empty() && repo.chars().all(safe_name);
        if !plain || seen.contains(&repo) || line(repo, tag, date) != text {
            return Err(bad());
        }
        if seen.len() == LIMIT {
            return Err(format!("release block: more than {LIMIT} releases"));
        }
        if previous.is_some_and(|p| p < day) {
            return Err(format!("release block: '{text}' is out of date order"));
        }
        seen.push(repo);
        previous = Some(day);
    }
    if seen.is_empty() {
        return Err("release block: no releases".into());
    }
    Ok(seen.len())
}

fn parse_line(line: &str) -> Option<(&str, &str, &str)> {
    let (repo, rest) = line.strip_prefix("- **")?.split_once("** [")?;
    let (tag, rest) = rest.split_once("](")?;
    let (_, date) = rest.split_once("), ")?;
    Some((repo, tag, date))
}

/// 'D Month YYYY' as days since 1970, when it names a real date.
pub(crate) fn parse_date(date: &str) -> Option<i64> {
    let mut parts = date.split(' ');
    let (d, month, y) = (parts.next()?, parts.next()?, parts.next()?);
    let m = MONTHS.iter().position(|name| *name == month)?;
    let (d, y): (i64, i64) = (d.parse().ok()?, y.parse().ok()?);
    let days = days_from_civil(y, i64::try_from(m).ok()? + 1, d);
    let canonical = civil_from_days(days) == (y, i64::try_from(m).ok()? + 1, d);
    (parts.next().is_none() && canonical && date == format!("{d} {month} {y}")).then_some(days)
}

/// The calendar date in Sydney of a UTC time 'YYYY-MM-DDTHH:MM:SSZ', as
/// 'D Month YYYY'. NSW daylight saving runs from 2 am standard time on the
/// first Sunday in October to 2 am standard time on the first Sunday in April.
pub fn sydney_date(utc: &str) -> Option<String> {
    let days = sydney_seconds(utc)?.div_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let month = MONTHS[usize::try_from(m - 1).ok()?];
    Some(format!("{d} {month} {y}"))
}

/// Today's date in Sydney.
pub(crate) fn sydney_today() -> String {
    let seconds = std::time::UNIX_EPOCH
        .elapsed()
        .map_or(0, |elapsed| elapsed.as_secs());
    let (y, m, d) = civil_from_days(crate::llms::today_utc_days());
    let (h, mi, s) = (seconds / 3_600 % 24, seconds / 60 % 60, seconds % 60);
    sydney_date(&format!("{y}-{m}-{d}T{h}:{mi}:{s}Z")).unwrap_or_default()
}

/// Sydney wall-clock time of a UTC time 'YYYY-MM-DDTHH:MM:SSZ', as seconds
/// since 1970-01-01 00:00 local.
fn sydney_seconds(utc: &str) -> Option<i64> {
    let (date, time) = utc.strip_suffix('Z')?.split_once('T')?;
    let numbers =
        |text: &str, sep| -> Option<Vec<i64>> { text.split(sep).map(|n| n.parse().ok()).collect() };
    let (ymd, hms) = (numbers(date, '-')?, numbers(time, ':')?);
    let ([y, m, d], [h, mi, s]) = (
        <[i64; 3]>::try_from(ymd).ok()?,
        <[i64; 3]>::try_from(hms).ok()?,
    );
    if civil_from_days(days_from_civil(y, m, d)) != (y, m, d) || h > 23 || mi > 59 || s > 60 {
        return None;
    }
    let standard = days_from_civil(y, m, d) * 86_400 + h * 3_600 + mi * 60 + s + 10 * 3_600;
    let (year, ..) = civil_from_days(standard.div_euclid(86_400));
    let changes = |month| {
        let first = days_from_civil(year, month, 1);
        (first + (3 - first).rem_euclid(7)) * 86_400 + 2 * 3_600
    };
    let daylight = standard >= changes(10) || standard < changes(4);
    Some(standard + if daylight { 3_600 } else { 0 })
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant).
pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

pub(crate) fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::{
        BOTTLES, END, LIMIT, START, check_block, civil_from_days, days_from_civil, latest,
        sydney_date, sydney_seconds, update,
    };
    use crate::net::fake::{Fake, status};

    const API: &str = "https://api.github.com/repos/ryanduguid/";
    const LIST: &str =
        "https://api.github.com/users/ryanduguid/repos?type=owner&per_page=100&page=";

    /// The test owner's public repositories, in the order the API lists them.
    const REPOS: &[&str] = &["Ozzit", "OzFPA", "DrDebits", "PaulGoodman"];

    fn release(tag: &str, published: &str) -> String {
        format!(
            r#"{{"tag_name": "{tag}", "published_at": "{published}", "draft": false, "prerelease": false}}"#
        )
    }

    fn listed(name: &str, fork: bool, archived: bool) -> String {
        format!(r#"{{"name": "{name}", "fork": {fork}, "archived": {archived}, "private": false}}"#)
    }

    /// `REPOS` on one page, each released on day `n + 1` of November.
    fn world() -> Fake {
        let page: Vec<String> = REPOS.iter().map(|r| listed(r, false, false)).collect();
        let mut net = Fake::default().ok(&format!("{LIST}1"), &format!("[{}]", page.join(",")));
        for (n, repo) in REPOS.iter().enumerate() {
            net = net.ok(
                &format!("{API}{repo}/releases/latest"),
                &release(
                    &format!("v1.{n}.0"),
                    &format!("2026-11-{:02}T01:00:00Z", n + 1),
                ),
            );
        }
        net
    }

    fn readme(inner: &str) -> String {
        format!("# Me\n\n## Recent releases\n\n{START}\n{inner}\n{END}\n\n## Next\n")
    }

    #[test]
    fn the_block_lists_the_newest_3_and_changes_nothing_else() {
        let new = update(&readme("old"), &mut world()).unwrap();
        let expected = "- **PaulGoodman** [v1.3.0](https://github.com/ryanduguid/PaulGoodman/releases/tag/v1.3.0), 4 November 2026\n\
- **DrDebits** [v1.2.0](https://github.com/ryanduguid/DrDebits/releases/tag/v1.2.0), 3 November 2026\n\
- **OzFPA** [v1.1.0](https://github.com/ryanduguid/OzFPA/releases/tag/v1.1.0), 2 November 2026";
        assert_eq!(
            new,
            format!("# Me\n\n## Recent releases\n\n{START}\n\n{expected}\n\n{END}\n\n## Next\n")
        );
        assert_eq!(check_block(&new), Ok(LIMIT));
        assert_eq!(update(&new, &mut world()).unwrap(), new);
    }

    #[test]
    fn equal_publish_times_sort_by_repository_name() {
        let same = release("v9", "2026-11-20T01:00:00Z");
        let mut net = world()
            .ok(&format!("{API}Ozzit/releases/latest"), &same)
            .ok(&format!("{API}PaulGoodman/releases/latest"), &same);
        let found = latest(&mut net).unwrap();
        let order: Vec<&str> = found.iter().map(|r| r.repo.as_str()).collect();
        assert_eq!(order, ["Ozzit", "PaulGoodman", "DrDebits"]);
    }

    #[test]
    fn forks_archives_and_repositories_without_releases_are_left_out() {
        let page = [
            listed("Ozzit", false, true),
            listed("OzFPA", true, false),
            listed("DrDebits", false, false),
            listed("PaulGoodman", false, false),
            r#"{"name": "Hidden", "fork": false, "archived": false, "private": true}"#.to_owned(),
        ];
        let mut net = world()
            .ok(&format!("{LIST}1"), &format!("[{}]", page.join(",")))
            .script(
                &format!("{API}DrDebits/releases/latest"),
                vec![status(404, "")],
            );
        let found = latest(&mut net).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].repo, "PaulGoodman");
        for skipped in ["Ozzit", "OzFPA", "Hidden"] {
            assert!(
                !net.calls
                    .iter()
                    .any(|url| url.contains(&format!("/{skipped}/"))),
                "{skipped}"
            );
        }
    }

    #[test]
    fn the_bottle_repository_is_left_out_however_new_its_release() {
        let mut page: Vec<String> = REPOS.iter().map(|r| listed(r, false, false)).collect();
        page.push(listed(BOTTLES, false, false));
        let mut net = world()
            .ok(&format!("{LIST}1"), &format!("[{}]", page.join(",")))
            .ok(
                &format!("{API}{BOTTLES}/releases/latest"),
                &release("bottles-ozzit-3.11.0", "2026-12-05T01:00:00Z"),
            );
        let found = latest(&mut net).unwrap();
        assert!(found.iter().all(|r| r.repo != BOTTLES), "{found:?}");
        assert_eq!(found[0].repo, "PaulGoodman");
        assert!(!net.calls.iter().any(|url| url.contains(BOTTLES)));
    }

    #[test]
    fn drafts_and_prereleases_are_left_out() {
        let flagged = |draft: bool, prerelease: bool| {
            format!(
                r#"{{"tag_name": "v9", "published_at": "2026-11-30T01:00:00Z", "draft": {draft}, "prerelease": {prerelease}}}"#
            )
        };
        let mut net = world()
            .ok(
                &format!("{API}Ozzit/releases/latest"),
                &flagged(true, false),
            )
            .ok(
                &format!("{API}OzFPA/releases/latest"),
                &flagged(false, true),
            );
        let order: Vec<String> = latest(&mut net)
            .unwrap()
            .into_iter()
            .map(|r| r.repo)
            .collect();
        assert_eq!(order, ["PaulGoodman", "DrDebits"]);
    }

    #[test]
    fn a_full_page_reads_the_next() {
        let first: Vec<String> = (0..100)
            .map(|n| listed(&format!("r{n}"), true, false))
            .collect();
        let mut net = world()
            .ok(&format!("{LIST}1"), &format!("[{}]", first.join(",")))
            .ok(
                &format!("{LIST}2"),
                &format!("[{}]", listed("Ozzit", false, false)),
            );
        let found = latest(&mut net).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].tag, "v1.0.0");
        assert!(!net.calls.iter().any(|url| url.ends_with("page=3")));
    }

    #[test]
    fn an_api_error_fails_instead_of_shortening_the_list() {
        let latest_of = format!("{API}DrDebits/releases/latest");
        let mut net = world().script(&latest_of, vec![status(403, "")]);
        assert_eq!(
            update(&readme("old"), &mut net),
            Err(format!("{latest_of}: HTTP 403"))
        );
        let mut net = world().script(&format!("{LIST}1"), vec![status(503, "")]);
        assert!(update(&readme("old"), &mut net).is_err());
    }

    #[test]
    fn no_releases_at_all_is_an_error() {
        let mut net = world();
        for repo in REPOS {
            net = net.script(
                &format!("{API}{repo}/releases/latest"),
                vec![status(404, "")],
            );
        }
        assert_eq!(
            update(&readme("old"), &mut net),
            Err("no repository has a published release".into())
        );
    }

    #[test]
    fn odd_answers_are_errors() {
        let latest_of = format!("{API}Ozzit/releases/latest");
        for body in [
            r#"{"tag_name": "v1", "published_at": "2026-11-01T00:00:00Z", "draft": false}"#
                .to_owned(),
            r#"{"tag_name": "v1", "published_at": "2026-11-01T00:00:00Z", "prerelease": false}"#
                .to_owned(),
            release("v1](https://x.test)", "2026-11-01T00:00:00Z"),
            release("v1", "1 November 2026"),
            r#"{"published_at": "2026-11-01T00:00:00Z", "draft": false, "prerelease": false}"#
                .to_owned(),
            "not json".to_owned(),
        ] {
            assert!(
                update(&readme(""), &mut world().ok(&latest_of, &body)).is_err(),
                "{body}"
            );
        }
        for page in [
            "{}".to_owned(),
            r#"[{"name": "Ozzit", "archived": false, "private": false}]"#.to_owned(),
            format!("[{}]", listed("x](https://x.test)", false, false)),
            format!("[{}]", listed("", false, false)),
            r#"[{"fork": false, "archived": false, "private": false}]"#.to_owned(),
        ] {
            let mut net = world().ok(&format!("{LIST}1"), &page);
            assert!(update(&readme(""), &mut net).is_err(), "{page}");
        }
    }

    #[test]
    fn missing_or_repeated_markers_are_errors() {
        assert!(update("# Me\n", &mut world()).is_err());
        assert!(update(&format!("{}{START}", readme("")), &mut world()).is_err());
        assert!(update(&format!("{END}\n{START}\n"), &mut world()).is_err());
        let mut net = world();
        assert!(update("# Me\n", &mut net).is_err());
        assert!(net.calls.is_empty(), "{:?}", net.calls);
    }

    #[test]
    fn daylight_saving_changes_at_the_second() {
        // Sydney wall-clock time as seconds since 1970-01-01 00:00 local.
        let local = |y, mo, d, h: i64, mi: i64, s: i64| {
            days_from_civil(y, mo, d) * 86_400 + h * 3_600 + mi * 60 + s
        };
        for (utc, expected) in [
            // 2026: 1 April is a Wednesday, so the first Sunday is 5 April;
            // 1 October is a Thursday, so the first Sunday is 4 October.
            // 03:00 AEDT on Sunday 5 April is 16:00 UTC on Saturday 4 April,
            // when clocks go back to 02:00 AEST.
            ("2026-04-04T15:59:59Z", local(2026, 4, 5, 2, 59, 59)),
            ("2026-04-04T16:00:00Z", local(2026, 4, 5, 2, 0, 0)),
            // 02:00 AEST on Sunday 4 October is 16:00 UTC on Saturday 3
            // October, when clocks go forward to 03:00 AEDT.
            ("2026-10-03T15:59:59Z", local(2026, 10, 4, 1, 59, 59)),
            ("2026-10-03T16:00:00Z", local(2026, 10, 4, 3, 0, 0)),
        ] {
            assert_eq!(sydney_seconds(utc), Some(expected), "{utc}");
        }
    }

    #[test]
    fn dates_are_sydney_calendar_dates() {
        for (utc, date) in [
            ("2026-06-30T13:59:59Z", "30 June 2026"),
            ("2026-06-30T14:00:00Z", "1 July 2026"),
            ("2026-11-30T12:59:59Z", "30 November 2026"),
            ("2026-11-30T13:00:00Z", "1 December 2026"),
            ("2026-11-20T18:19:12Z", "21 November 2026"),
            // Daylight saving starts at 16:00 UTC on Saturday 3 October 2026.
            ("2026-10-03T13:30:00Z", "3 October 2026"),
            ("2026-10-04T13:30:00Z", "5 October 2026"),
            // And ends at 16:00 UTC on Saturday 4 April 2026.
            ("2026-04-04T13:30:00Z", "5 April 2026"),
            ("2026-04-05T13:30:00Z", "5 April 2026"),
            ("2024-02-29T00:00:00Z", "29 February 2024"),
        ] {
            assert_eq!(sydney_date(utc).as_deref(), Some(date), "{utc}");
        }
        for bad in [
            "2026-02-30T00:00:00Z",
            "2026-11-20T18:19:12",
            "2026-11-20",
            "",
        ] {
            assert_eq!(sydney_date(bad), None, "{bad}");
        }
    }

    #[test]
    fn civil_date_round_trip_covers_leap_and_year_boundaries() {
        for date in [
            (2024, 2, 29),
            (2025, 2, 28),
            (2025, 3, 1),
            (2025, 12, 31),
            (2026, 1, 1),
        ] {
            let days = days_from_civil(date.0, date.1, date.2);
            assert_eq!(civil_from_days(days), date, "{date:?}");
        }
        assert_eq!(
            days_from_civil(2025, 2, 28) + 1,
            days_from_civil(2025, 3, 1)
        );
        assert_eq!(
            days_from_civil(2025, 12, 31) + 1,
            days_from_civil(2026, 1, 1)
        );
    }

    #[test]
    fn the_block_check_rejects_hand_edits() {
        let line = |repo: &str, tag: &str, date: &str| {
            format!(
                "- **{repo}** [{tag}](https://github.com/ryanduguid/{repo}/releases/tag/{tag}), {date}"
            )
        };
        let good = line("Ozzit", "v3.7.0", "18 November 2026");
        let older = line("DrDebits", "v0.7.0", "14 November 2026");
        assert_eq!(check_block(&readme(&format!("\n{good}\n{older}\n"))), Ok(2));
        for inner in [
            String::new(),
            format!("{older}\n{good}"),
            format!("{good}\n{good}"),
            line("Croft Manor", "v1", "1 November 2026"),
            format!(
                "{good}\n{older}\n{}\n{}",
                line("Ozzit-b", "v1", "1 November 2026"),
                line("Ozzit-c", "v1", "1 November 2026")
            ),
            line("Ozzit", "v1", "31 November 2026"),
            line("Ozzit", "v1", "18 Nov 2026"),
            good.replace("tag/v3.7.0", "tag/v3.6.0"),
            format!("{good} and more"),
        ] {
            assert!(check_block(&readme(&inner)).is_err(), "{inner}");
        }
    }
}

//! Checks the profile README, `llms.txt` and `FORKS.md` against their sources:
//! every link resolves, Ozzit's counts equal those in `functions.csv` at Ozzit's
//! latest release, the Workpaper Review Gate example matches `record.txt`, the
//! figures quoted from the website still appear there, `llms.txt` keeps valid
//! structure, current dates and repository sync, and `FORKS.md` matches the
//! forks, pull requests and totals it lists.
//!
//! Run from the repository root, where it reads README.md and llms.txt. Prints
//! each finding, then a summary.
//! Exit 0 clean, 1 on drift, 2 when a source could not be read and nothing
//! drifted. `GITHUB_TOKEN`, when set, is sent to the GitHub API only.
//!
//! `readme-check releases` instead rebuilds the README's 'Recent releases'
//! block from the GitHub API (see `releases.rs`): exit 0 whether or not the
//! block changed, 1 with README.md untouched on any failure. `readme-check
//! forks` rebuilds FORKS.md from the same API on the same terms (see
//! `forks_update.rs`). `readme-check issue` prints the body of the tracking issue for drift found on main (see
//! `issue.rs`).

mod check;
mod facts;
mod forks;
mod forks_totals;
mod forks_update;
mod html;
mod issue;
mod llms;
mod net;
mod readme;
mod releases;
mod verified;

use check::Severity;
use net::Transport;
use std::io::Write;
use std::path::Path;

fn main() {
    let token = std::env::var("GITHUB_TOKEN").ok().filter(|t| !t.is_empty());
    // The arguments pick the mode and, for `issue`, the reports to read; they
    // grant nothing.
    // nosemgrep: rust.lang.security.args.args
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.split_first() {
        Some((mode, rest)) if mode == "issue" => {
            issue::run(rest, &mut std::io::stdout(), &mut std::io::stderr())
        }
        _ => run(
            args.first().map(String::as_str),
            Path::new(""),
            &mut net::Network::new(token),
            &mut std::io::stdout(),
            &mut std::io::stderr(),
        ),
    };
    std::process::exit(code);
}

/// One run in `root`, printing findings to `out` and failures to `err`.
/// Returns the process exit code.
fn run(
    mode: Option<&str>,
    root: &Path,
    transport: &mut dyn Transport,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let path = root.join(match mode {
        Some("forks") => forks::PATH,
        _ => "README.md",
    });
    let markdown = match std::fs::read_to_string(&path) {
        Ok(markdown) => markdown,
        Err(error) => {
            let _ = writeln!(err, "readme-check: {}: {error}", path.display());
            return 2;
        }
    };
    match mode {
        Some("releases") => update_block(
            &path,
            &markdown,
            "releases",
            "the release list",
            |md| releases::update(md, transport),
            out,
            err,
        ),
        Some("forks") => update_block(
            &path,
            &markdown,
            "forks",
            "the fork list",
            |md| forks_update::update(md, &releases::sydney_today(), transport),
            out,
            err,
        ),
        Some("verified-tests") => update_block(
            &path,
            &markdown,
            "verified-tests",
            "the verified tests line",
            |md| verified::update(md, root),
            out,
            err,
        ),
        _ => run_checks(&markdown, root, transport, out, err),
    }
}

fn run_checks(
    markdown: &str,
    root: &Path,
    transport: &mut dyn Transport,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let llms_text = match read_llms(root) {
        Ok(text) => text,
        Err(why) => {
            let _ = writeln!(err, "readme-check: {why}");
            return 2;
        }
    };
    let report = check::run(
        markdown,
        &llms_text,
        root,
        llms::today_utc_days(),
        transport,
    );
    for (severity, message) in &report.findings {
        let label = match severity {
            Severity::Drift => "DRIFT",
            Severity::Inconclusive => "INCONCLUSIVE",
        };
        let _ = writeln!(out, "{label}: {message}");
    }
    let _ = writeln!(out, "Checked: {}", report.checked.join("; "));
    report.exit_code()
}

fn update_block(
    path: &Path,
    markdown: &str,
    mode: &str,
    label: &str,
    build: impl FnOnce(&str) -> Result<String, String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let result = build(markdown).and_then(|new| {
        if new == markdown {
            return Ok(format!("{label} is current"));
        }
        replace_file(path, &new).map_err(|e| e.to_string())?;
        Ok(format!("{label} was updated"))
    });
    match result {
        Ok(message) => {
            let _ = writeln!(
                out,
                "{}: {message}",
                path.file_name().unwrap_or_default().display()
            );
            0
        }
        Err(why) => {
            let _ = writeln!(err, "readme-check {mode}: {why}");
            1
        }
    }
}

/// `llms.txt` beside the README, or empty when there is none.
fn read_llms(root: &Path) -> Result<String, String> {
    let path = root.join("llms.txt");
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// Writes `contents` to a temporary file beside `path`, then renames it over
/// `path`, so a failed write leaves the original file whole.
fn replace_file(path: &Path, contents: &str) -> std::io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".tmp");
    let temporary = path.with_file_name(name);
    let written =
        std::fs::write(&temporary, contents).and_then(|()| std::fs::rename(&temporary, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{replace_file, run};
    use crate::net::fake::{Fake, status};
    use crate::releases::{END, START};
    use std::fs;
    use std::path::{Path, PathBuf};

    const LIST: &str =
        "https://api.github.com/users/ryanduguid/repos?type=owner&per_page=100&page=1";

    /// A fresh folder under the crate's ignored target folder, not a shared
    /// temporary one.
    pub(crate) fn scratch(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Runs in `root`, returning the exit code, standard output and standard error.
    fn outcome(mode: Option<&str>, root: &Path, net: &mut Fake) -> (i32, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(mode, root, net, &mut out, &mut err);
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
        (code, text(out), text(err))
    }

    /// One public repository, Ozzit, with one stable release.
    fn released() -> Fake {
        let latest = r#"{"tag_name": "v1.0.0", "published_at": "2026-11-01T01:00:00Z", "draft": false, "prerelease": false}"#;
        Fake::default()
            .ok(
                LIST,
                r#"[{"name": "Ozzit", "fork": false, "archived": false, "private": false}]"#,
            )
            .ok(
                "https://api.github.com/repos/ryanduguid/Ozzit/releases/latest",
                latest,
            )
    }

    #[test]
    fn a_failed_write_leaves_the_original() {
        let dir = scratch("replace-file-test");
        let path = dir.join("README.md");
        fs::write(&path, "old").unwrap();
        replace_file(&path, "new").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        // A directory where the temporary file goes makes the write fail.
        fs::create_dir(dir.join("README.md.tmp")).unwrap();
        assert!(replace_file(&path, "newer").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_unreadable_readme_or_llms_txt_exits_2() {
        let dir = scratch("run-unreadable");
        let (code, out, err) = outcome(None, &dir, &mut Fake::default());
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.starts_with("readme-check: ") && err.contains("README.md"));

        fs::write(dir.join("README.md"), "# Me\n").unwrap();
        // A folder where llms.txt should be cannot be read as text.
        fs::create_dir(dir.join("llms.txt")).unwrap();
        let (code, out, err) = outcome(None, &dir, &mut Fake::default());
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.contains("llms.txt"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn findings_are_labelled_then_summarised() {
        const SLOW: &str = "https://slow.example.test/";
        let dir = scratch("run-findings");
        // No llms.txt: the check runs against an empty one.
        fs::write(dir.join("README.md"), format!("# Me\n\n[slow]({SLOW})\n")).unwrap();
        let mut net = Fake::default().script(SLOW, vec![status(503, "")]);
        let (code, out, err) = outcome(None, &dir, &mut net);
        assert_eq!((code, err.as_str()), (1, ""));
        assert!(out.contains(&format!("INCONCLUSIVE: Dead link: {SLOW}: HTTP 503")));
        assert!(out.contains("DRIFT: Ozzit: the README no longer says"));
        assert!(out.contains("DRIFT: llms.txt: file is empty"));
        assert!(out.ends_with("\n") && out.lines().last().unwrap().starts_with("Checked: 1 links"));

        // With an llms.txt, its own text is checked instead.
        fs::write(dir.join("llms.txt"), "# Me\n").unwrap();
        let (_, out, _) = outcome(None, &dir, &mut Fake::default());
        assert!(!out.contains("llms.txt: file is empty"));
        assert!(out.contains("DRIFT: llms.txt: missing blockquote"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_releases_mode_updates_reports_current_and_fails_whole() {
        let dir = scratch("run-releases");
        let readme = dir.join("README.md");
        fs::write(&readme, format!("# Me\n\n{START}\nold\n{END}\n")).unwrap();
        let (code, out, err) = outcome(Some("releases"), &dir, &mut released());
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (0, "README.md: the release list was updated\n", "")
        );
        let updated = fs::read_to_string(&readme).unwrap();
        assert!(
            updated.contains("[v1.0.0](https://github.com/ryanduguid/Ozzit/releases/tag/v1.0.0)")
        );

        let (code, out, _) = outcome(Some("releases"), &dir, &mut released());
        assert_eq!(
            (code, out.as_str()),
            (0, "README.md: the release list is current\n")
        );

        // An API failure leaves README.md as it was.
        let mut down = released().script(LIST, vec![status(404, "")]);
        let (code, out, err) = outcome(Some("releases"), &dir, &mut down);
        assert_eq!((code, out.as_str()), (1, ""));
        assert!(err.starts_with("readme-check releases: ") && err.contains("HTTP 404"));
        assert_eq!(fs::read_to_string(&readme).unwrap(), updated);

        // So does a failed write.
        fs::write(&readme, format!("# Me\n\n{START}\nold\n{END}\n")).unwrap();
        fs::create_dir(dir.join("README.md.tmp")).unwrap();
        let (code, _, err) = outcome(Some("releases"), &dir, &mut released());
        assert_eq!(code, 1);
        assert!(err.starts_with("readme-check releases: "));
        assert!(fs::read_to_string(&readme).unwrap().contains("old"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_forks_mode_updates_forks_md_and_fails_whole() {
        use crate::forks_update::tests::{behind, sample};
        let dir = scratch("run-forks");
        let path = dir.join("FORKS.md");
        fs::write(&path, sample()).unwrap();
        let (code, out, err) = outcome(Some("forks"), &dir, &mut behind());
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (0, "FORKS.md: the fork list was updated\n", "")
        );
        let updated = fs::read_to_string(&path).unwrap();
        assert!(!updated.contains("30 December 2026. The tables"));
        let (code, out, _) = outcome(Some("forks"), &dir, &mut behind());
        assert_eq!(
            (code, out.as_str()),
            (0, "FORKS.md: the fork list is current\n")
        );

        let mut down = behind().script(LIST, vec![status(404, "")]);
        let (code, out, err) = outcome(Some("forks"), &dir, &mut down);
        assert_eq!((code, out.as_str()), (1, ""));
        assert!(err.starts_with("readme-check forks: ") && err.contains("HTTP 404"));
        assert_eq!(fs::read_to_string(&path).unwrap(), updated);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_verified_tests_mode_updates_reports_current_and_fails_whole() {
        use crate::verified::{DATA_PATH, END as VT_END, START as VT_START};
        let dir = scratch("run-verified-tests");
        let readme = dir.join("README.md");
        let data_path = dir.join(DATA_PATH);
        fs::create_dir_all(data_path.parent().unwrap()).unwrap();
        fs::write(
            &data_path,
            r#"{"verified_date":"14 December 2026","repositories":[{"name":"Ozzit","tests":1210,"commit":"8667b175","workflow_run":"https://github.com/ryanduguid/Ozzit/actions/runs/49255024633"}]}"#,
        )
        .unwrap();
        let content = format!(
            "# Me\n\n## Flagship tools by domain\n\n[Ozzit](https://github.com/ryanduguid/Ozzit)\n\n{VT_START}\nold\n{VT_END}\n"
        );
        fs::write(&readme, &content).unwrap();
        let (code, out, err) = outcome(Some("verified-tests"), &dir, &mut Fake::default());
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (0, "README.md: the verified tests line was updated\n", "")
        );
        let (code, out, _) = outcome(Some("verified-tests"), &dir, &mut Fake::default());
        assert_eq!(
            (code, out.as_str()),
            (0, "README.md: the verified tests line is current\n")
        );
        fs::remove_file(&data_path).unwrap();
        let (code, out, err) = outcome(Some("verified-tests"), &dir, &mut Fake::default());
        assert_eq!((code, out.as_str()), (1, ""));
        assert!(err.starts_with("readme-check verified-tests: "));
        fs::remove_dir_all(&dir).unwrap();
    }
}

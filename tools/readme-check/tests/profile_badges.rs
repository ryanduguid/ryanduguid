//! The profile status row and flagship release badges point to their live sources.

#[test]
fn profile_badges_link_to_their_sources() {
    let readme = include_str!("../../../README.md");
    let expected = concat!(
        "[![Profile checks](",
        "https://github.com/ryanduguid/ryanduguid/actions/workflows/",
        "readme-check.yml/badge.svg?branch=main)](",
        "https://github.com/ryanduguid/ryanduguid/actions/workflows/",
        "readme-check.yml?query=branch%3Amain)",
        " [![Codecov](https://codecov.io/gh/ryanduguid/ryanduguid/branch/main/graph/badge.svg)](",
        "https://app.codecov.io/gh/ryanduguid/ryanduguid/tree/main)",
        " [![Mutation score (README parsing)](",
        "https://img.shields.io/endpoint?url=",
        "https%3A%2F%2Fraw.githubusercontent.com%2Fryanduguid%2Fryanduguid%2Fmain%2F",
        ".github%2Fmutation-score%2Fbadge.json)](.github/mutation-score/report.md)",
        " [![SonarCloud](https://sonarcloud.io/api/project_badges/measure?",
        "project=ryanduguid_ryanduguid&metric=alert_status)](",
        "https://sonarcloud.io/summary/new_code?id=ryanduguid_ryanduguid)",
        " [![Codacy code quality](",
        "https://app.codacy.com/project/badge/Grade/40141c3ba4aa47aaa6efdcd6265a8799)](",
        "https://app.codacy.com/gh/ryanduguid/ryanduguid/dashboard)",
    );
    let rows: Vec<_> = readme
        .lines()
        .filter(|line| line.contains("[![Profile checks]"))
        .collect();
    assert_eq!(rows, [expected]);
    let report = include_str!("../../../.github/mutation-score/report.md");
    assert_eq!(
        report.lines().next(),
        Some("# Mutation score (README parsing)")
    );
}

#[test]
fn flagship_release_badges_link_to_latest_releases() {
    let readme = include_str!("../../../README.md");
    let releases: Vec<_> = readme
        .split("latest release](")
        .skip(1)
        .map(|rest| {
            let after_img = rest
                .split_once(")](")
                .expect("closed release badge image")
                .1;
            after_img.split_once(')').expect("closed release link").0
        })
        .collect();
    assert_eq!(
        releases,
        [
            "https://github.com/ryanduguid/australian-accounting/releases/latest",
            "https://github.com/ryanduguid/australian-accounting-skills/releases/latest",
            "https://github.com/ryanduguid/Ozzit/releases/latest",
            "https://github.com/ryanduguid/accounting-review-pipeline/releases/latest",
            "https://github.com/ryanduguid/DrDebits/releases/latest",
            "https://github.com/ryanduguid/PaulGoodman/releases/latest",
            "https://github.com/ryanduguid/aasb-corpus/releases/latest",
        ]
    );
}

#[test]
fn mutation_badge_json_uses_expected_endpoint_schema() {
    let raw = include_str!("../../../.github/mutation-score/badge.json");
    let badge: serde_json::Value = serde_json::from_str(raw).expect("valid badge JSON");
    assert_eq!(badge["schemaVersion"], 1);
    assert_eq!(badge["label"], "Mutation score (README parsing)");
    assert_eq!(badge["color"], "005EB8");
    assert_eq!(badge["labelColor"], "000000");
    assert_eq!(badge["style"], "flat");
}

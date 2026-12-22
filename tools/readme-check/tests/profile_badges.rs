//! The two profiles share a status row and badge artwork, with their own report scopes.

#[test]
fn profile_badges_link_to_their_sources() {
    let readme = include_str!("../../../README.md");
    let expected = concat!(
        "[Profile checks](",
        "https://github.com/ryanduguid/ryanduguid/actions/workflows/",
        "readme-check.yml?query=branch%3Amain)",
        " · [Codecov](https://app.codecov.io/gh/ryanduguid/ryanduguid/tree/main)",
        " [![Mutation score (README parsing)](.github/mutation-score/badge.svg)](",
        ".github/mutation-score/report.md)",
        " [SonarCloud](https://sonarcloud.io/summary/new_code?id=ryanduguid_ryanduguid)",
        " · [Codacy grade](https://app.codacy.com/gh/ryanduguid/ryanduguid/dashboard)",
    );
    let rows: Vec<_> = readme
        .lines()
        .filter(|line| line.contains("[Profile checks]"))
        .collect();
    assert_eq!(rows, [expected]);
    let releases: Vec<_> = readme
        .split("[Latest release](")
        .skip(1)
        .map(|link| link.split_once(')').expect("closed release link").0)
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
    let report = include_str!("../../../.github/mutation-score/report.md");
    assert_eq!(
        report.lines().next(),
        Some("# Mutation score (README parsing)")
    );
}

#[test]
fn mutation_badge_uses_the_shared_palette_and_label() {
    let svg = include_str!("../../../.github/mutation-score/badge.svg");
    let colours: Vec<_> = svg
        .split_whitespace()
        .filter(|part| part.starts_with("fill=") || part.starts_with("stroke="))
        .map(|part| part.trim_end_matches(['/', '>']))
        .collect();
    assert_eq!(
        colours,
        [
            "fill=\"#000000\"",
            "fill=\"#66023C\"",
            "stroke=\"#E5E4E2\"",
            "fill=\"none\"",
            "fill=\"#E5E4E2\"",
            "fill=\"#E5E4E2\"",
        ]
    );
    assert!(svg.contains("aria-label=\"Mutation score (README parsing) · View report\""));
    assert!(svg.contains(">Mutation score</text>"));
    assert!(svg.contains(">View report</text>"));
    assert!(!svg.contains("style") && !svg.contains("opacity"));
}

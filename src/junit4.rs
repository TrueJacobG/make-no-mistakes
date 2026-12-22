//! Optional offline comparison of production and test snapshots.
use crate::{Result, Snapshot, sandbox};
use serde_json::{Value, json};
use std::fs;

fn run(production: &Snapshot, tests: &Snapshot, image: &str) -> Result<Value> {
    let dir = tempfile::tempdir_in(std::env::current_dir()?)?;
    let root = dir.path().join("snapshot");
    if production.main.is_empty()
        || production
            .main
            .keys()
            .any(|p| !p.starts_with("src/main/java/"))
        || tests.tests.is_empty()
        || tests.tests.keys().any(|p| !p.starts_with("src/test/java/"))
    {
        return Err("JUnit 4 requires a single root module with main and test sources".into());
    }
    production.stage(&root)?;
    for (path, source) in &tests.tests {
        let file = root.join(path);
        fs::create_dir_all(file.parent().ok_or("missing test parent")?)?;
        fs::write(file, source)?;
    }
    fs::write(
        root.join("TestRun.java"),
        include_str!("../java/TestRun.java"),
    )?;
    let output = sandbox::batch(&root, "@junit4", image)?;
    parse(&output)
}

fn parse(output: &str) -> Result<Value> {
    let words: Vec<_> = output.split_ascii_whitespace().collect();
    let ["junit4", run, failed, ignored, assumptions] = words.as_slice() else {
        return Err("invalid JUnit 4 summary".into());
    };
    Ok(
        json!({"run":run.parse::<u32>()?,"failed":failed.parse::<u32>()?,
        "ignored":ignored.parse::<u32>()?,"assumptions_failed":assumptions.parse::<u32>()?}),
    )
}

pub fn attach(
    report: &mut Value,
    reference: Option<&Snapshot>,
    candidate: &Snapshot,
    review: &mut Value,
) {
    report["scope"] = json!("source review and isolated JUnit 4 runs");
    let Ok(image) = sandbox::image() else {
        report["status"] = json!("inconclusive");
        report["junit4"] = json!({"reason":"offline image unavailable"});
        return;
    };
    let mut suites = vec![("candidate_tests", "after", candidate)];
    if let Some(old) = reference
        && old.tests != candidate.tests
    {
        suites.push(("reference_tests", "before", old));
    }
    let mut evidence = json!({"image":image,"runner":"JUnit 4.13.2"});
    let mut incomplete = false;
    let mut findings = false;
    for (suite, side, tests) in suites {
        let expected = review["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f[side]["test_markers"].as_u64())
            .sum::<u64>();
        let mut results = json!({"expected_markers":expected});
        for (version, production) in [("candidate", Some(candidate)), ("reference", reference)] {
            let Some(production) = production else {
                continue;
            };
            match run(production, tests, &image) {
                Ok(summary) => {
                    if summary["run"] != 0 {
                        review["executed"] = json!(true);
                    }
                    incomplete |= summary["run"] == 0 || summary["run"].as_u64() != Some(expected);
                    findings |= summary["failed"] != 0
                        || summary["ignored"] != 0
                        || summary["assumptions_failed"] != 0;
                    results[version] = summary;
                }
                Err(_) => {
                    incomplete = true;
                    results[version] = json!({"reason":"unsupported layout or isolated JUnit 4 compilation or execution unavailable"});
                }
            }
        }
        evidence[suite] = results;
    }
    if incomplete {
        report["status"] = json!("inconclusive")
    } else if findings && report["status"] != "inconclusive" {
        report["status"] = json!("review_required")
    }
    report["junit4"] = evidence;
}

#[test]
fn rejects_output_beside_counts() {
    assert!(parse("text junit4 1 0 0 0").is_err());
    assert!(parse("junit4 1 0 0 -1").is_err());
}

//! Optional offline comparison of production and test snapshots.
use crate::{Result, Snapshot, sandbox};
use serde_json::{Value, json};
use std::{fs, io::Read, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Four,
    Five,
}

impl Engine {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Four => "junit4",
            Self::Five => "junit5",
        }
    }
}

pub(crate) fn platform() -> Result<Vec<u8>> {
    let path = PathBuf::from(std::env::var_os("MNM_JUNIT5_JAR").ok_or("missing platform")?);
    if !path.is_absolute() || !path.is_file() {
        return Err("invalid platform".into());
    }
    let mut jar = Vec::new();
    fs::File::open(path)?
        .take(2_950_048)
        .read_to_end(&mut jar)?;
    if jar.len() != 2_950_047 {
        return Err("wrong platform length".into());
    }
    Ok(jar)
}

pub(crate) fn run(
    engine: Engine,
    jar: &[u8],
    production: &Snapshot,
    tests: &Snapshot,
    image: &str,
    probes: usize,
    only: Option<&str>,
) -> Result<(Value, Vec<(u64, u64)>)> {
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
        return Err("JUnit requires a single root module with main and test sources".into());
    }
    production.stage(&root)?;
    for (path, source) in &tests.tests {
        let file = root.join(path);
        fs::create_dir_all(file.parent().ok_or("missing test parent")?)?;
        fs::write(file, source)?;
    }
    if engine == Engine::Five {
        fs::write(root.join("platform.jar"), jar)?;
        fs::write(
            root.join("PlatformRun.java"),
            include_str!("../java/PlatformRun.java"),
        )?;
    } else {
        fs::write(
            root.join("TestRun.java"),
            include_str!("../java/TestRun.java"),
        )?;
    }
    fs::write(root.join("Trace.java"), include_str!("../java/Trace.java"))?;
    fs::write(root.join("count"), probes.to_string())?;
    if let Some(only) = only {
        // Written to a file, so that nothing about the name reaches a shell.
        if !only
            .chars()
            .all(|c| c.is_alphanumeric() || "_$.#".contains(c))
        {
            return Err("invalid test name".into());
        }
        fs::write(root.join("only"), only)?;
    }
    let output = sandbox::batch(&root, &format!("@{}", engine.key()), image)?;
    let mut lines = output.lines();
    let summary = parse(engine, lines.next().ok_or("missing summary")?)?;
    let mut trace = Vec::new();
    for i in 0..probes {
        let fields: Vec<_> = lines
            .next()
            .ok_or("missing assertion trace")?
            .split_ascii_whitespace()
            .collect();
        let ["trace", index, passed, failed] = fields.as_slice() else {
            return Err("invalid assertion trace".into());
        };
        if index.parse::<usize>()? != i {
            return Err("unexpected assertion index".into());
        }
        trace.push((passed.parse()?, failed.parse()?));
    }
    if lines.next().is_some() {
        return Err("unexpected runner output".into());
    }
    Ok((summary, trace))
}

fn parse(engine: Engine, output: &str) -> Result<Value> {
    if engine == Engine::Five {
        let parts: Vec<_> = output.split_ascii_whitespace().collect();
        let [
            "junit5",
            run,
            failed,
            ignored,
            aborted,
            methods,
            broken,
            skipped,
        ] = parts.as_slice()
        else {
            return Err("invalid platform summary".into());
        };
        return Ok(
            json!({"run":run.parse::<u32>()?,"failed":failed.parse::<u32>()?,
            "ignored":ignored.parse::<u32>()?,"assumptions_failed":aborted.parse::<u32>()?,
            "methods_started":methods.parse::<u32>()?,"failed_containers":broken.parse::<u32>()?,
            "skipped_containers":skipped.parse::<u32>()?}),
        );
    }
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
    engine: Engine,
    report: &mut Value,
    reference: Option<&Snapshot>,
    candidate: &Snapshot,
    review: &mut Value,
    experiment: Option<usize>,
) {
    let key = engine.key();
    report["scope"] = json!("source review and isolated JUnit runs");
    let jar = if engine == Engine::Five {
        let Ok(bytes) = platform() else {
            report["status"] = json!("inconclusive");
            report[key] = json!({"reason":"set MNM_JUNIT5_JAR to the absolute path of JUnit Platform Console Standalone 1.12.2"});
            return;
        };
        bytes
    } else {
        Vec::new()
    };
    let Ok(image) = sandbox::image() else {
        report["status"] = json!("inconclusive");
        report[key] = json!({"reason":"offline image unavailable"});
        return;
    };
    let mut suites = vec![("candidate_tests", "after", candidate)];
    if let Some(old) = reference
        && old.tests != candidate.tests
    {
        suites.push(("reference_tests", "before", old));
    }
    let mut evidence = json!({"image":image,"runner":if engine==Engine::Five {"JUnit Platform 1.12.2"}else{"JUnit 4.13.2"}});
    let mut incomplete = false;
    let mut candidate_complete = false;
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
            match run(engine, &jar, production, tests, &image, 0, None) {
                Ok((summary, _)) => {
                    if summary["run"] != 0 {
                        review["executed"] = json!(true);
                    }
                    let observed = summary.get("methods_started").unwrap_or(&summary["run"]);
                    let missing = summary["run"] == 0
                        || observed.as_u64() != Some(expected)
                        || (engine == Engine::Five
                            && (summary["failed_containers"] != 0
                                || summary["skipped_containers"] != 0));
                    incomplete |= missing;
                    if suite == "candidate_tests" && version == "candidate" {
                        candidate_complete = !missing;
                    }
                    findings |= summary["failed"] != 0
                        || summary["ignored"] != 0
                        || summary["assumptions_failed"] != 0;
                    results[version] = summary;
                }
                Err(_) => {
                    incomplete = true;
                    results[version] = json!({"reason":"unsupported layout or isolated JUnit compilation or execution unavailable"});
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
    if let Some(limit) = experiment {
        let baseline = &evidence["candidate_tests"]["candidate"];
        let result = if !candidate_complete || !crate::experiment::clean(baseline) {
            Err("requires a complete passing candidate run")
        } else {
            crate::experiment::measure(candidate, limit, baseline, |production, tests, probes| {
                run(engine, &jar, production, tests, &image, probes, None).ok()
            })
        };
        match result {
            Ok(data) => {
                if data["inconclusive"] == true {
                    report["status"] = json!("inconclusive")
                } else if data["review_required"] == true && report["status"] != "inconclusive" {
                    report["status"] = json!("review_required")
                }
                report["experiment"] = data;
            }
            Err(reason) => {
                report["experiment"] = json!({"reason":reason});
                report["status"] = json!("inconclusive")
            }
        }
    }
    report[key] = evidence;
}

#[test]
fn rejects_output_beside_counts() {
    assert!(parse(Engine::Four, "text junit4 1 0 0 0").is_err());
    assert!(parse(Engine::Four, "junit4 1 0 0 -1").is_err());
}

use std::process::Command;
#[test]
fn plans_threshold_without_execution() {
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .args(["plan", "47329"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    for n in [47328, 47329, 47330] {
        assert!(result["inputs"].as_array().unwrap().contains(&n.into()));
    }
}

#[test]
fn missing_isolation_fails_closed() {
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .env("PATH", "")
        .arg("doctor")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()["status"],
        "inconclusive"
    );
}

#[test]
#[ignore = "requires the public ByteUnits clone and local Docker image"]
fn byteunits_demo_and_real_control() {
    let repo = "benchmarks/0a/byteunits";
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
            .args(args)
            .output()
            .unwrap();
        let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(output.status.success(), "{result}");
        result
    };
    let demo = run(&["demo", repo]);
    assert_eq!(demo["status"], "difference_observed");
    assert_eq!(demo["smallest_observed"]["input"], 1024);
    assert_eq!(demo["smallest_observed"]["before"]["value"], "1 KiB");
    assert_eq!(demo["test_review"]["test_sources_changed"], false);
    let control = run(&[
        "compare",
        repo,
        "20c623a^",
        "20c623a",
        "com.jakewharton.byteunits.BinaryByteUnit",
        "format",
        "long",
    ]);
    assert_eq!(control["status"], "no_difference_observed");
}

#[test]
#[ignore = "uses the pinned ByteUnits checkout and Docker"]
fn automatic_check_from_repo() {
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir("benchmarks/0a/check-byteunits")
        .arg("check")
        .output()
        .unwrap();
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(output.status.success(), "{result}");
    assert_eq!(result["status"], "no_difference_observed");
    let methods = result["methods"].as_array().unwrap();
    assert!(methods.iter().any(|m| m["method"]
        == "com.jakewharton.byteunits.BinaryByteUnit.format(long)"
        && m["tests_after"].as_array().is_some_and(|t| !t.is_empty())));
    assert!(
        result["unsupported_after"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
}

#[test]
#[ignore = "uses the pinned ByteUnits checkout and Docker"]
fn local_edit_and_untracked_overloads() {
    let dir = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let repo = dir.path();
    assert!(
        Command::new("git")
            .args([
                "clone",
                "--quiet",
                "--no-hardlinks",
                "benchmarks/0a/check-byteunits"
            ])
            .arg(repo)
            .status()
            .unwrap()
            .success()
    );
    let root = repo.join("src/main/java");
    let file = root.join("com/jakewharton/byteunits/BinaryByteUnit.java");
    let src = std::fs::read_to_string(&file).unwrap();
    std::fs::write(file, src.replace("count >= 1024d", "count > 1024d")).unwrap();
    std::fs::write(root.join("Extra.java"),"public class Extra { public static long f(int i){return i;} public static long f(long i){return i;} }").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(repo)
        .arg("check")
        .output()
        .unwrap();
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["status"], "difference_observed", "{result}");
    assert_eq!(result["candidate_only"], 2);
    assert!(
        result["methods"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["smallest_observed"]["input"] == 1024)
    );
}

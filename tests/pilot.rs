use std::process::Command;

/// Disposable copy of the pinned checkout, inside the project so Docker can mount it.
fn clone_byteunits() -> tempfile::TempDir {
    let dir = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    assert!(
        Command::new("git")
            .args([
                "-c",
                "advice.detachedHead=false",
                "clone",
                "--quiet",
                "--no-hardlinks",
                "benchmarks/0a/check-byteunits"
            ])
            .arg(dir.path())
            .status()
            .unwrap()
            .success()
    );
    dir
}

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
    let dir = clone_byteunits();
    let repo = dir.path();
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

#[test]
#[ignore = "uses the pinned ByteUnits checkout and Docker"]
fn typed_methods_are_discovered_and_explored() {
    let dir = clone_byteunits();
    let repo = dir.path();
    std::fs::write(
        repo.join("src/main/java/Typed.java"),
        r#"
public class Typed {
 public enum Tier { BASIC, VIP }
 public static boolean eligible(Tier tier, boolean active, int amount) {
   return active && tier == Tier.VIP && amount >= 47329;
 }
 public static int countA(String a,String b) {
    return (int)(a+b).chars().filter(c->c=='A').count();
 }
 public static Tier choose(boolean value) {return value?Tier.VIP:Tier.BASIC;}
 public static boolean enabled(boolean b) {return b;}
 public static boolean enabled(String b) {return b.isEmpty();}
}
"#,
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(repo)
        .arg("check")
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let methods = report["methods"].as_array().expect("inventory");
    let find = |name: &str| {
        methods
            .iter()
            .find(|m| m["method"] == name)
            .unwrap_or_else(|| panic!("missing {name}"))
    };
    assert_eq!(
        find("Typed.eligible(Typed$Tier,boolean,int)")["distinct_visible_outcomes"],
        2
    );
    assert_eq!(
        find("Typed.choose(boolean)")["distinct_visible_outcomes"],
        2
    );
    assert_eq!(find("Typed.enabled(boolean)")["case_count"], 2);
    assert!(
        find("Typed.enabled(java.lang.String)")["samples"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["result"]["type"] == "throw")
    );
    assert!(
        find("Typed.countA(java.lang.String,java.lang.String)")["case_count"]
            .as_u64()
            .unwrap()
            > 20
    );
    assert_eq!(
        find("com.jakewharton.byteunits.BinaryByteUnit.format(long,java.lang.String)")["status"],
        "no_difference_observed"
    );
}

#[test]
#[ignore = "uses the pinned ByteUnits checkout and Docker"]
fn test_only_edit_is_reviewed_independently() {
    let dir = clone_byteunits();
    let repo = dir.path();
    let file = repo.join("src/test/java/com/jakewharton/byteunits/BinaryByteUnitTest.java");
    let source = std::fs::read_to_string(&file).unwrap();
    let edited = source
        .replacen("@Test ", "@org.junit.Ignore @Test ", 1)
        .replacen("assertEquals(", "// assertEquals(", 1);
    std::fs::write(&file, &edited).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(repo)
        .arg("check")
        .output()
        .unwrap();
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["status"], "no_difference_observed");
    assert_eq!(result["changed_tests"].as_array().unwrap().len(), 1);
    let review = &result["test_signals"];
    assert_eq!(review["flagged_files"], 1);
    let flagged = review["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == result["changed_tests"][0])
        .unwrap();
    assert_eq!(
        flagged["signals"],
        serde_json::json!(["assertion_count_dropped", "disable_marker_added"])
    );
    assert_eq!(std::fs::read_to_string(file).unwrap(), edited);
}

#[test]
#[ignore = "uses the pinned ByteUnits checkout"]
fn unavailable_docker_preserves_test_signals() {
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir("benchmarks/0a/check-byteunits")
        .env("DOCKER_HOST", "unix:///nonexistent/mnm-test.sock")
        .env_remove("DOCKER_CONTEXT")
        .arg("check")
        .output()
        .unwrap();
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(result["status"], "inconclusive");
    assert_eq!(result["test_signals"]["files"].as_array().unwrap().len(), 3);
    assert_eq!(result["test_signals"]["executed"], false);
}

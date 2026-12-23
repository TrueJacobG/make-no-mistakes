mod cases;
mod check;
mod decisions;
mod experiment;
mod explore;
mod fetch;
mod inputs;
mod junit;
mod outline;
mod protect;
mod questions;
mod review;
mod sandbox;
mod scenario;
mod snapshot;
mod test_methods;
mod test_signals;
use serde_json::{Value, json};
use snapshot::Snapshot;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
struct Target {
    class: String,
    method: String,
    kind: String,
}

const CHECK_USAGE: &str = "mnm check [repo] [--base REF] [--fetch]";
const AUDIT_USAGE: &str =
    "mnm audit [--junit4|--junit5] [--assertions|--mutate N] [repo] [--base REF]";
const COMMANDS: &[&str] = &[
    CHECK_USAGE,
    AUDIT_USAGE,
    explore::USAGE,
    questions::USAGE,
    review::USAGE,
    "mnm compare REPO BEFORE AFTER CLASS METHOD int|long [STRATEGY]",
    "mnm demo REPO [STRATEGY]",
    "mnm plan [INTEGER ...]",
    "mnm doctor",
];

fn help(all_commands: bool) -> Value {
    let mut report = json!({
        "status": "help",
        "usage": CHECK_USAGE,
        "summary": "Compare sampled Java behavior and scan test sources in a trusted Gradle repository. Defaults to the current directory.",
        "options": {
            "--base REF": "Compare the working tree with the merge base of HEAD and a local Git reference.",
            "--fetch": "Run Gradle build scripts with network access to resolve dependencies. Only use on trusted builds."
        },
        "results": "Inspect status, partial, unverified_changes and test_signals. Project tests are not executed.",
        "exit_codes": {"0":"Completed, including observed differences.", "2":"Inconclusive, failed methods or invalid arguments."}
    });
    if all_commands {
        report["commands"] = json!(COMMANDS);
        report["strategies"] = json!(["combined", "boundary", "changed", "random"]);
    }
    report
}

fn run() -> Result<Value> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let mut demo = false;
    let (repo, base, head, class, method, kind, optional) = match args.as_slice() {
        [flag] if matches!(flag.as_str(), "-h" | "--help") => return Ok(help(true)),
        [cmd, flag] if cmd == "check" && matches!(flag.as_str(), "-h" | "--help") => {
            return Ok(help(false));
        }
        [cmd, flag] if cmd == "explore" && matches!(flag.as_str(), "-h" | "--help") => {
            return Ok(json!({
                "status":"help","usage":explore::USAGE,
                "summary":"Run the current version alone over every supported method and keep what each call did under .mnm/.local. A later run of the same sources continues where it stopped.",
                "options":{"--fetch":"Run Gradle build scripts with network access to resolve dependencies. Only use on trusted builds."},
                "exit_codes":{"0":"Completed.","2":"Nothing ran, a method failed or invalid arguments."}
            }));
        }
        [cmd, rest @ ..] if cmd == "explore" => return explore::run(rest),
        [cmd, flag] if cmd == "questions" && matches!(flag.as_str(), "-h" | "--help") => {
            return Ok(json!({
                "status":"help","usage":questions::USAGE,
                "summary":"Run the current version alone and ask about the behavior it showed: one question for each method, parameter, class of input and outcome. Returned text is shown. Saved decisions are checked against what the code did: contradicted ones are reported as violated, ones that could not be run as not checked.",
                "options":{"--fetch":"Run Gradle build scripts with network access to resolve dependencies. Only use on trusted builds.","--answer":"Read answers as JSON on standard input and save them under .mnm/decisions/. Pass the report's snapshot.","--protection":"For each satisfied decision that names a test, run that test alone, then change the decided method in disposable copies and require the test to fail. Slow: it explores the project again for each change."},
                "exit_codes":{"0":"Completed.","2":"Nothing ran, a method failed or invalid arguments."}
            }));
        }
        [cmd, rest @ ..] if cmd == "questions" => return questions::run(rest),
        [cmd, rest @ ..] if cmd == "review" => return review::run(rest),
        [cmd, rest @ ..] if cmd == "check" => return check::check(rest, false),
        [cmd, flag] if cmd == "audit" && matches!(flag.as_str(), "-h" | "--help") => {
            return Ok(json!({
                "status":"help","usage":AUDIT_USAGE,
                "summary":"Review all recognized Java tests, including unchanged files. In source-only mode only test edits affect automatic reference selection. By default no builds, downloads or project tests run.",
                "options":{"--assertions":"Trace candidate assertion statements in disposable copies with an explicit runner.","--mutate N":"Trace assertions and try up to N candidate mutants (1-24). Requires an explicit runner.","--junit5":"Run Jupiter and Vintage tests offline in Docker with MNM_JUNIT5_JAR. Use only on trusted single-module projects.","--junit4":"Run current and previous tests against both production snapshots in offline Docker. Use only on trusted, single-module JUnit 4 projects."},
            "results":"Inspect test_signals.files[].methods and incomplete_files. Expectations remain unverified.",
                "exit_codes":{"0":"Scan completed, including findings.","2":"Missing tests, incomplete scan or invalid arguments."}
            }));
        }
        [cmd, rest @ ..] if cmd == "audit" => return check::check(rest, true),
        [cmd] if cmd == "doctor" => {
            return Ok(json!({"docker_image":sandbox::image()?,"isolation":"not exercised"}));
        }
        [cmd, ns @ ..] if cmd == "plan" => {
            let literals = ns
                .iter()
                .map(|n| n.parse())
                .collect::<std::result::Result<Vec<i64>, _>>()?;
            return Ok(json!({"inputs":inputs::generate("combined",&literals,false)}));
        }
        [cmd, repo, rest @ ..] if cmd == "demo" => {
            demo = true;
            let rev = "20c623a91051a3ea0e75c218dc6aa44233b3d246";
            (
                repo,
                rev,
                rev,
                "com.jakewharton.byteunits.BinaryByteUnit",
                "format",
                "long",
                rest,
            )
        }
        [cmd, repo, a, b, c, m, k, rest @ ..] if cmd == "compare" => (
            repo,
            a.as_str(),
            b.as_str(),
            c.as_str(),
            m.as_str(),
            k.as_str(),
            rest,
        ),
        _ => return Err(COMMANDS.join(" | ").into()),
    };
    let strategy = optional.first().map(String::as_str).unwrap_or("combined");
    if optional.len() > 1
        || !matches!(strategy, "combined" | "boundary" | "random" | "changed")
        || !matches!(kind, "int" | "long")
    {
        return Err(COMMANDS.join(" | ").into());
    }
    let target = Target {
        class: class.into(),
        method: method.into(),
        kind: kind.into(),
    };
    let a = Snapshot::read(repo, base)?;
    let mut b = Snapshot::read(repo, head)?;
    if demo {
        b.demo()?
    }
    let literals = snapshot::changed(&a, &b);
    let probes = inputs::generate(strategy, &literals, kind == "int");
    if probes.is_empty() || probes.len() > 400 {
        return Err("inconclusive: empty plan or more than 400 inputs".into());
    }
    let image = sandbox::image()?;
    let observe = |s: &Snapshot| -> Result<Vec<Value>> {
        let dir = tempfile::Builder::new()
            .prefix(".mnm-")
            .tempdir_in(std::env::current_dir()?)?;
        let snapshot = dir.path().join("snapshot");
        s.stage(&snapshot)?;
        sandbox::execute(&snapshot, &target, &probes, &image)
    };
    let before = observe(&a)?;
    let after = observe(&b)?;
    let witnesses = differences(&probes, &before, &after, demo);
    let status = if witnesses.is_empty() {
        "no_difference_observed"
    } else {
        "difference_observed"
    };
    let changed_tests = a.tests != b.tests;
    Ok(json!({
        "status":status, "study":"0A-pilot", "synthetic":demo,
        "reference":a.rev, "candidate":b.rev,
        "comparison":"exact typed result or exception class",
        "repeat_order":"forward then reverse", "repeats_per_side":2,
        "method":format!("{class}.{method}({kind})"),
        "image":image, "strategy":strategy, "seed":42,
        "inputs":probes, "changed_literals":literals,
        "smallest_observed":witnesses.first(), "differences":witnesses,
        "intent":"unresolved",
        "test_review":{
            "before":a.test_links(&target),"after":b.test_links(&target),
            "test_sources_changed":changed_tests,
            "basis":"source name and reference hints only; tests not executed"
        }
    }))
}
fn main() {
    let start = std::time::Instant::now();
    let (mut value, exit) = match run() {
        Ok(v) => {
            let code = if v["status"] == "inconclusive" || v["failed"].as_u64().unwrap_or(0) > 0 {
                2
            } else {
                0
            };
            (v, code)
        }
        Err(e) => (json!({"status":"inconclusive","reason":e.to_string()}), 2),
    };
    value["schema"] = json!("mnm.pilot.1");
    value["elapsed_ms"] = json!(start.elapsed().as_millis());
    println!("{}", serde_json::to_string_pretty(&value).unwrap());
    std::process::exit(exit)
}

fn safe(v: &Value, demo: bool) -> Value {
    if !demo && v["type"] == "java.lang.String" {
        json!({"type":"java.lang.String","redacted":true})
    } else {
        let mut shown = v.clone();
        // The layout only says which objects can be compared.
        if let Some(fields) = shown.as_object_mut() {
            fields.remove("layout");
        }
        shown
    }
}

fn differences(probes: &[i64], before: &[Value], after: &[Value], demo: bool) -> Vec<Value> {
    let mut indices: Vec<_> = (0..probes.len())
        .filter(|&i| before[i] != after[i])
        .collect();
    indices.sort_by_key(|&i| probes[i].unsigned_abs());
    indices
        .iter()
        .map(|&i| json!({"input":probes[i],"before":safe(&before[i],demo),"after":safe(&after[i],demo)}))
        .collect()
}

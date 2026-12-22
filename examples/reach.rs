//! Runs `mnm check` on recorded commits and adds up `changed_members`, as described in
//! `benchmarks/reach/README.md`. Full reports stay in the clones folder. The results file holds
//! counts and skip reasons only.
//!
//! cargo run --release --example reach -- MNM CLONES OUT [--fetch] [--project owner/name]...
//!
//! Each project needs a disposable clone at `CLONES/name`. This checks out every commit there.
//! `--fetch` passes `mnm check --fetch`, which runs the project's build scripts with network access.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const RESULTS: [&str; 7] = [
    "compared",
    "new",
    "removed",
    "failed",
    "not_run",
    "skipped",
    "not_compiled",
];

#[derive(Default)]
struct Totals {
    commits: u64,
    /// Commits whose run gave no list, so their members are unknown.
    without_list: u64,
    results: BTreeMap<String, u64>,
    /// Skipped members known to be private now.
    private_skipped: u64,
    /// Members each reason applies to.
    reasons: BTreeMap<String, u64>,
    /// Members for which the reason is the only one.
    sole_reasons: BTreeMap<String, u64>,
    declarations: u64,
}

impl Totals {
    fn add(&mut self, other: &Totals) {
        self.commits += other.commits;
        self.without_list += other.without_list;
        self.private_skipped += other.private_skipped;
        self.declarations += other.declarations;
        for (into, from) in [
            (&mut self.results, &other.results),
            (&mut self.reasons, &other.reasons),
            (&mut self.sole_reasons, &other.sole_reasons),
        ] {
            for (key, count) in from {
                *into.entry(key.clone()).or_default() += count;
            }
        }
    }

    fn of(&self, result: &str) -> u64 {
        self.results.get(result).copied().unwrap_or(0)
    }

    /// Compared and new members, out of all members except removed ones.
    fn headline(&self) -> (u64, u64) {
        let all: u64 = self.results.values().sum();
        (
            self.of("compared") + self.of("new"),
            all - self.of("removed"),
        )
    }

    /// The headline, with what it leaves out. A run without a list has an unknown size.
    fn sentence(&self) -> String {
        let (reached, units) = self.headline();
        let mut text = format!("{reached} of {units} changed members reached");
        if self.without_list > 0 {
            text += &format!(
                "\n{} of {} commits gave no list, so their members are not counted",
                self.without_list, self.commits
            );
        }
        text
    }

    fn json(&self) -> Value {
        let (reached, units) = self.headline();
        json!({"commits":self.commits,"commits_without_list":self.without_list,
            "reached":reached,"units":units,"results":self.results,
            "private_skipped":self.private_skipped,
            "reasons":self.reasons,"sole_reasons":self.sole_reasons,
            "declarations":self.declarations})
    }
}

/// The counts of one report. A report without a list still counts as a commit.
fn count(report: Option<&Value>) -> Totals {
    let mut totals = Totals {
        commits: 1,
        ..Totals::default()
    };
    let Some(members) = report.and_then(|r| r["changed_members"].as_array()) else {
        totals.without_list = 1;
        return totals;
    };
    let report = report.expect("a list comes from a report");
    for member in members {
        let result = member["result"].as_str();
        let result = result.filter(|r| RESULTS.contains(r)).unwrap_or("unknown");
        *totals.results.entry(result.into()).or_default() += 1;
        // Reasons from the old version say nothing about the method as it is now.
        let private = member["access"] == "private" && member["reasons_from"].is_null();
        totals.private_skipped += u64::from(private);
        let reasons = member["reasons"].as_array().map_or(&[][..], Vec::as_slice);
        for reason in reasons.iter().filter_map(Value::as_str) {
            *totals.reasons.entry(reason.into()).or_default() += 1;
            if reasons.len() == 1 {
                *totals.sole_reasons.entry(reason.into()).or_default() += 1;
            }
        }
    }
    totals.declarations = report["unverified_changes"].as_array().map_or(0, |all| {
        let all = all.iter().filter_map(Value::as_str);
        all.filter(|c| c.ends_with(" (declarations)")).count() as u64
    });
    totals
}

/// A reason as it may be published, without local paths.
fn published(reason: &str) -> String {
    let reason = reason.split(" at path ").next().unwrap_or_default();
    let words = reason.split(' ').map(|word| {
        let path = word.contains(['/', '\\']);
        if path { "<path>" } else { word }
    });
    words.collect::<Vec<_>>().join(" ")
}

fn hex(id: &Value) -> Result<&str, String> {
    let id = id.as_str().unwrap_or_default();
    if id.len() != 40 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("a commit is not a full object name".into());
    }
    Ok(id)
}

/// Runs one commit. Every failure becomes part of the entry, so no commit is dropped.
fn run(mnm: &Path, clone: &Path, commit: &str, parent: &str, fetch: bool) -> (Value, Totals) {
    let started = std::time::Instant::now();
    let git = |args: &[&str]| {
        let out = Command::new("git").arg("-C").arg(clone).args(args).output();
        out.is_ok_and(|o| o.status.success())
    };
    let (mut report, mut exit, mut error) = (None, None, None);
    // A redirected hooks path could run a hook that the checked out commit brings.
    if git(&["config", "--get", "core.hooksPath"]) {
        error = Some("the clone sets core.hooksPath".to_owned());
    } else if !git(&["checkout", "--quiet", "--detach", commit]) {
        error = Some("cannot check out the commit".to_owned());
    } else {
        let mut command = Command::new(mnm);
        command.arg("check").arg(clone).args(["--base", parent]);
        if fetch {
            command.arg("--fetch");
        }
        match command.output() {
            Ok(output) => {
                exit = output.status.code();
                report = serde_json::from_slice::<Value>(&output.stdout).ok();
                if report.is_none() {
                    error = Some("MNM printed no report".to_owned());
                }
            }
            Err(e) => error = Some(format!("cannot run MNM: {}", e.kind())),
        }
    }
    let totals = count(report.as_ref());
    // A report can give a reason and still list members, as after a failed fetch.
    let reason = report.as_ref().and_then(|r| r["reason"].as_str());
    if error.is_none() && (totals.without_list == 1 || reason.is_some()) {
        error = Some(published(reason.unwrap_or("no list")));
    }
    let mut entry = totals.json();
    entry["commit"] = json!(commit);
    entry["parent"] = json!(parent);
    entry["exit"] = json!(exit);
    entry["seconds"] = json!(started.elapsed().as_secs());
    entry["error"] = json!(error);
    entry["image"] = json!(report.as_ref().map(|r| &r["image"]));
    if let Some(report) = report {
        let path = clone.join(format!(".git/mnm-reach-{commit}.json"));
        if std::fs::write(&path, report.to_string()).is_err() {
            eprintln!("could not keep the report of {commit}");
        }
    }
    (entry, totals)
}

fn reach() -> Result<(), String> {
    let usage = "reach MNM CLONES OUT [--fetch] [--project owner/name]...";
    let mut args = std::env::args().skip(1);
    let mut next = || args.next().ok_or(usage);
    let (mnm, clones, out) = (next()?, next()?, next()?);
    let (mut fetch, mut wanted) = (false, Vec::new());
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--fetch" => fetch = true,
            "--project" => wanted.push(args.next().ok_or(usage)?),
            _ => return Err(usage.into()),
        }
    }
    let mnm = std::fs::canonicalize(mnm).map_err(|_| "MNM binary not found")?;
    let list: Value = serde_json::from_str(include_str!("../benchmarks/reach/commits.json"))
        .map_err(|_| "invalid commit list")?;
    let listed = list["projects"].as_array().ok_or("invalid commit list")?;
    if let Some(unknown) = wanted
        .iter()
        .find(|w| !listed.iter().any(|p| p["project"] == w.as_str()))
    {
        return Err(format!("{unknown} is not in the commit list"));
    }
    let mut all = Totals::default();
    let mut projects = Vec::new();
    for project in listed {
        let name = project["project"].as_str().ok_or("invalid commit list")?;
        if !wanted.is_empty() && !wanted.iter().any(|w| w == name) {
            continue;
        }
        let folder = name.rsplit('/').next().ok_or("invalid commit list")?;
        let clone: PathBuf = std::fs::canonicalize(Path::new(&clones).join(folder))
            .map_err(|_| format!("no clone of {name}"))?;
        let mut totals = Totals::default();
        let mut commits = Vec::new();
        for pair in project["commits"].as_array().ok_or("invalid commit list")? {
            let (commit, parent) = (hex(&pair["commit"])?, hex(&pair["parent"])?);
            let (entry, counted) = run(&mnm, &clone, commit, parent, fetch);
            eprintln!(
                "{name} {} {}/{}",
                &commit[..10],
                entry["reached"],
                entry["units"]
            );
            totals.add(&counted);
            commits.push(entry);
        }
        all.add(&totals);
        projects.push(
            json!({"project":name,"revision":project["revision"],"totals":totals.json(),
            "commits":commits}),
        );
    }
    let revision = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok());
    let results = json!({"fetch":fetch,
        "mnm_revision":revision.as_deref().map(str::trim),
        "platform":format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        "totals":all.json(),"projects":projects});
    let text = serde_json::to_string_pretty(&results).map_err(|_| "invalid results")?;
    std::fs::write(out, text + "\n").map_err(|_| "cannot write the results")?;
    println!("{}", all.sentence());
    Ok(())
}

fn main() {
    if let Err(error) = reach() {
        eprintln!("{error}");
        std::process::exit(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({
            "changed_members": [
                {"member":"p.A.a()","result":"compared"},
                {"member":"p.A.b()","result":"new"},
                {"member":"p.A.c()","result":"removed"},
                {"member":"p.A.d()","result":"skipped","access":"private","reasons":["not_public"]},
                {"member":"p.A.e()","result":"skipped","access":"public",
                    "reasons":["owner_abstract","return_type:p.A"]},
                {"member":"p.A.f()","result":"not_compiled"},
            ],
            "unverified_changes": ["p.A (declarations)", "p.A.d()"],
        })
    }

    #[test]
    fn members_add_up_and_reasons_are_counted() {
        let totals = count(Some(&sample()));
        assert_eq!(totals.headline(), (2, 5));
        assert_eq!(totals.results.values().sum::<u64>(), 6);
        assert_eq!(totals.private_skipped, 1);
        assert_eq!(totals.declarations, 1);
        assert_eq!(totals.reasons["owner_abstract"], 1);
        assert_eq!(totals.sole_reasons.len(), 1);
        assert_eq!(totals.sole_reasons["not_public"], 1);
    }

    #[test]
    fn a_method_that_stopped_being_private_is_not_counted_as_private() {
        let report = json!({"changed_members":[{"member":"p.A.a()","result":"skipped",
            "access":"private","reasons":["not_public"],"reasons_from":"before"}]});
        let totals = count(Some(&report));
        assert_eq!(totals.private_skipped, 0);
        assert_eq!(totals.sole_reasons["not_public"], 1);
    }

    #[test]
    fn the_headline_says_which_commits_it_leaves_out() {
        let mut all = count(Some(&sample()));
        assert_eq!(all.sentence(), "2 of 5 changed members reached");
        all.add(&count(None));
        assert_eq!(
            all.sentence(),
            "2 of 5 changed members reached\n\
             1 of 2 commits gave no list, so their members are not counted"
        );
    }

    #[test]
    fn a_published_reason_holds_no_path() {
        for (reason, expected) in [
            (
                "missing merge base; select --base REF",
                "missing merge base; select --base REF",
            ),
            (
                "No space left at path \"/Users/a b/.mnm-1\"",
                "No space left",
            ),
            (
                "cannot read /Users/a/x.java today",
                "cannot read <path> today",
            ),
            ("bad C:\\Users\\a", "bad <path>"),
        ] {
            assert_eq!(published(reason), expected);
        }
    }

    #[test]
    fn a_failed_run_is_a_commit_without_a_list() {
        let mut all = Totals::default();
        all.add(&count(Some(&sample())));
        all.add(&count(Some(
            &json!({"status":"inconclusive","reason":"boom"}),
        )));
        all.add(&count(None));
        assert_eq!((all.commits, all.without_list), (3, 2));
        assert_eq!(all.headline(), (2, 5));
    }

    #[test]
    fn the_recorded_commit_list_is_readable() {
        let list: Value =
            serde_json::from_str(include_str!("../benchmarks/reach/commits.json")).unwrap();
        let projects = list["projects"].as_array().unwrap();
        assert_eq!(projects.len(), 5);
        for pair in projects
            .iter()
            .flat_map(|p| p["commits"].as_array().unwrap())
        {
            hex(&pair["commit"]).unwrap();
            hex(&pair["parent"]).unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_report_is_counted_and_kept_beside_the_clone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("mnm-reach-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clone = dir.join("clone");
        let git = |args: &[&str]| {
            let out = Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args(["-c", "commit.gpgsign=false", "-C"])
                .arg(&clone)
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "{args:?}");
            String::from_utf8(out.stdout).unwrap().trim().to_owned()
        };
        std::fs::create_dir_all(&clone).unwrap();
        git(&["init", "--quiet"]);
        git(&["commit", "--quiet", "--allow-empty", "-m", "one"]);
        let head = git(&["rev-parse", "HEAD"]);
        let mnm = dir.join("mnm");
        std::fs::write(&mnm, format!("#!/bin/sh\necho '{}'\n", sample())).unwrap();
        std::fs::set_permissions(&mnm, std::fs::Permissions::from_mode(0o755)).unwrap();
        let (entry, totals) = run(&mnm, &clone, &head, &head, false);
        assert_eq!(entry["error"], Value::Null, "{entry}");
        assert_eq!(totals.headline(), (2, 5));
        assert!(clone.join(format!(".git/mnm-reach-{head}.json")).is_file());
        // A run that says why it fell short, such as a failed fetch, is not a clean one.
        let mut short = sample();
        short["reason"] = json!("dependency fetch failed");
        std::fs::write(&mnm, format!("#!/bin/sh\necho '{short}'\n")).unwrap();
        let (entry, totals) = run(&mnm, &clone, &head, &head, true);
        assert_eq!(entry["error"], "dependency fetch failed", "{entry}");
        assert_eq!(totals.headline(), (2, 5));
        // A relative hooks path would let a checked out commit bring its own hook.
        git(&["config", "core.hooksPath", "hooks"]);
        let (entry, _) = run(&mnm, &clone, &head, &head, false);
        assert_eq!(entry["error"], "the clone sets core.hooksPath");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_clone_commit_is_kept_with_its_error() {
        let dir = std::env::temp_dir();
        let (entry, totals) = run(
            Path::new("mnm"),
            &dir.join("no-such-clone"),
            "0000000000000000000000000000000000000000",
            "0000000000000000000000000000000000000000",
            false,
        );
        assert_eq!(entry["error"], "cannot check out the commit");
        assert_eq!(totals.without_list, 1);
    }
}

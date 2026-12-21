use crate::{
    Result, Snapshot, Target,
    fetch::{self, Libraries},
    inputs, sandbox,
    snapshot::{self, git},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn revisions(
    repo: &str,
    base: Option<&str>,
    fetching: bool,
) -> Result<(Option<Snapshot>, Snapshot, String)> {
    let root = git(repo, &["rev-parse", "--show-toplevel"])?;
    let repo = root.trim_end_matches('\n');
    let head = git(repo, &["rev-parse", "--verify", "HEAD"])?;
    let head = head.trim();
    let mut candidate = Snapshot::working(repo, head)?;
    let current = Snapshot::optional(repo, head)?;
    // A fetching build can read any file, so then every local edit counts.
    let mut edited = current
        .as_ref()
        .is_none_or(|old| old.main != candidate.main || old.tests != candidate.tests);
    if fetching && !edited {
        edited = fetch::differs_from_head(repo)?;
    }
    if !edited {
        candidate.rev = head.to_owned()
    }
    let default = git(
        repo,
        &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
    )
    .ok();
    let target = base.or_else(|| default.as_deref().map(str::trim));
    if let Some(name) = target {
        if name.starts_with('-') {
            return Err("invalid --base".into());
        }
        let merge = git(repo, &["merge-base", name, head])
            .map_err(|_| "missing merge base; select --base REF or fetch history")?;
        if base.is_some() || merge.trim() != head {
            return Ok((
                Snapshot::optional(repo, merge.trim())?,
                candidate,
                format!("merge-base with {name}"),
            ));
        }
    }
    if edited {
        return Ok((current, candidate, "local edits vs HEAD".into()));
    }
    let parents = git(repo, &["rev-list", "--parents", "-1", head])?;
    if let Some(parent) = parents.split_whitespace().nth(1) {
        return Ok((
            Snapshot::optional(repo, parent)?,
            candidate,
            "last commit vs first parent".into(),
        ));
    }
    Ok((
        None,
        candidate,
        "no parent available; candidate only".into(),
    ))
}

use crate::cases::Cases;

struct Observed {
    target: Target,
    cases: Cases,
    outcomes: Result<Vec<Value>>,
}
#[derive(Default)]
struct Inventory {
    methods: BTreeMap<String, Observed>,
    skipped: Vec<String>,
    uncompiled: BTreeSet<String>,
}

fn inventory(
    s: &Snapshot,
    ints: &[i64],
    longs: &[i64],
    literals: &[i64],
    image: &str,
    libraries: Option<&Libraries>,
) -> Result<Inventory> {
    let dir = tempfile::tempdir_in(std::env::current_dir()?)?;
    let path = dir.path().join("snapshot");
    s.stage(&path)?;
    if let Some(libraries) = libraries {
        libraries.stage(&path, s.modules().into_keys())?;
    }
    let discovery = sandbox::batch(&path, "@inventory", image)?;
    let mut inventory = Inventory::default();
    let mut plan = String::new();
    let mut remaining = 8_000_000usize;
    let mut execution_order = Vec::new();
    if discovery.lines().last() != Some("end") {
        return Err("incomplete method inventory".into());
    }
    let modules = s.modules().into_keys().collect::<Vec<_>>();
    let mut current = None;
    for line in discovery.lines().take_while(|line| *line != "end") {
        if let Some(index) = line.strip_prefix("module ") {
            current = Some(index.parse::<usize>()?);
            continue;
        }
        if let Some(index) = line.strip_prefix("uncompiled ") {
            let module = modules.get(index.parse::<usize>()?);
            inventory
                .uncompiled
                .insert(module.ok_or("unknown module")?.to_string());
            continue;
        }
        if let Some(method) = line.strip_prefix("skip ") {
            inventory.skipped.push(method.to_owned());
            continue;
        }
        let fields: Vec<_> = line.split_whitespace().collect();
        let ["run", class, method, spec] = fields.as_slice() else {
            return Err("invalid inventory".into());
        };
        let cases = Cases::plan(spec, ints, longs, literals)?;
        let key = format!("{class}.{method}({})", cases.signature);
        let target = Target {
            class: class.to_string(),
            method: method.to_string(),
            kind: cases.signature.clone(),
        };
        let module = current.ok_or("invalid inventory")?;
        let id = inventory.methods.len();
        if id >= 128 {
            return Err("too many public methods for the pilot".into());
        }
        let wire = cases.wire();
        remaining = remaining
            .checked_sub(wire.len())
            .ok_or("typed plan exceeds 8 MB")?;
        std::fs::write(path.join(format!("cases-{id}")), wire)?;
        execution_order.push(key.clone());
        plan.push_str(&format!(
            "{id} {module} {class} {method} {}\n",
            cases.signature
        ));
        if inventory
            .methods
            .insert(
                key,
                Observed {
                    target,
                    cases,
                    outcomes: Err("no execution".into()),
                },
            )
            .is_some()
        {
            return Err("duplicate method".into());
        }
    }
    if !plan.is_empty() {
        std::fs::write(path.join("plan"), &plan)?;
        let data = sandbox::batch(&path, "@cases", image)?;
        let mut lines = data.lines();
        for (id, key) in execution_order.into_iter().enumerate() {
            let entry = inventory
                .methods
                .get_mut(&key)
                .ok_or("missing execution target")?;
            entry.outcomes = decode(&mut lines, &id.to_string(), entry.cases.rows.len())?;
        }
        if lines.next() != Some("end") || lines.next().is_some() {
            return Err("invalid execution trailer".into());
        }
    }
    Ok(inventory)
}

fn decode(lines: &mut std::str::Lines<'_>, id: &str, count: usize) -> Result<Result<Vec<Value>>> {
    if lines.next() != Some(&format!("run {id}")) {
        return Err("mismatched method id".into());
    }
    let mut raw = String::new();
    loop {
        let item = lines.next().ok_or("truncated method results")?;
        if item == "done" {
            break;
        }
        raw.push_str(item);
        raw.push('\n');
    }
    Ok(sandbox::parse(&raw, &(0..count as i64).collect::<Vec<_>>()))
}

/// A public class is declared in the file named after it.
fn files_of(classes: &[&str]) -> BTreeSet<String> {
    classes
        .iter()
        .map(|class| {
            let outer = class.split('$').next().unwrap_or(class);
            format!("{}.java", outer.replace('.', "/"))
        })
        .collect()
}

/// Edited main sources with no method compared. Other files can make their module look covered.
fn unverified_files<'a>(a: &'a Snapshot, b: &'a Snapshot, compared: &[&str]) -> Vec<&'a str> {
    let files = files_of(compared);
    a.main
        .keys()
        .chain(b.main.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|path| a.main.get(*path) != b.main.get(*path))
        .filter(|path| {
            // `module-info` and `package-info` cannot declare methods.
            snapshot::source_set(path).is_some_and(|(_, _, file)| {
                let name = file.rsplit('/').next().unwrap_or(file);
                !matches!(name, "module-info.java" | "package-info.java") && !files.contains(file)
            })
        })
        .map(String::as_str)
        .collect()
}

/// Modules whose behavior a clean result would not cover: ones that compile on only one side,
/// and edited ones with no method compared, whether or not they compiled. A module whose libraries
/// changed counts as edited.
fn unverified<'a>(
    a: &'a Snapshot,
    b: &'a Snapshot,
    libraries: &[Option<Libraries>; 2],
    before: &BTreeSet<String>,
    after: &BTreeSet<String>,
    compared: &[&str],
) -> Vec<&'a str> {
    let (old, new) = (a.modules(), b.modules());
    // A changed build can change what a module without compiled code would have run against.
    let build_changed = matches!(libraries, [Some(x), Some(y)] if x.inputs != y.inputs);
    let files = files_of(compared);
    old.keys()
        .chain(new.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|m| {
            let covered = new
                .get(m)
                .is_some_and(|module| files.iter().any(|f| module.contains_key(f.as_str())));
            let [old_jars, new_jars] = libraries.each_ref().map(|l| l.as_ref().map(|l| l.of(m)));
            let edited = old.get(m) != new.get(m) || old_jars != new_jars;
            before.contains(*m) != after.contains(*m)
                || build_changed && after.contains(*m)
                || edited && !covered
        })
        .collect()
}

fn compare_rows(old: &Cases, x: &[Value], new: &Cases, y: &[Value]) -> (usize, usize, Value) {
    let mut prior = old
        .rows
        .iter()
        .zip(x)
        .map(|(r, v)| (json!(r).to_string(), v))
        .collect::<BTreeMap<_, _>>();
    let mut changes = 0;
    let mut missing = 0;
    let mut best = None;
    let mut witness = Value::Null;
    for (i, (row, result)) in new.rows.iter().zip(y).enumerate() {
        let Some(reference) = prior.remove(&json!(row).to_string()) else {
            missing += 1;
            continue;
        };
        if reference == result {
            continue;
        }
        changes += 1;
        let rank: Vec<u64> = row
            .iter()
            .map(|v| match v {
                Value::String(s) => s.chars().count() as u64,
                Value::Bool(b) => u64::from(*b),
                Value::Number(n) => n.as_i64().unwrap_or_default().unsigned_abs(),
                _ => u64::MAX,
            })
            .collect();
        if best.as_ref().is_none_or(|b| &rank < b) {
            best = Some(rank);
            witness = json!({"input":new.input(i),"before":crate::safe(reference,false),"after":crate::safe(result,false)});
        }
    }
    (changes, missing + prior.len(), witness)
}

fn names(modules: &BTreeSet<String>) -> Vec<&str> {
    modules.iter().map(|m| snapshot::display(m)).collect()
}

pub fn check(args: &[String]) -> Result<Value> {
    let fetching = args.iter().any(|a| a == "--fetch");
    let args = args
        .iter()
        .filter(|a| *a != "--fetch")
        .cloned()
        .collect::<Vec<_>>();
    let (repo, base) = match args.as_slice() {
        [] => (".", None),
        [repo] if !repo.starts_with('-') => (repo.as_str(), None),
        [flag, name] if flag == "--base" => (".", Some(name.as_str())),
        [repo, flag, name] if flag == "--base" => (repo.as_str(), Some(name.as_str())),
        _ => return Err("usage: mnm check [repo] [--base REF] [--fetch]".into()),
    };
    let (a, b, selection) = revisions(repo, base, fetching)?;
    let test_changes = if let Some(old) = &a {
        old.tests
            .keys()
            .chain(b.tests.keys())
            .filter(|p| old.tests.get(*p) != b.tests.get(*p))
            .collect::<BTreeSet<_>>()
    } else {
        BTreeSet::new()
    };
    let mut report = behavior(a.as_ref(), &b, fetching.then_some(repo))
        .unwrap_or_else(|e| json!({"status":"inconclusive","reason":e.to_string(),"partial":true}));
    report["selection"] = json!(selection);
    report["reference"] = json!(a.as_ref().map(|s| &s.rev));
    report["candidate"] = json!(b.rev);
    report["changed_tests"] = json!(test_changes);
    report["test_review"] = json!("source hints only; project tests not executed");
    report["test_signals"] = crate::test_signals::review(a.as_ref(), &b);
    report["intent"] = json!("unresolved");
    Ok(report)
}

fn behavior(a: Option<&Snapshot>, b: &Snapshot, fetch_from: Option<&str>) -> Result<Value> {
    let literals = match a {
        Some(old) => snapshot::changed(old, b),
        None => b
            .main
            .values()
            .flat_map(|src| inputs::numbers(src))
            .collect(),
    };
    let mut literals: Vec<i64> = literals;
    literals.sort_unstable_by_key(|v| v.unsigned_abs());
    literals.dedup();
    let hints_limited = literals.len() > 400;
    literals.truncate(400);
    let ints = inputs::generate("combined", &literals, true);
    let longs = inputs::generate("combined", &literals, false);
    let image = sandbox::image()?;
    let root = fetch_from
        .map(|repo| git(repo, &["rev-parse", "--show-toplevel"]))
        .transpose()?;
    let fetch = |s: &Snapshot| {
        root.as_deref()
            .map(|root| fetch::fetch(root.trim_end_matches('\n'), &s.rev, &image))
            .transpose()
    };
    let libraries = [a.map(fetch).transpose()?.flatten(), fetch(b)?];
    let [old_libraries, new_libraries] = libraries.each_ref().map(Option::as_ref);
    let after = inventory(b, &ints, &longs, &literals, &image, new_libraries)?;
    let before = if let Some(old) = a {
        inventory(old, &ints, &longs, &literals, &image, old_libraries)?
    } else {
        Inventory::default()
    };
    let keys = before
        .methods
        .keys()
        .chain(after.methods.keys())
        .collect::<BTreeSet<_>>();
    let mut results = Vec::new();
    let mut compared_classes = Vec::new();
    let mut changes = 0;
    let mut compared = 0;
    let mut failed = 0;
    let mut added = 0;
    let mut removed = 0;
    for key in keys {
        let left = before.methods.get(key);
        let right = after.methods.get(key);
        let operation = right.or(left).ok_or("missing method")?;
        let target = &operation.target;
        let cases = &operation.cases;
        let mut record = json!({"case_count":cases.rows.len(),"truncated":cases.truncated,"method":key,"tests_before":a.map(|s|s.test_links(target)),
            "tests_after":b.test_links(target)});
        let status = match (left.map(|p| &p.outcomes), right.map(|p| &p.outcomes)) {
            (Some(Err(_)), _) | (_, Some(Err(_))) => {
                failed += 1;
                for (side, entry) in [("reference_error", left), ("candidate_error", right)] {
                    if let Some(Err(err)) = entry.map(|p| &p.outcomes) {
                        record[side] = json!(err.to_string());
                    }
                }
                "inconclusive"
            }
            (Some(Ok(x)), Some(Ok(y))) => {
                let old = &left.expect("matched reference").cases;
                let (count, unmatched, witness) = compare_rows(old, x, cases, y);
                record["unmatched_cases"] = json!(unmatched);
                record["difference_count"] = json!(count);
                record["smallest_observed"] = witness;
                if unmatched > 0 {
                    record["reason"] = json!("sampled input sets differ");
                }
                if old.truncated {
                    record["truncated"] = json!(true);
                }
                compared += 1;
                compared_classes.push(target.class.as_str());
                if count > 0 {
                    changes += 1;
                    "difference_observed"
                } else if unmatched > 0 {
                    failed += 1;
                    "inconclusive"
                } else {
                    "no_difference_observed"
                }
            }
            (None, Some(Ok(y))) => {
                added += 1;
                let mut samples = Vec::new();
                let mut seen = BTreeSet::new();
                for (i, result) in y.iter().enumerate() {
                    let value = crate::safe(result, false);
                    if seen.insert(value.to_string()) && samples.len() < 12 {
                        samples.push(json!({"input":cases.input(i),"result":value}));
                    }
                }
                record["samples"] = json!(samples);
                record["distinct_visible_outcomes"] = json!(seen.len());
                "candidate_only"
            }
            _ => {
                removed += 1;
                "reference_only"
            }
        };
        record["status"] = json!(status);
        results.push(record);
    }
    // Without a reference nothing was edited, only new.
    let unverified = match a {
        Some(old) => unverified(
            old,
            b,
            &libraries,
            &before.uncompiled,
            &after.uncompiled,
            &compared_classes,
        ),
        None => after.uncompiled.iter().map(String::as_str).collect(),
    };
    let unverified_files =
        a.map_or_else(Vec::new, |old| unverified_files(old, b, &compared_classes));
    let uncompiled = !before.uncompiled.is_empty() || !after.uncompiled.is_empty();
    let status = if changes > 0 {
        "difference_observed"
    } else if compared == 0
        || failed > 0
        || added + removed > 0
        || !unverified.is_empty()
        || !unverified_files.is_empty()
    {
        "inconclusive"
    } else {
        "no_difference_observed"
    };
    Ok(json!({
        "status":status,
        "scope":"all eligible static methods in compiled main Java source sets",
        "dependencies":fetch_from.map(|_| json!({
            "jars_before":old_libraries.map(Libraries::count),
            "jars_after":new_libraries.map(Libraries::count),
        })),
        "uncompiled_before":names(&before.uncompiled),"uncompiled_after":names(&after.uncompiled),
        "unverified_modules":unverified.iter().map(|m|snapshot::display(m)).collect::<Vec<_>>(),
        "unverified_files":unverified_files,
        "image":image,"input_counts":{"int":ints.len(),"long":longs.len()},"strategy":"combined","seed":42,
        "candidate_only":added,"reference_only":removed,
        "numeric_hints_limited":hints_limited,
        "partial":uncompiled||hints_limited||results.iter().any(|r|r["truncated"]==true||r["unmatched_cases"].as_u64().unwrap_or(0)>0)||added+removed+failed>0||!before.skipped.is_empty()||!after.skipped.is_empty(),
        "compared":compared,"changed":changes,"failed":failed,"methods":results,
        "unsupported_before":before.skipped,"unsupported_after":after.skipped,
        "repeats_per_side":2
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_common_enum_cases_and_shortest_string() {
        let old = Cases::plan("Tier=BASIC,java.lang.String", &[], &[], &[]).unwrap();
        let new = Cases::plan("Tier=BASIC|VIP,java.lang.String", &[], &[], &[]).unwrap();
        let x = vec![json!(0); old.rows.len()];
        let y = vec![json!(1); new.rows.len()];
        let (diff, missing, first) = compare_rows(&old, &x, &new, &y);
        assert_eq!(diff, old.rows.len());
        assert_eq!(missing, new.rows.len() - old.rows.len());
        assert_eq!(first["input"], json!(["BASIC", ""]));
        assert!(Cases::plan(&format!("Tier={}", "A".repeat(257)), &[], &[], &[]).is_err());
    }
    #[test]
    fn overloads_and_partial_output() {
        let mut lines = "run 0\n0:int:0031\n0:int:0031\ndone\nrun 1\nfailed\ndone\n".lines();
        assert!(decode(&mut lines, "0", 1).unwrap().is_ok());
        assert!(decode(&mut lines, "1", 1).unwrap().is_err());
        assert!(decode(&mut "run 0\n".lines(), "0", 1).is_err());
    }
}

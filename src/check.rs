use crate::{
    Result, Snapshot, Target, inputs, sandbox,
    snapshot::{self, git},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn revisions(repo: &str, base: Option<&str>) -> Result<(Option<Snapshot>, Snapshot, String)> {
    let root = git(repo, &["rev-parse", "--show-toplevel"])?;
    let repo = root.trim_end_matches('\n');
    let head = git(repo, &["rev-parse", "--verify", "HEAD"])?;
    let head = head.trim();
    let mut candidate = Snapshot::working(repo, head)?;
    let current = Snapshot::optional(repo, head)?;
    let edited = current
        .as_ref()
        .is_none_or(|old| old.main != candidate.main || old.tests != candidate.tests);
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
        return Ok((current, candidate, "local Java edits vs HEAD".into()));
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

#[derive(Default)]
struct Inventory {
    methods: BTreeMap<String, (Target, Result<Vec<Value>>)>,
    skipped: Vec<String>,
}

fn inventory(s: &Snapshot, ints: &[i64], longs: &[i64], image: &str) -> Result<Inventory> {
    let dir = tempfile::tempdir_in(std::env::current_dir()?)?;
    let path = dir.path().join("snapshot");
    s.stage(&path)?;
    let data = sandbox::batch(&path, ints, longs, image)?;
    decode(&data, ints, longs)
}

fn decode(data: &str, ints: &[i64], longs: &[i64]) -> Result<Inventory> {
    let mut inventory = Inventory::default();
    let mut lines = data.lines();
    while let Some(line) = lines.next() {
        if line == "end" && lines.next().is_none() {
            return Ok(inventory);
        }
        if let Some(method) = line.strip_prefix("skip ") {
            inventory.skipped.push(method.trim().to_owned());
            continue;
        }
        let fields: Vec<_> = line.split_whitespace().collect();
        let ["run", class, method, kind @ ("int" | "long")] = fields.as_slice() else {
            return Err("invalid method inventory".into());
        };
        let key = format!("{class}.{method}({kind})");
        let target = Target {
            class: class.to_string(),
            method: method.to_string(),
            kind: kind.to_string(),
        };
        let mut raw = String::new();
        loop {
            let item = lines.next().ok_or("truncated method results")?;
            if item == "done" {
                break;
            }
            raw.push_str(item);
            raw.push('\n');
        }
        let result = sandbox::parse(&raw, if *kind == "int" { ints } else { longs });
        if inventory.methods.insert(key, (target, result)).is_some() {
            return Err("duplicate method".into());
        }
    }
    Err("incomplete method inventory".into())
}

pub fn check(args: &[String]) -> Result<Value> {
    let (repo, base) = match args {
        [] => (".", None),
        [repo] if !repo.starts_with('-') => (repo.as_str(), None),
        [flag, name] if flag == "--base" => (".", Some(name.as_str())),
        [repo, flag, name] if flag == "--base" => (repo.as_str(), Some(name.as_str())),
        _ => return Err("usage: mnm check [repo] [--base REF]".into()),
    };
    let (a, b, selection) = revisions(repo, base)?;
    let literals = match &a {
        Some(old) => snapshot::changed(old, &b),
        None => b
            .main
            .values()
            .flat_map(|src| inputs::numbers(src))
            .collect(),
    };
    let ints = inputs::generate("combined", &literals, true);
    let longs = inputs::generate("combined", &literals, false);
    if ints.len() > 400 || longs.len() > 400 {
        return Err("over 400 generated probes; automatic pilot supports small libraries".into());
    }
    let image = sandbox::image()?;
    let after = inventory(&b, &ints, &longs, &image)?;
    let before = if let Some(old) = &a {
        inventory(old, &ints, &longs, &image)?
    } else {
        Inventory::default()
    };
    let keys = before
        .methods
        .keys()
        .chain(after.methods.keys())
        .collect::<BTreeSet<_>>();
    let mut results = Vec::new();
    let mut changes = 0;
    let mut compared = 0;
    let mut failed = 0;
    let mut added = 0;
    let mut removed = 0;
    for key in keys {
        let left = before.methods.get(key);
        let right = after.methods.get(key);
        let (target, _) = right.or(left).ok_or("missing method")?;
        let probes = if target.kind == "int" { &ints } else { &longs };
        let mut record = json!({"method":key,"tests_before":a.as_ref().map(|s|s.test_links(target)),
            "tests_after":b.test_links(target)});
        let status = match (left.map(|p| &p.1), right.map(|p| &p.1)) {
            (Some(Err(_)), _) | (_, Some(Err(_))) => {
                failed += 1;
                for (side, entry) in [("reference_error", left), ("candidate_error", right)] {
                    if let Some((_, Err(err))) = entry {
                        record[side] = json!(err.to_string());
                    }
                }
                "inconclusive"
            }
            (Some(Ok(x)), Some(Ok(y))) => {
                compared += 1;
                let diff = crate::differences(probes, x, y, false);
                record["difference_count"] = json!(diff.len());
                record["smallest_observed"] = json!(diff.first());
                if diff.is_empty() {
                    "no_difference_observed"
                } else {
                    changes += 1;
                    "difference_observed"
                }
            }
            (None, Some(Ok(y))) => {
                added += 1;
                let mut samples = Vec::new();
                let mut seen = BTreeSet::new();
                for (n, result) in probes.iter().zip(y) {
                    let value = crate::safe(result, false);
                    if seen.insert(value.to_string()) && samples.len() < 12 {
                        samples.push(json!({"input":n,"result":value}));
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
    let status = if changes > 0 {
        "difference_observed"
    } else if compared == 0 || failed > 0 || added + removed > 0 {
        "inconclusive"
    } else {
        "no_difference_observed"
    };
    let test_changes = if let Some(old) = &a {
        old.tests
            .keys()
            .chain(b.tests.keys())
            .filter(|p| old.tests.get(*p) != b.tests.get(*p))
            .collect::<BTreeSet<_>>()
    } else {
        BTreeSet::new()
    };
    Ok(json!({
        "status":status,"selection":selection,"reference":a.as_ref().map(|s|&s.rev),"candidate":b.rev,
        "scope":"all eligible static methods in the root Java source set",
        "image":image,"input_counts":{"int":ints.len(),"long":longs.len()},"strategy":"combined","seed":42,
        "candidate_only":added,"reference_only":removed,
        "partial":added+removed+failed>0||!before.skipped.is_empty()||!after.skipped.is_empty(),
        "compared":compared,"changed":changes,"failed":failed,"methods":results,
        "unsupported_before":before.skipped,"unsupported_after":after.skipped,
        "changed_tests":test_changes,"test_review":"heuristic links only; project tests not executed",
        "intent":"unresolved","repeats_per_side":2
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overloads_and_partial_output() {
        let raw = "run P f int\n1:int:0031\n1:int:0031\ndone\nrun P f long\nfailed\ndone\nskip void P.g()\nend\n";
        let results = decode(raw, &[1], &[1]).unwrap();
        assert!(results.methods["P.f(int)"].1.is_ok());
        assert!(results.methods["P.f(long)"].1.is_err());
        assert_eq!(results.skipped, ["void P.g()"]);
        assert!(decode("run P f long\n", &[], &[]).is_err());
    }
}

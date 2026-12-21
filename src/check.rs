use crate::{
    Result, Snapshot, Target,
    cases::{self, Cases},
    fetch::{self, Libraries},
    inputs,
    outline::{self, Member, Outline},
    sandbox::{self, Observation},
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

struct Observed {
    module: String,
    target: Target,
    instance: bool,
    cases: Cases,
    outcomes: Result<Vec<Observation>>,
}
/// A method the helper listed, before its inputs are planned.
struct Listed {
    module: usize,
    class: String,
    method: String,
    spec: String,
    instance: bool,
}
#[derive(Default)]
struct Inventory {
    methods: BTreeMap<String, Observed>,
    skipped: Vec<String>,
    uncompiled: BTreeSet<String>,
    outline: Outline,
    /// Instance methods that did not fit the run.
    not_run: BTreeSet<String>,
}
/// Listed metadata for one side, independent of its staged directory.
struct ListedSide {
    modules: Vec<String>,
    listed: BTreeMap<String, Listed>,
    inventory: Inventory,
}
/// One staged side, listed but not yet run.
struct Side {
    dir: tempfile::TempDir,
    data: ListedSide,
}

fn clean_field(field: &str) -> bool {
    field.bytes().all(|b| b > b' ' && b != 0x7f)
}

fn list(
    s: &Snapshot,
    other: Option<&Snapshot>,
    image: &str,
    libraries: Option<&Libraries>,
) -> Result<Side> {
    let dir = tempfile::Builder::new()
        .prefix(".mnm-")
        .tempdir_in(std::env::current_dir()?)?;
    let path = dir.path().join("snapshot");
    s.stage(&path)?;
    if let Some(libraries) = libraries {
        libraries.stage(&path, s.modules().into_keys())?;
    }
    let mut inventory = Inventory::default();
    if let Some(other) = other {
        inventory.outline = Outline::request(s, other, &path)?;
    }
    let discovery = sandbox::batch(&path, "@inventory", image)?;
    // A second `end` would let whatever printed it hide the lines that follow.
    let mut ends = discovery.lines().rev();
    if ends.next() != Some("end") || ends.any(|line| line == "end") {
        return Err("incomplete method inventory".into());
    }
    let modules = s
        .modules()
        .into_keys()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut listed = BTreeMap::new();
    let mut statics = 0;
    let mut current = None;
    let mut in_modules = false;
    for line in discovery.lines().take_while(|line| *line != "end") {
        if let Some(index) = line.strip_prefix("module ") {
            in_modules = true;
            current = Some(index.parse::<usize>()?);
            continue;
        }
        if let Some(index) = line.strip_prefix("uncompiled ") {
            if in_modules {
                return Err("invalid inventory".into());
            }
            let module = modules.get(index.parse::<usize>()?);
            inventory
                .uncompiled
                .insert(module.ok_or("unknown module")?.clone());
            continue;
        }
        if !in_modules && inventory.outline.read(line)? {
            continue;
        }
        if !in_modules {
            return Err("invalid inventory".into());
        }
        if let Some(method) = line.strip_prefix("skip ") {
            inventory.skipped.push(method.to_owned());
            continue;
        }
        // Preserve empty trailing `spec` for zero-argument instance methods.
        let fields: Vec<_> = line.split(' ').collect();
        let [kind @ ("run" | "new"), class, method, spec] = fields.as_slice() else {
            return Err("invalid inventory".into());
        };
        let instance = *kind == "new";
        if class.is_empty()
            || method.is_empty()
            || (!instance && spec.is_empty())
            || !clean_field(class)
            || !clean_field(method)
            || !clean_field(spec)
        {
            return Err("invalid inventory".into());
        }
        statics += usize::from(!instance);
        if statics > 128 {
            return Err("too many public static methods for the pilot".into());
        }
        let module = current
            .filter(|i| *i < modules.len())
            .ok_or("invalid inventory")?;
        let found = Listed {
            module,
            class: class.to_string(),
            method: method.to_string(),
            spec: spec.to_string(),
            instance,
        };
        let key = format!("{class}.{method}({})", cases::signature(spec));
        if listed.insert(key, found).is_some() {
            return Err("duplicate method".into());
        }
    }
    Ok(Side {
        dir,
        data: ListedSide {
            modules,
            listed,
            inventory,
        },
    })
}

/// The instance methods to run, in order, and the ones left out. Each side has 128 slots shared
/// between its static methods and the selected instance methods: changed members first, then the
/// rest of changed classes.
fn choose(before: Option<&ListedSide>, after: &ListedSide) -> (Vec<String>, BTreeSet<String>) {
    let empty = Outline::default();
    let old = before.map_or(&empty, |side| &side.inventory.outline);
    let changed = Outline::differing(old, &after.inventory.outline);
    let changed_classes: BTreeSet<(&str, &str)> = changed
        .iter()
        .map(|(module, class, _)| (module.as_str(), class.as_str()))
        .collect();
    let max_statics = before
        .into_iter()
        .chain([after])
        .map(|side| side.listed.values().filter(|l| !l.instance).count())
        .max()
        .unwrap_or(0);
    let mut ranks = BTreeMap::new();
    for side in before.into_iter().chain([after]) {
        for (key, listed) in &side.listed {
            if !listed.instance {
                continue;
            }
            let member = (
                side.modules[listed.module].clone(),
                listed.class.clone(),
                outline::signature(&listed.method, &cases::signature(&listed.spec)),
            );
            let rank = if changed.contains(&member) {
                0
            } else if changed_classes.contains(&(member.0.as_str(), member.1.as_str())) {
                1
            } else {
                2
            };
            let best = ranks.entry(key).or_insert(rank);
            *best = rank.min(*best);
        }
    }
    let mut order = ranks
        .into_iter()
        .map(|(key, rank)| (rank, key.clone()))
        .collect::<Vec<_>>();
    order.sort();
    let room = 128usize.saturating_sub(max_statics).min(order.len());
    let left_out = order.split_off(room);
    (
        order.into_iter().map(|(_, key)| key).collect(),
        left_out.into_iter().map(|(_, key)| key).collect(),
    )
}

enum Decoded {
    Ran(Result<Vec<Observation>>),
    Late,
}

fn execute(
    side: Side,
    order: &[String],
    ints: &[i64],
    longs: &[i64],
    literals: &[i64],
    image: &str,
) -> Result<Inventory> {
    let Side {
        dir,
        data:
            ListedSide {
                modules,
                listed,
                mut inventory,
            },
    } = side;
    let path = dir.path().join("snapshot");
    let mut plan = String::new();
    let mut remaining = 8_000_000usize;
    let mut execution_order = Vec::new();
    let statics = listed
        .iter()
        .filter(|(_, l)| !l.instance)
        .map(|(key, _)| key);
    let instances = order
        .iter()
        .filter(|key| listed.get(*key).is_some_and(|l| l.instance));
    for key in statics.chain(instances) {
        let found = &listed[key];
        let cases = match Cases::plan(&found.spec, ints, longs, literals) {
            Ok(cases) => cases,
            Err(_) if found.instance => {
                inventory.not_run.insert(key.clone());
                continue;
            }
            Err(err) => return Err(err),
        };
        let wire = cases.wire();
        let Some(rest) = remaining.checked_sub(wire.len()) else {
            if found.instance {
                inventory.not_run.insert(key.clone());
                continue;
            }
            return Err("typed plan exceeds 8 MB".into());
        };
        remaining = rest;
        let id = execution_order.len();
        std::fs::write(path.join(format!("cases-{id}")), wire)?;
        execution_order.push(key.clone());
        plan.push_str(&format!(
            "{id} {} {} {} {} {}\n",
            found.module,
            if found.instance { "new" } else { "run" },
            found.class,
            found.method,
            cases.signature
        ));
        let target = Target {
            class: found.class.clone(),
            method: found.method.clone(),
            kind: cases.signature.clone(),
        };
        inventory.methods.insert(
            key.clone(),
            Observed {
                module: modules[found.module].clone(),
                target,
                instance: found.instance,
                cases,
                outcomes: Err("no execution".into()),
            },
        );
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
            match decode(
                &mut lines,
                &id.to_string(),
                entry.cases.rows.len(),
                entry.instance,
            )? {
                Decoded::Late if entry.instance => {
                    inventory.methods.remove(&key);
                    inventory.not_run.insert(key);
                }
                Decoded::Late => return Err("unexpected late static method".into()),
                Decoded::Ran(outcomes) => entry.outcomes = outcomes,
            }
        }
        if lines.next() != Some("end") || lines.next().is_some() {
            return Err("invalid execution trailer".into());
        }
    }
    Ok(inventory)
}

fn decode(
    lines: &mut std::str::Lines<'_>,
    id: &str,
    count: usize,
    with_state: bool,
) -> Result<Decoded> {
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
    if raw == "late\n" {
        return Ok(Decoded::Late);
    }
    Ok(Decoded::Ran(sandbox::parse_observations(
        &raw,
        &(0..count as i64).collect::<Vec<_>>(),
        with_state,
    )))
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
    edited: &BTreeSet<String>,
    compared: &BTreeSet<Member>,
) -> Vec<&'a str> {
    let (old, new) = (a.modules(), b.modules());
    // A changed build can change what a module without compiled code would have run against.
    let build_changed = matches!(libraries, [Some(x), Some(y)] if x.inputs != y.inputs);
    old.keys()
        .chain(new.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|m| {
            let covered = compared.iter().any(|(module, ..)| module == m);
            let [old_jars, new_jars] = libraries.each_ref().map(|l| l.as_ref().map(|l| l.of(m)));
            let edited = edited.contains(*m) || old_jars != new_jars;
            before.contains(*m) != after.contains(*m)
                || build_changed && after.contains(*m)
                || edited && !covered
        })
        .collect()
}

struct Comparison {
    matched: usize,
    changes: usize,
    unmatched: usize,
    witness: Value,
    state_complete: bool,
    schema_changed: bool,
    unreadable_fields: BTreeSet<String>,
}

fn compare_rows(old: &Cases, x: &[Observation], new: &Cases, y: &[Observation]) -> Comparison {
    let mut prior = old
        .rows
        .iter()
        .zip(x)
        .map(|(r, v)| (json!(r).to_string(), v))
        .collect::<BTreeMap<_, _>>();
    let mut matched = 0;
    let mut changes = 0;
    let mut missing = 0;
    let mut best = None;
    let mut witness = Value::Null;
    let mut schema_changed = false;
    let mut unreadable_fields = BTreeSet::new();
    for (i, (row, obs)) in new.rows.iter().zip(y).enumerate() {
        let Some(reference) = prior.remove(&json!(row).to_string()) else {
            missing += 1;
            continue;
        };
        matched += 1;
        let result_differs = reference.result != obs.result;
        let mut row_state_diffs = Vec::new();
        match (&reference.state, &obs.state) {
            (Some(old_map), Some(new_map)) => {
                if old_map.keys().ne(new_map.keys()) {
                    schema_changed = true;
                }
                for (k, v) in old_map.iter().chain(new_map) {
                    if v.is_none() {
                        unreadable_fields.insert(k.clone());
                    }
                }
                for (k, old_val) in old_map {
                    if let (Some(a), Some(Some(b))) = (old_val, new_map.get(k))
                        && a != b
                    {
                        row_state_diffs.push(k.clone());
                    }
                }
            }
            (None, None) => {}
            _ => schema_changed = true,
        }
        if !result_differs && row_state_diffs.is_empty() {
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
            let mut item = json!({
                "input": new.input(i),
                "before": crate::safe(&reference.result, false),
                "after": crate::safe(&obs.result, false),
            });
            if !row_state_diffs.is_empty() {
                item["state_differences"] = json!(row_state_diffs);
            }
            witness = item;
        }
    }
    let state_complete = matched > 0 && !schema_changed && unreadable_fields.is_empty();
    Comparison {
        matched,
        changes,
        unmatched: missing + prior.len(),
        witness,
        state_complete,
        schema_changed,
        unreadable_fields,
    }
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
    let after = list(b, a, &image, new_libraries)?;
    let before = a
        .map(|old| list(old, Some(b), &image, old_libraries))
        .transpose()?;
    let (order, mut not_run) = choose(before.as_ref().map(|s| &s.data), &after.data);
    let run = |side| execute(side, &order, &ints, &longs, &literals, &image);
    let after = run(after)?;
    let before = before.map(run).transpose()?.unwrap_or_default();
    not_run.extend(before.not_run.iter().chain(&after.not_run).cloned());
    let keys = before
        .methods
        .keys()
        .chain(after.methods.keys())
        .filter(|key| !not_run.contains(*key))
        .collect::<BTreeSet<_>>();
    let mut results = Vec::new();
    let mut compared_members = BTreeSet::new();
    let mut changes = 0;
    let mut compared = 0;
    let mut failed = 0;
    let mut unreadable_state = false;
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
        let mismatch = matches!((left, right), (Some(l), Some(r)) if l.instance != r.instance);
        let instance = [left, right].into_iter().flatten().any(|o| o.instance);
        if instance && !mismatch {
            record["receiver"] = json!("new object per call");
        }
        let status = match (left.map(|p| &p.outcomes), right.map(|p| &p.outcomes)) {
            _ if mismatch => {
                failed += 1;
                record["reason"] = json!("method changed between static and instance");
                "inconclusive"
            }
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
                let cmp = compare_rows(old, x, cases, y);
                let count = cmp.changes;
                let unmatched = cmp.unmatched;
                record["unmatched_cases"] = json!(unmatched);
                record["difference_count"] = json!(count);
                record["smallest_observed"] = cmp.witness;
                if instance {
                    record["state"] = json!(if cmp.matched == 0 {
                        "not_compared"
                    } else if cmp.schema_changed {
                        "schema_changed"
                    } else if !cmp.unreadable_fields.is_empty() {
                        "unreadable"
                    } else {
                        "complete"
                    });
                    if !cmp.unreadable_fields.is_empty() {
                        record["unreadable_fields"] = json!(cmp.unreadable_fields);
                    }
                }
                if unmatched > 0 {
                    record["reason"] = json!("sampled input sets differ");
                }
                if old.truncated {
                    record["truncated"] = json!(true);
                }
                compared += 1;
                if count > 0 || !instance || (unmatched == 0 && cmp.state_complete) {
                    compared_members.insert((
                        operation.module.clone(),
                        target.class.clone(),
                        outline::signature(&target.method, &target.kind),
                    ));
                }
                if count > 0 {
                    changes += 1;
                    "difference_observed"
                } else if unmatched > 0 {
                    failed += 1;
                    "inconclusive"
                } else if instance && !cmp.state_complete {
                    unreadable_state = true;
                    "inconclusive"
                } else {
                    "no_difference_observed"
                }
            }
            (None, Some(Ok(y))) => {
                added += 1;
                let mut samples = Vec::new();
                let mut seen = BTreeSet::new();
                for (i, obs) in y.iter().enumerate() {
                    let value = crate::safe(&obs.result, false);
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
    let changed_members = Outline::unverified(&before.outline, &after.outline, &compared_members);
    let unverified = match a {
        Some(old) => unverified(
            old,
            b,
            &libraries,
            &before.uncompiled,
            &after.uncompiled,
            &changed_members.edited,
            &compared_members,
        ),
        None => after.uncompiled.iter().map(String::as_str).collect(),
    };
    let uncompiled = !before.uncompiled.is_empty() || !after.uncompiled.is_empty();
    let status = if changes > 0 {
        "difference_observed"
    } else if compared_members.is_empty()
        || !not_run.is_empty()
        || failed > 0
        || unreadable_state
        || added + removed > 0
        || !unverified.is_empty()
        || !changed_members.changes.is_empty()
        || !changed_members.files.is_empty()
    {
        "inconclusive"
    } else {
        "no_difference_observed"
    };
    Ok(json!({
        "status":status,
        "scope":"eligible static methods, and instance methods on a new object, in compiled main Java source sets",
        "dependencies":fetch_from.map(|_| json!({
            "jars_before":old_libraries.map(Libraries::count),
            "jars_after":new_libraries.map(Libraries::count),
        })),
        "uncompiled_before":names(&before.uncompiled),"uncompiled_after":names(&after.uncompiled),
        "unverified_modules":unverified.iter().map(|m|snapshot::display(m)).collect::<Vec<_>>(),
        "unverified_changes":changed_members.changes,
        "unverified_files":changed_members.files,
        "image":image,"input_counts":{"int":ints.len(),"long":longs.len()},"strategy":"combined","seed":42,
        "candidate_only":added,"reference_only":removed,"not_run":not_run,
        "numeric_hints_limited":hints_limited,
        "partial":uncompiled||hints_limited||results.iter().any(|r|r["truncated"]==true||r["unmatched_cases"].as_u64().unwrap_or(0)>0||matches!(r.get("state").and_then(Value::as_str),Some("unreadable"|"schema_changed"|"not_compared")))||added+removed+failed+not_run.len()>0||!before.skipped.is_empty()||!after.skipped.is_empty(),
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
        let x = vec![
            Observation {
                result: json!(0),
                state: None,
            };
            old.rows.len()
        ];
        let y = vec![
            Observation {
                result: json!(1),
                state: None,
            };
            new.rows.len()
        ];
        let cmp = compare_rows(&old, &x, &new, &y);
        assert_eq!(cmp.changes, old.rows.len());
        assert_eq!(cmp.unmatched, new.rows.len() - old.rows.len());
        assert_eq!(cmp.witness["input"], json!(["BASIC", ""]));
        assert!(Cases::plan(&format!("Tier={}", "A".repeat(257)), &[], &[], &[]).is_err());
    }
    #[test]
    fn compare_rows_tracks_state_diffs_unreadable_and_schema_changes() {
        let cases = Cases::plan("int", &[0], &[], &[]).unwrap();
        let obs = |entries: &[(&str, Option<&str>)]| {
            vec![Observation {
                result: json!({"type":"void","value":""}),
                state: Some(
                    entries
                        .iter()
                        .map(|(k, v)| ((*k).to_owned(), v.map(str::to_owned)))
                        .collect(),
                ),
            }]
        };
        let d1 = "0".repeat(32);
        let d2 = "1".repeat(32);
        let diff = compare_rows(
            &cases,
            &obs(&[("count", Some(&d1))]),
            &cases,
            &obs(&[("count", Some(&d2))]),
        );
        assert_eq!(diff.changes, 1);
        assert!(diff.state_complete);
        assert_eq!(diff.witness["state_differences"], json!(["count"]));
        assert!(!diff.witness.to_string().contains(&d1));

        let unread = compare_rows(&cases, &obs(&[("d", None)]), &cases, &obs(&[("d", None)]));
        assert_eq!(unread.changes, 0);
        assert!(!unread.state_complete);
        assert_eq!(unread.unreadable_fields, BTreeSet::from(["d".into()]));

        let renamed = compare_rows(
            &cases,
            &obs(&[("a", Some(&d1))]),
            &cases,
            &obs(&[("b", None)]),
        );
        assert_eq!(renamed.changes, 0);
        assert!(renamed.schema_changed);
        assert!(!renamed.state_complete);
        assert_eq!(renamed.unreadable_fields, BTreeSet::from(["b".into()]));

        let empty = compare_rows(&cases, &obs(&[]), &cases, &obs(&[]));
        assert_eq!(empty.matched, 1);
        assert!(empty.state_complete);

        let asym = compare_rows(
            &cases,
            &obs(&[("a", Some(&d1))]),
            &cases,
            &obs(&[("a", None)]),
        );
        assert_eq!(asym.changes, 0);
        assert!(!asym.state_complete);
        assert_eq!(asym.unreadable_fields, BTreeSet::from(["a".into()]));

        let both = compare_rows(
            &cases,
            &[Observation {
                result: json!({"type":"int","value":"1"}),
                state: Some(BTreeMap::from([("count".into(), Some(d1.clone()))])),
            }],
            &cases,
            &[Observation {
                result: json!({"type":"int","value":"2"}),
                state: Some(BTreeMap::from([("count".into(), Some(d2.clone()))])),
            }],
        );
        assert_eq!(both.changes, 1);
        assert_eq!(both.witness["state_differences"], json!(["count"]));

        let other = Cases::plan("int", &[99], &[], &[]).unwrap();
        let none_matched = compare_rows(
            &cases,
            &obs(&[("a", Some(&d1))]),
            &other,
            &obs(&[("a", Some(&d1))]),
        );
        assert_eq!(none_matched.matched, 0);
        assert!(!none_matched.state_complete);
    }
    #[test]
    fn overloads_and_partial_output() {
        let mut lines =
            "run 0\n0:int:0031\n0:int:0031\ndone\nrun 1\nfailed\ndone\nrun 2\nlate\ndone\nrun 3\nlate\nextra\ndone\n"
                .lines();
        assert!(matches!(
            decode(&mut lines, "0", 1, false).unwrap(),
            Decoded::Ran(Ok(_))
        ));
        assert!(matches!(
            decode(&mut lines, "1", 1, false).unwrap(),
            Decoded::Ran(Err(_))
        ));
        assert!(matches!(
            decode(&mut lines, "2", 1, true).unwrap(),
            Decoded::Late
        ));
        assert!(matches!(
            decode(&mut lines, "3", 1, true).unwrap(),
            Decoded::Ran(Err(_))
        ));
        assert!(decode(&mut "run 0\n".lines(), "0", 1, false).is_err());
    }

    #[test]
    fn choose_prioritizes_changed_members_and_uses_per_side_budget() {
        let listed = |class: &str, method: &str, instance: bool| Listed {
            module: 0,
            class: class.into(),
            method: method.into(),
            spec: "int".into(),
            instance,
        };
        let mut old_side = ListedSide {
            modules: vec![String::new()],
            listed: BTreeMap::new(),
            inventory: Inventory::default(),
        };
        let mut new_side = ListedSide {
            modules: vec![String::new()],
            listed: BTreeMap::new(),
            inventory: Inventory::default(),
        };
        // 70 unique statics on each side (140 union, 70 max per side -> 58 instance slots).
        for i in 0..70 {
            old_side.listed.insert(
                format!("Old.s{i}(int)"),
                listed("Old", &format!("s{i}"), false),
            );
            new_side.listed.insert(
                format!("New.s{i}(int)"),
                listed("New", &format!("s{i}"), false),
            );
        }
        for (class, method) in [
            ("Unchanged", "u"),
            ("Edited", "sibling"),
            ("Edited", "target"),
        ] {
            let key = format!("{class}.{method}(int)");
            old_side
                .listed
                .insert(key.clone(), listed(class, method, true));
            new_side.listed.insert(key, listed(class, method, true));
        }
        // Mark `Edited.target(int)` as changed via outline.
        let mut old_outline = Outline::default();
        let mut new_outline = Outline::default();
        let load = |o: &mut Outline, hash: &str| {
            let snap = |src: &str| Snapshot {
                rev: String::new(),
                main: [("src/main/java/Edited.java".to_owned(), src.to_owned())].into(),
                tests: BTreeMap::new(),
            };
            let dir = tempfile::tempdir().unwrap();
            *o = Outline::request(&snap("a"), &snap("b"), dir.path()).unwrap();
            o.read(&format!("member 0 Edited target(int) {hash}"))
                .unwrap();
            o.read("outlined 0 Edited.java").unwrap();
        };
        load(&mut old_outline, "1");
        load(&mut new_outline, "2");
        old_side.inventory.outline = old_outline;
        new_side.inventory.outline = new_outline;

        let (order, not_run) = choose(Some(&old_side), &new_side);
        assert!(not_run.is_empty());
        assert_eq!(
            order,
            [
                "Edited.target(int)",
                "Edited.sibling(int)",
                "Unchanged.u(int)"
            ]
        );

        // No reference: all listed methods keep deterministic alphabetical order.
        let (solo_order, solo_left) = choose(None, &new_side);
        assert!(solo_left.is_empty());
        assert_eq!(solo_order.len(), 3);

        // 128 statics on one side leaves zero room for instance methods.
        for i in 70..128 {
            new_side.listed.insert(
                format!("New.s{i}(int)"),
                listed("New", &format!("s{i}"), false),
            );
        }
        let (full_order, full_left) = choose(Some(&old_side), &new_side);
        assert!(full_order.is_empty());
        assert_eq!(full_left.len(), 3);
    }
}

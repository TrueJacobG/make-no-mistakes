use crate::{
    Result, Snapshot, Target,
    cases::{self, Cases},
    fetch::{self, Libraries},
    inputs,
    outline::{self, Member, Outline},
    sandbox::{self, Observation},
    snapshot::{self, Scope, git},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn revisions(
    repo: &str,
    base: Option<&str>,
    fetching: bool,
    scope: Scope,
) -> Result<(Option<Snapshot>, Snapshot, String)> {
    let root = git(repo, &["rev-parse", "--show-toplevel"])?;
    let repo = root.trim_end_matches('\n');
    let head = git(repo, &["rev-parse", "--verify", "HEAD"])?;
    let head = head.trim();
    let mut candidate = Snapshot::working(repo, head, scope)?;
    let current = Snapshot::optional(repo, head, scope)?;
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
                Snapshot::optional(repo, merge.trim(), scope)?,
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
            Snapshot::optional(repo, parent, scope)?,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Static,
    Instance,
    Ctor,
}

pub(crate) struct Observed {
    pub module: String,
    pub target: Target,
    pub kind: Kind,
    pub ctor_arity: usize,
    pub ctor_sig: String,
    /// The call is made on an enum constant, which every call to it shares.
    pub constant: bool,
    pub cases: Cases,
    pub outcomes: Result<Vec<Observation>>,
}
/// A method or constructor the helper listed, before its inputs are planned.
pub(crate) struct Listed {
    module: usize,
    class: String,
    ctor_spec: String,
    method: String,
    spec: String,
    kind: Kind,
    /// 0 for `int`, `long`, `boolean`, `String` and enums, 1 for the other primitives and boxed
    /// types, 2 for byte buffers. Lower tiers run first.
    tier: usize,
}
#[derive(Default)]
pub(crate) struct Inventory {
    methods: BTreeMap<String, Observed>,
    skipped: Vec<String>,
    /// Why members of changed files, or of every file when asked, cannot be run.
    pub reasons: BTreeMap<Member, Skip>,
    /// Who can see a member of those files that is not public. Higher is more.
    access: BTreeMap<Member, u8>,
    pub uncompiled: BTreeSet<String>,
    pub outline: Outline,
    /// Instance methods and constructors that did not fit the run.
    not_run: BTreeSet<String>,
}
/// The reasons a helper may give for skipping a member, in the order they are reported.
const REASONS: [&str; 11] = [
    "not_public",
    "owner_not_public",
    "owner_abstract",
    "enum_receiver",
    "no_supported_constructor",
    "constructor_without_parameters",
    "too_many_parameters",
    "parameter_type",
    "return_type",
    "static_without_parameters",
    "unsafe_name",
];
#[derive(Clone, Default)]
pub(crate) struct Skip {
    pub access: String,
    /// By position in `REASONS`, so overloads that share a key merge in the same order.
    pub reasons: BTreeSet<(usize, String)>,
}
/// Listed metadata for one side, independent of its staged directory.
pub(crate) struct ListedSide {
    pub modules: Vec<String>,
    pub listed: BTreeMap<String, Listed>,
    pub inventory: Inventory,
}
/// One staged side, listed but not yet run.
pub(crate) struct Side {
    pub dir: tempfile::TempDir,
    pub data: ListedSide,
}

fn clean_field(field: &str) -> bool {
    field.bytes().all(|b| b > b' ' && b != 0x7f)
}

/// Stages one side and asks the helper what it can run. With `everything`, it also says why it
/// cannot run the rest, and the static method limit of a single run does not apply.
pub(crate) fn list(
    s: &Snapshot,
    other: Option<&Snapshot>,
    image: &str,
    libraries: Option<&Libraries>,
    everything: bool,
) -> Result<Side> {
    let dir = tempfile::Builder::new()
        .prefix(".mnm-")
        .tempdir_in(std::env::current_dir()?)?;
    let path = dir.path().join("snapshot");
    s.stage(&path)?;
    if let Some(libraries) = libraries {
        libraries.stage(&path, s.modules().into_keys())?;
    }
    if everything {
        std::fs::write(path.join("explain-all"), "")?;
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
        if let Some(seen) = line.strip_prefix("access ") {
            let module = current.and_then(|i| modules.get(i));
            let (key, level) = access_line(module.ok_or("invalid inventory")?, seen)?;
            inventory.access.insert(key, level);
            continue;
        }
        if let Some(why) = line.strip_prefix("why ") {
            let module = current.and_then(|i| modules.get(i));
            let (key, skip) = skip_line(module.ok_or("invalid inventory")?, why)?;
            let entry = inventory.reasons.entry(key).or_default();
            entry.access = skip.access;
            entry.reasons.extend(skip.reasons);
            continue;
        }
        // Preserve empty trailing `spec` for zero-argument instance methods.
        let mut fields: Vec<_> = line.split(' ').collect();
        // Trailing "+"s mark a target that needs types added later, and how late.
        let keyword = fields[0].trim_end_matches('+');
        let tier = fields[0].len() - keyword.len();
        fields[0] = keyword;
        let (kind, class, ctor_spec, method, spec) = match fields.as_slice() {
            ["run", class, method, spec] => (Kind::Static, *class, "", *method, *spec),
            ["new", class, method, spec] => (Kind::Instance, *class, "", *method, *spec),
            ["ctor", class, spec] => (Kind::Ctor, *class, "", "<init>", *spec),
            ["ctor_new", class, ctor_spec, method, spec] => {
                (Kind::Instance, *class, *ctor_spec, *method, *spec)
            }
            _ => return Err("invalid inventory".into()),
        };
        if class.is_empty()
            || method.is_empty()
            || (kind != Kind::Instance && spec.is_empty())
            || (matches!(fields.first(), Some(&"ctor_new")) && ctor_spec.is_empty())
            || !clean_field(class)
            || !clean_field(ctor_spec)
            || !clean_field(method)
            || !clean_field(spec)
        {
            return Err("invalid inventory".into());
        }
        statics += usize::from(kind == Kind::Static && tier == 0);
        if statics > 128 && !everything {
            return Err("too many public static methods for the pilot".into());
        }
        let module = current
            .filter(|i| *i < modules.len())
            .ok_or("invalid inventory")?;
        let found = Listed {
            module,
            class: class.to_string(),
            ctor_spec: ctor_spec.to_string(),
            method: method.to_string(),
            spec: spec.to_string(),
            kind,
            tier,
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

/// Reads `class name(types) access reason,reason`, as the helper writes it.
fn skip_line(module: &str, line: &str) -> Result<(Member, Skip)> {
    let invalid = "invalid inventory";
    let [class, signature, access, listed] = line.split(' ').collect::<Vec<_>>()[..] else {
        return Err(invalid.into());
    };
    let mut reasons = BTreeSet::new();
    for reason in listed.split(',') {
        let (keyword, named) = match reason.split_once(':') {
            Some((keyword, name)) => (keyword, !name.is_empty()),
            None => (reason, false),
        };
        let at = REASONS.iter().position(|known| *known == keyword);
        if named != matches!(keyword, "parameter_type" | "return_type") {
            return Err(invalid.into());
        }
        reasons.insert((at.ok_or(invalid)?, reason.to_owned()));
    }
    if !["public", "protected", "package", "private"].contains(&access)
        || ![class, signature, listed].iter().all(|f| clean_field(f))
    {
        return Err(invalid.into());
    }
    Ok((
        (module.to_owned(), class.to_owned(), signature.to_owned()),
        Skip {
            access: access.to_owned(),
            reasons,
        },
    ))
}

/// Who can see a member, from fewest to most.
const ACCESS: [&str; 4] = ["private", "package", "protected", "public"];

/// Reads `class name(types) access`, which the helper writes for a member that is not public.
fn access_line(module: &str, line: &str) -> Result<(Member, u8)> {
    let invalid = "invalid inventory";
    let [class, signature, access] = line.split(' ').collect::<Vec<_>>()[..] else {
        return Err(invalid.into());
    };
    let level = ACCESS.iter().position(|known| *known == access);
    if ![class, signature].iter().all(|f| clean_field(f)) {
        return Err(invalid.into());
    }
    let key = (module.to_owned(), class.to_owned(), signature.to_owned());
    Ok((key, u8::try_from(level.ok_or(invalid)?)?))
}

/// Whether a member that both sides declare is now seen from fewer places. Its callers can lose it,
/// whatever it returns.
fn narrowed(before: &Inventory, after: &Inventory, key: &Member) -> bool {
    let public = u8::try_from(ACCESS.len() - 1).unwrap_or(u8::MAX);
    let seen = |side: &Inventory| side.access.get(key).copied().unwrap_or(public);
    before.outline.count(key) > 0 && after.outline.count(key) > 0 && seen(after) < seen(before)
}

pub(crate) fn member(side: &ListedSide, listed: &Listed) -> Member {
    (
        side.modules[listed.module].clone(),
        listed.class.clone(),
        outline::signature(&listed.method, &cases::signature(&listed.spec)),
    )
}

/// One result for every method and constructor that was added, edited or removed. `compared` holds
/// what the run covered and `explored` what ran on the current side only.
fn changed_members(
    before: &Inventory,
    after: &Inventory,
    compared: &BTreeSet<Member>,
    explored: &BTreeSet<Member>,
    not_run: &BTreeSet<Member>,
) -> Vec<Value> {
    Outline::differing(&before.outline, &after.outline)
        .into_iter()
        .filter(|key| key.2 != "declarations")
        .map(|key| {
            let (module, class, signature) = key;
            let (old, new) = (before.outline.count(key), after.outline.count(key));
            let now = after.reasons.get(key);
            let skip = now.or_else(|| before.reasons.get(key));
            let result = if new == 0 && after.outline.unread(module)
                || old == 0 && before.outline.unread(module)
            {
                "not_compiled"
            } else if new == 0 {
                "removed"
            } else if after.uncompiled.contains(module)
                || old > 0 && before.uncompiled.contains(module)
            {
                "not_compiled"
            } else if old > 1 || new > 1 {
                "skipped"
            } else if compared.contains(key) && !narrowed(before, after, key) {
                "compared"
            } else if skip.is_some() || narrowed(before, after, key) {
                "skipped"
            } else if not_run.contains(key) {
                "not_run"
            } else if old == 0 && explored.contains(key) {
                "new"
            } else {
                "failed"
            };
            let mut entry = json!({"module":snapshot::display(module),
                "member":format!("{class}.{signature}"),"result":result});
            if result == "skipped" {
                if old > 1 || new > 1 {
                    entry["reasons"] = json!(["ambiguous_overload"]);
                } else if let Some(skip) = skip {
                    entry["reasons"] =
                        json!(skip.reasons.iter().map(|(_, r)| r).collect::<Vec<_>>());
                    entry["access"] = json!(skip.access);
                    if now.is_none() {
                        entry["reasons_from"] = json!("before");
                    }
                } else {
                    entry["reasons"] = json!(["access_narrowed"]);
                }
            }
            entry
        })
        .collect()
}

/// A static method with only the older types always runs. Everything else competes for room.
fn always_runs(listed: &Listed) -> bool {
    listed.kind == Kind::Static && listed.tier == 0
}

/// The targets to run after the static methods that always run, in order, and the ones left out.
/// Each side has 128 slots shared between both groups: changed members first, then the rest of
/// changed classes, and within those the targets with older types first.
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
        .map(|side| side.listed.values().filter(|l| always_runs(l)).count())
        .max()
        .unwrap_or(0);
    let mut ranks = BTreeMap::new();
    for side in before.into_iter().chain([after]) {
        for (key, listed) in &side.listed {
            if always_runs(listed) {
                continue;
            }
            let member = member(side, listed);
            let rank = if changed.contains(&member) {
                0
            } else if changed_classes.contains(&(member.0.as_str(), member.1.as_str())) {
                1
            } else {
                2
            };
            let ranked = (rank, listed.tier);
            let best = ranks.entry(key).or_insert(ranked);
            *best = ranked.min(*best);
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

/// How the helper is told to call a listed member: the mode, the types that build its object and
/// how many values that takes, and its parameter types.
fn called(found: &Listed) -> (&'static str, String, usize, String) {
    let spec = cases::signature(&found.spec);
    match found.kind {
        Kind::Static => ("run", String::new(), 0, spec),
        Kind::Ctor => ("ctor", String::new(), 0, spec),
        Kind::Instance if found.ctor_spec.is_empty() => ("new", String::new(), 0, spec),
        Kind::Instance => (
            "ctor_new",
            cases::signature(&found.ctor_spec),
            found.ctor_spec.split(',').count(),
            spec,
        ),
    }
}

impl Listed {
    /// Whether other calls can be made on its object first. An enum constant is shared by every
    /// call, so nothing is made before a call on one.
    pub(crate) fn takes_earlier_calls(&self) -> bool {
        self.kind == Kind::Instance && !self.ctor_spec.starts_with('!')
    }

    /// The class it belongs to, by module and name.
    pub(crate) fn class(&self) -> (usize, &str) {
        (self.module, &self.class)
    }

    pub(crate) fn method(&self) -> &str {
        &self.method
    }

    /// What builds its parameters and what builds its constructor's, as the helper listed them.
    pub(crate) fn specs(&self) -> (Vec<&str>, Vec<&str>) {
        fn split(specs: &str) -> Vec<&str> {
            specs.split(',').filter(|s| !s.is_empty()).collect()
        }
        (split(&self.spec), split(&self.ctor_spec))
    }

    /// The types of its input, the constructor's first, and how many of them are the constructor's.
    pub(crate) fn input_types(&self) -> (Vec<String>, usize) {
        let (_, built, _, given) = called(self);
        let split = |types: &str| {
            let types = types.split(',').filter(|t| !t.is_empty());
            types.map(str::to_owned).collect::<Vec<_>>()
        };
        let mut types = split(&built);
        let constructor_parameters = types.len();
        types.extend(split(&given));
        (types, constructor_parameters)
    }
}

/// Runs rows the caller wrote, each group on one listed method, and returns what every row did.
/// A row whose two runs differ has nothing. A group that could not run at all is an error.
pub(crate) fn run_rows(
    path: &std::path::Path,
    listed: &BTreeMap<String, Listed>,
    groups: &[(&str, Vec<String>)],
    image: &str,
) -> Result<Vec<Result<Vec<Option<Observation>>>>> {
    let mut plan = String::new();
    for (id, (key, rows)) in groups.iter().enumerate() {
        let found = listed.get(*key).ok_or("missing execution target")?;
        // The "+" asks the helper for what each call changes.
        let wire = rows.iter().map(|row| format!("+{row}\n"));
        std::fs::write(path.join(format!("cases-{id}")), wire.collect::<String>())?;
        let (mode, ctor_sig, _, method_sig) = called(found);
        plan.push_str(&format!(
            "{id} {} {mode} {} {} {} {} 0\n",
            found.module,
            found.class,
            dash(&ctor_sig),
            found.method,
            dash(&method_sig)
        ));
    }
    std::fs::write(path.join("plan"), &plan)?;
    let data = sandbox::batch(path, "@cases", image)?;
    let mut lines = data.lines();
    let mut ran = Vec::new();
    for (id, (_, rows)) in groups.iter().enumerate() {
        let raw = section(&mut lines, &id.to_string())?;
        ran.push(if raw == "failed\n" {
            Err("the calls crashed or did not finish in time".into())
        } else {
            sandbox::parse_scenarios(&raw, rows.len())
        });
    }
    if lines.next() != Some("end") || lines.next().is_some() {
        return Err("invalid execution trailer".into());
    }
    Ok(ran)
}

enum Decoded {
    Ran(Result<Vec<Observation>>),
    Late,
}

fn dash(s: &str) -> &str {
    if s.is_empty() { "-" } else { s }
}

fn execute(side: Side, order: &[String], hints: &Hints, image: &str) -> Result<Inventory> {
    let Side { dir, data } = side;
    let ListedSide {
        modules,
        listed,
        mut inventory,
    } = data;
    let first = listed
        .iter()
        .filter(|(_, l)| always_runs(l))
        .map(|(key, _)| key);
    let rest = order
        .iter()
        .filter(|key| listed.get(*key).is_some_and(|l| !always_runs(l)));
    let path = dir.path().join("snapshot");
    let keys = first.chain(rest).collect::<Vec<_>>();
    let may_defer = |_: &String, l: &Listed| !always_runs(l);
    let batch = run_targets(&path, &modules, &listed, &keys, hints, image, may_defer)?;
    for (key, why) in &batch.unplanned {
        if listed.get(key).is_some_and(always_runs) {
            return Err(why.clone().into());
        }
    }
    inventory.methods = batch.methods;
    inventory.not_run.extend(batch.late);
    inventory
        .not_run
        .extend(batch.unplanned.into_iter().map(|(key, _)| key));
    Ok(inventory)
}

/// What one container run gave back.
#[derive(Default)]
pub(crate) struct Batch {
    pub methods: BTreeMap<String, Observed>,
    /// Deferrable targets that did not fit this run, in the order given.
    pub late: Vec<String>,
    /// Targets no inputs can be planned for, and why.
    pub unplanned: Vec<(String, String)>,
}

/// Plans inputs for `keys`, runs them in that order in one container and reads what came back.
/// A target that `may_defer` rejects is never put off for time or room.
pub(crate) fn run_targets(
    path: &std::path::Path,
    modules: &[String],
    listed: &BTreeMap<String, Listed>,
    keys: &[&String],
    hints: &Hints,
    image: &str,
    may_defer: impl Fn(&String, &Listed) -> bool,
) -> Result<Batch> {
    let mut batch = Batch::default();
    let mut plan = String::new();
    let mut remaining = 8_000_000usize;
    let mut execution_order = Vec::new();
    // Targets the plan has no room for, by their place in `keys`.
    let mut crowded = BTreeSet::new();
    for (place, &key) in keys.iter().enumerate() {
        let found = listed.get(key).ok_or("missing execution target")?;
        let may_defer = may_defer(key, found);
        let combined_spec = if found.ctor_spec.is_empty() {
            found.spec.clone()
        } else if found.spec.is_empty() {
            found.ctor_spec.clone()
        } else {
            format!("{},{}", found.ctor_spec, found.spec)
        };
        let planned = Cases::plan_naming(
            &combined_spec,
            &hints.ints,
            &hints.longs,
            &hints.literals,
            &hints.decimals,
            &hints.names,
        );
        let cases = match planned {
            Ok(cases) => cases,
            Err(err) => {
                batch.unplanned.push((key.clone(), err.to_string()));
                continue;
            }
        };
        let wire = cases.wire();
        let Some(rest) = remaining.checked_sub(wire.len()) else {
            if may_defer {
                crowded.insert(place);
                continue;
            }
            return Err("typed plan exceeds 8 MB".into());
        };
        remaining = rest;
        let id = execution_order.len();
        std::fs::write(path.join(format!("cases-{id}")), wire)?;
        execution_order.push((place, key.clone(), may_defer));
        let (mode, ctor_sig, ctor_arity, method_sig) = called(found);
        debug_assert!(ctor_arity > 0 || method_sig == cases.signature);
        plan.push_str(&format!(
            "{id} {} {mode} {} {} {} {} {}\n",
            found.module,
            found.class,
            dash(&ctor_sig),
            found.method,
            dash(&method_sig),
            u8::from(may_defer)
        ));
        let target = Target {
            class: found.class.clone(),
            method: found.method.clone(),
            kind: method_sig,
        };
        batch.methods.insert(
            key.clone(),
            Observed {
                module: modules[found.module].clone(),
                target,
                kind: found.kind,
                ctor_arity,
                ctor_sig,
                constant: found.ctor_spec.starts_with('!'),
                cases,
                outcomes: Err("no execution".into()),
            },
        );
    }
    if !plan.is_empty() {
        std::fs::write(path.join("plan"), &plan)?;
        let data = sandbox::batch(path, "@cases", image)?;
        let mut lines = data.lines();
        for (id, (place, key, may_defer)) in execution_order.into_iter().enumerate() {
            let entry = batch
                .methods
                .get_mut(&key)
                .ok_or("missing execution target")?;
            let with_state = entry.kind != Kind::Static;
            let is_ctor = entry.kind == Kind::Ctor;
            let allow_ctor_throw = entry.ctor_arity > 0;
            match decode(
                &mut lines,
                &id.to_string(),
                entry.cases.rows.len(),
                with_state,
                is_ctor,
                allow_ctor_throw,
            )? {
                Decoded::Late if may_defer => {
                    batch.methods.remove(&key);
                    crowded.insert(place);
                }
                Decoded::Late => return Err("unexpected late static method".into()),
                Decoded::Ran(outcomes) => entry.outcomes = outcomes,
            }
        }
        if lines.next() != Some("end") || lines.next().is_some() {
            return Err("invalid execution trailer".into());
        }
    }
    batch.late = crowded.into_iter().map(|at| keys[at].clone()).collect();
    Ok(batch)
}

/// The lines the helper wrote for one target.
fn section(lines: &mut std::str::Lines<'_>, id: &str) -> Result<String> {
    if lines.next() != Some(&format!("run {id}")) {
        return Err("mismatched method id".into());
    }
    let mut raw = String::new();
    loop {
        let item = lines.next().ok_or("truncated method results")?;
        if item == "done" {
            return Ok(raw);
        }
        raw.push_str(item);
        raw.push('\n');
    }
}

fn decode(
    lines: &mut std::str::Lines<'_>,
    id: &str,
    count: usize,
    with_state: bool,
    is_ctor: bool,
    allow_ctor_throw: bool,
) -> Result<Decoded> {
    let raw = section(lines, id)?;
    if raw == "late\n" {
        return Ok(Decoded::Late);
    }
    Ok(Decoded::Ran(sandbox::parse_observations(
        &raw,
        &(0..count as i64).collect::<Vec<_>>(),
        with_state,
        is_ctor,
        allow_ctor_throw,
    )))
}

/// Modules whose behavior a clean result would not cover: ones that compile on only one side,
/// and edited ones with no method compared, whether or not they compiled. A module whose libraries
/// changed counts as edited.
pub(crate) fn unverified<'a>(
    a: &'a Snapshot,
    b: &'a Snapshot,
    libraries: [Option<&Libraries>; 2],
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
            let [old_jars, new_jars] = libraries.map(|l| l.map(|l| l.of(m)));
            let edited = edited.contains(*m) || old_jars != new_jars;
            before.contains(*m) != after.contains(*m)
                || build_changed && after.contains(*m)
                || edited && !covered
        })
        .collect()
}

struct Comparison {
    matched: usize,
    state_compared: usize,
    changes: usize,
    /// The changes where what the call returned or threw differs, not only the object's state.
    result_changes: usize,
    unmatched: usize,
    ctor_throw_asymmetry: usize,
    witness: Value,
    state_complete: bool,
    schema_changed: bool,
    unreadable_fields: BTreeSet<String>,
    /// Why some returned object could not be compared.
    gap: Option<&'static str>,
}

fn compare_rows(
    old: &Cases,
    x: &[Observation],
    new: &Cases,
    y: &[Observation],
    ctor_arity: usize,
) -> Comparison {
    let mut prior = old
        .rows
        .iter()
        .zip(x)
        .map(|(r, v)| (json!(r).to_string(), v))
        .collect::<BTreeMap<_, _>>();
    let mut matched = 0;
    let mut state_compared = 0;
    let mut changes = 0;
    let mut result_changes = 0;
    let mut missing = 0;
    let mut ctor_throw_asymmetry = 0;
    let mut best = None;
    let mut witness = Value::Null;
    let mut schema_changed = false;
    let mut unreadable_fields = BTreeSet::new();
    let mut gap = None;
    let mut unbuilt = 0;
    // Where a compared call got a built object.
    let mut built = BTreeSet::new();
    for (i, (row, obs)) in new.rows.iter().zip(y).enumerate() {
        let Some(reference) = prior.remove(&json!(row).to_string()) else {
            missing += 1;
            continue;
        };
        if ctor_arity > 0 {
            let old_threw = reference.result["type"] == "ctor_throw";
            let new_threw = obs.result["type"] == "ctor_throw";
            if old_threw && new_threw {
                continue;
            }
            if old_threw != new_threw {
                ctor_throw_asymmetry += 1;
                continue;
            }
        }
        let refused = |o: &Observation| o.result["type"] == "input_throw";
        match (refused(reference), refused(obs)) {
            (true, true) => continue,
            (false, false) => {}
            _ => {
                unbuilt += 1;
                continue;
            }
        }
        matched += 1;
        built.append(&mut cases::object_places([row]));
        let result_differs = differs(&reference.result, &obs.result).unwrap_or_else(|why| {
            gap = Some(why);
            false
        });
        let mut row_state_diffs = Vec::new();
        match (&reference.state, &obs.state) {
            (Some(old_map), Some(new_map)) => {
                state_compared += 1;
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
            (Some(map), None) | (None, Some(map)) => {
                for (k, v) in map {
                    if v.is_none() {
                        unreadable_fields.insert(k.clone());
                    }
                }
                if !result_differs {
                    schema_changed = true;
                }
            }
        }
        let marked = |mark: &str| {
            let has = |o: &Observation| o.arguments.values().any(|digest| digest == mark);
            has(reference) || has(obs)
        };
        let statics = |o: &Observation| o.arguments.get(&sandbox::STATIC_STATE).cloned();
        let lost = [statics(reference), statics(obs)].contains(&Some("unread".into()));
        if marked("unread") {
            gap = Some(if lost {
                "what a call wrote into static fields could not be compared"
            } else {
                "an input object could not be read"
            });
        }
        if marked("shared") {
            gap = Some("a call changed an enum constant, which later calls share");
        }
        // Objects of classes that declare other fields have other digests, whatever they hold.
        let reshaped = |k: &usize| {
            let pair = (reference.arguments.get(k), obs.arguments.get(k));
            let (Some(old), Some(new)) = pair else {
                return false;
            };
            old.split_once('/').map(|d| d.1) != new.split_once('/').map(|d| d.1)
        };
        if let Some(position) = reference.arguments.keys().find(|k| reshaped(k)) {
            gap = Some(if *position == sandbox::STATIC_STATE {
                "the static fields of a class changed"
            } else {
                "the fields of a changed input object changed"
            });
        }
        let argument_diffs: Vec<usize> = reference
            .arguments
            .keys()
            .chain(obs.arguments.keys())
            .filter(|k| {
                let (old, new) = (reference.arguments.get(k), obs.arguments.get(k));
                !reshaped(k)
                    && old != new
                    && [old, new]
                        .iter()
                        .all(|d| d.is_none_or(|d| d != "unread" && d != "shared"))
            })
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if !result_differs && row_state_diffs.is_empty() && argument_diffs.is_empty() {
            continue;
        }
        changes += 1;
        result_changes += usize::from(result_differs);
        let size: Vec<u64> = row.iter().map(magnitude).collect();
        // A differing result says more than a state-only difference, so it ranks first.
        let rank = (!result_differs, size);
        if best.as_ref().is_none_or(|b| &rank < b) {
            best = Some(rank);
            let mut item = if ctor_arity > 0 {
                let (ctor_val, method_val) = new.split_input(i, ctor_arity);
                json!({
                    "constructor_input": ctor_val,
                    "input": method_val,
                    "before": crate::safe(&reference.result, false),
                    "after": crate::safe(&obs.result, false),
                })
            } else {
                json!({
                    "input": new.input(i),
                    "before": crate::safe(&reference.result, false),
                    "after": crate::safe(&obs.result, false),
                })
            };
            if !row_state_diffs.is_empty() {
                item["state_differences"] = json!(row_state_diffs);
            }
            let (statics, inputs): (Vec<usize>, Vec<usize>) = argument_diffs
                .iter()
                .partition(|position| **position == sandbox::STATIC_STATE);
            if !inputs.is_empty() {
                item["argument_differences"] = json!(inputs);
            }
            if !statics.is_empty() {
                item["static_state_differs"] = json!(true);
            }
            witness = item;
        }
    }
    // A method that only ever saw null in place of an object was not compared with one.
    if !cases::object_places(&new.rows).is_subset(&built) {
        gap = Some("no compared call received a built object");
    }
    let state_complete = state_compared > 0 && !schema_changed && unreadable_fields.is_empty();
    Comparison {
        matched,
        state_compared,
        changes,
        result_changes,
        unmatched: missing + prior.len() + ctor_throw_asymmetry + unbuilt,
        ctor_throw_asymmetry,
        witness,
        state_complete,
        schema_changed,
        unreadable_fields,
        gap,
    }
}

/// How large an input is, to show the smallest one that differs.
fn magnitude(value: &Value) -> u64 {
    match value {
        Value::String(s) => s.chars().count() as u64,
        Value::Bool(b) => u64::from(*b),
        Value::Number(n) => n.as_i64().unwrap_or_default().unsigned_abs(),
        Value::Array(bytes) => bytes.len() as u64,
        Value::Object(built) if built.contains_key("object") => {
            let arguments = built["arguments"].as_array().into_iter().flatten();
            arguments.map(magnitude).fold(1, u64::saturating_add)
        }
        Value::Object(list) if list.contains_key("list") => {
            let values = list["list"].as_array().into_iter().flatten();
            values.map(magnitude).fold(1, u64::saturating_add)
        }
        Value::Object(buffer) => buffer["bytes"].as_array().map_or(0, Vec::len) as u64 + 1,
        _ => u64::MAX,
    }
}

/// Whether two results differ, or why that cannot be said.
fn differs(old: &Value, new: &Value) -> std::result::Result<bool, &'static str> {
    let same_class =
        old["type"] == "object" && new["type"] == "object" && old["value"] == new["value"];
    if !same_class {
        return Ok(old != new);
    }
    let (Some(a), Some(b)) = (old["digest"].as_str(), new["digest"].as_str()) else {
        return Err("a returned object could not be read");
    };
    if a == b {
        return Ok(false);
    }
    // Each entry is a class inside the object and the fields it declares.
    let layout = |result: &Value| {
        let classes = result["layout"].as_str().unwrap_or_default().split(',');
        classes
            .filter_map(|class| class.split_once('.'))
            .map(|(class, fields)| (class.to_owned(), fields.to_owned()))
            .collect::<BTreeMap<_, _>>()
    };
    let before = layout(old);
    let mut after = layout(new).into_iter();
    if after.any(|(class, now)| before.get(&class).is_some_and(|was| *was != now)) {
        return Err("the fields of a returned object changed");
    }
    Ok(true)
}

/// A call with no result, field or argument write to compare. A throw alone does not count,
/// since a null argument throws whatever the method does with any other input.
fn silent(observation: &Observation) -> bool {
    matches!(observation.result["type"].as_str(), Some("void" | "throw"))
        && observation.arguments.is_empty()
        && observation.state.as_ref().is_none_or(BTreeMap::is_empty)
}

fn names(modules: &BTreeSet<String>) -> Vec<&str> {
    modules.iter().map(|m| snapshot::display(m)).collect()
}

pub fn check(args: &[String], audit: bool) -> Result<Value> {
    let engine = match (audit, args.first().map(String::as_str)) {
        (true, Some("--junit4")) => Some(crate::junit::Engine::Four),
        (true, Some("--junit5")) => Some(crate::junit::Engine::Five),
        _ => None,
    };
    let execute = engine.is_some();
    let args = if execute { &args[1..] } else { args };
    let (experiment, args) = match args {
        [flag, rest @ ..] if execute && flag == "--assertions" => (Some(0), rest),
        [flag, n, rest @ ..] if execute && flag == "--mutate" => {
            let count = n
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=24).contains(n))
                .ok_or("expected --mutate 1..24")?;
            (Some(count), rest)
        }
        _ => (None, args),
    };
    let fetching = args.iter().any(|a| a == "--fetch");
    if audit && fetching {
        return Err("audit never fetches dependencies".into());
    }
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
        _ if audit => return Err(format!("usage: {}", crate::AUDIT_USAGE).into()),
        _ => return Err(format!("usage: {}", crate::CHECK_USAGE).into()),
    };
    let scope = if execute {
        Scope::TestExecution
    } else if audit {
        Scope::TestSources
    } else {
        Scope::Check
    };
    let (a, b, selection) = revisions(repo, base, fetching, scope)?;
    let test_changes = if let Some(old) = &a {
        old.tests
            .keys()
            .chain(b.tests.keys())
            .filter(|p| old.tests.get(*p) != b.tests.get(*p))
            .collect::<BTreeSet<_>>()
    } else {
        BTreeSet::new()
    };
    let mut review = crate::test_signals::review(a.as_ref(), &b);
    let mut report = if audit {
        let incomplete = review["incomplete_files"] != 0 || review["method_entries"] == 0;
        let status = if incomplete {
            "inconclusive"
        } else if review["flagged_files"] != 0 {
            "review_required"
        } else {
            "no_signals_observed"
        };
        json!({"status":status,"partial":true,"scope":"test sources only","expectations_verified":false})
    } else {
        behavior(a.as_ref(), &b, fetching.then_some(repo)).unwrap_or_else(
            |e| json!({"status":"inconclusive","reason":e.to_string(),"partial":true}),
        )
    };
    if let Some(engine) = engine {
        crate::junit::attach(engine, &mut report, a.as_ref(), &b, &mut review, experiment);
    }
    report["selection"] = json!(selection);
    report["reference"] = json!(a.as_ref().map(|s| &s.rev));
    report["candidate"] = json!(b.rev);
    report["changed_tests"] = json!(test_changes);
    report["test_review"] = if execute {
        json!("see the requested JUnit runner for execution evidence and missing runs")
    } else {
        json!("source hints only; project tests not executed")
    };
    report["test_signals"] = review;
    report["intent"] = json!("unresolved");
    Ok(report)
}

/// The values inputs are built around: numbers on changed lines, or every number without a
/// reference.
pub(crate) struct Hints {
    pub ints: Vec<i64>,
    pub longs: Vec<i64>,
    pub literals: Vec<i64>,
    pub decimals: Vec<f64>,
    /// The names of enum constants, which a text input can also be.
    pub names: Vec<String>,
    /// Some numbers in the sources were left out.
    pub limited: bool,
}

pub(crate) fn hints(a: Option<&Snapshot>, b: &Snapshot) -> Hints {
    match a {
        Some(old) => Hints {
            names: constant_names(&[old, b]),
            ..hints_from(
                snapshot::changed(old, b),
                snapshot::changed_decimals(old, b),
            )
        },
        None => every_number(&[b]),
    }
}

/// The first names by the alphabet, since every one of them is tried with every other input.
fn constant_names(versions: &[&Snapshot]) -> Vec<String> {
    let found = versions.iter().flat_map(|s| s.main.values());
    let found = found
        .flat_map(|src| inputs::constants(src))
        .collect::<BTreeSet<_>>();
    found.into_iter().take(16).collect()
}

/// Every number in these versions, so both can be run on the same inputs.
pub(crate) fn every_number(versions: &[&Snapshot]) -> Hints {
    let sources = || versions.iter().flat_map(|s| s.main.values());
    let found = hints_from(
        sources().flat_map(|src| inputs::numbers(src)).collect(),
        sources()
            .flat_map(|src| {
                inputs::decimals(src)
                    .into_iter()
                    .chain(inputs::amounts(src))
            })
            .collect(),
    );
    Hints {
        names: constant_names(versions),
        ..found
    }
}

fn hints_from(mut literals: Vec<i64>, mut decimals: Vec<f64>) -> Hints {
    literals.sort_unstable_by_key(|v| (v.unsigned_abs(), *v));
    literals.dedup();
    decimals.sort_by(|a, b| a.abs().total_cmp(&b.abs()).then(a.total_cmp(b)));
    decimals.dedup_by_key(|n| n.to_bits());
    let limited = literals.len() > 400 || decimals.len() > 400;
    literals.truncate(400);
    decimals.truncate(400);
    Hints {
        ints: inputs::generate("combined", &literals, true),
        longs: inputs::generate("combined", &literals, false),
        literals,
        decimals,
        names: Vec::new(),
        limited,
    }
}

fn behavior(a: Option<&Snapshot>, b: &Snapshot, fetch_from: Option<&str>) -> Result<Value> {
    let hints = hints(a, b);
    let image = sandbox::image()?;
    let root = fetch_from
        .map(|repo| git(repo, &["rev-parse", "--show-toplevel"]))
        .transpose()?;
    let fetch = |s: &Snapshot| {
        root.as_deref()
            .map(|root| fetch::fetch(root.trim_end_matches('\n'), &s.rev, &image))
            .transpose()
    };
    let fetched = a
        .map(fetch)
        .transpose()
        .and_then(|old| Ok([old.flatten(), fetch(b)?]));
    // A failed fetch on either side drops the libraries of both, so that they compile alike.
    let (libraries, fetch_failed) = match fetched {
        Ok(libraries) => (libraries, None),
        Err(e) => ([None, None], Some(e.to_string())),
    };
    let report = compare(a, b, &hints, &image, &libraries, root.is_some());
    match fetch_failed {
        Some(why) => Ok(without_libraries(report, why)),
        None => report,
    }
}

/// What a run without the libraries of a failed fetch may say. It can show a difference, never
/// the lack of one. When nothing could be run at all, the failed fetch is the reason.
fn without_libraries(report: Result<Value>, why: String) -> Value {
    let Ok(mut report) = report else {
        return json!({"status":"inconclusive","reason":why,"partial":true});
    };
    if report["status"] != "difference_observed" {
        report["status"] = json!("inconclusive");
    }
    report["reason"] = json!(why);
    report["partial"] = json!(true);
    report
}

fn compare(
    a: Option<&Snapshot>,
    b: &Snapshot,
    hints: &Hints,
    image: &str,
    libraries: &[Option<Libraries>; 2],
    fetching: bool,
) -> Result<Value> {
    let [old_libraries, new_libraries] = libraries.each_ref().map(Option::as_ref);
    let after = list(b, a, image, new_libraries, false)?;
    let before = a
        .map(|old| list(old, Some(b), image, old_libraries, false))
        .transpose()?;
    let (order, mut not_run) = choose(before.as_ref().map(|s| &s.data), &after.data);
    let members: BTreeMap<String, Member> = before
        .iter()
        .chain([&after])
        .flat_map(|side| {
            let listed = side.data.listed.iter();
            listed.map(|(key, l)| (key.clone(), member(&side.data, l)))
        })
        .collect();
    let run = |side| execute(side, &order, hints, image);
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
    let mut explored = BTreeSet::new();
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
        let kind_mismatch = matches!((left, right), (Some(l), Some(r)) if l.kind != r.kind);
        let ctor_mismatch = matches!((left, right), (Some(l), Some(r)) if !kind_mismatch && l.ctor_sig != r.ctor_sig);
        let mismatch = kind_mismatch || ctor_mismatch;
        let with_state = operation.kind != Kind::Static;
        let is_ctor = operation.kind == Kind::Ctor;
        let ctor_arity = operation.ctor_arity;
        if is_ctor && !mismatch {
            record["kind"] = json!("constructor");
        } else if with_state && !mismatch {
            record["receiver"] = json!(if operation.constant {
                "enum constant"
            } else {
                "new object per call"
            });
            if ctor_arity > 0 {
                record["constructor"] = json!(operation.ctor_sig);
            }
        }
        let status = match (left.map(|p| &p.outcomes), right.map(|p| &p.outcomes)) {
            _ if kind_mismatch => {
                failed += 1;
                record["reason"] = json!("method changed between static and instance");
                "inconclusive"
            }
            _ if ctor_mismatch => {
                failed += 1;
                record["reason"] = json!("receiver constructor signature changed");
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
                let cmp = compare_rows(old, x, cases, y, ctor_arity);
                let count = cmp.changes;
                let unmatched = cmp.unmatched;
                record["unmatched_cases"] = json!(unmatched);
                record["difference_count"] = json!(count);
                record["result_difference_count"] = json!(cmp.result_changes);
                record["smallest_observed"] = cmp.witness;
                if with_state {
                    record["state"] = json!(if cmp.state_compared == 0 {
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
                let no_constructed =
                    (ctor_arity > 0 && cmp.matched == 0) || (is_ctor && cmp.state_compared == 0);
                if cmp.ctor_throw_asymmetry > 0 && cmp.ctor_throw_asymmetry == unmatched {
                    record["reason"] =
                        json!("constructor threw on one side for some sampled inputs");
                } else if unmatched > 0 {
                    record["reason"] = json!("sampled input sets differ");
                } else if no_constructed && count == 0 {
                    record["reason"] = json!("constructor threw on all sampled inputs");
                } else if let Some(why) = cmp.gap
                    && count == 0
                {
                    record["reason"] = json!(why);
                }
                if old.truncated {
                    record["truncated"] = json!(true);
                }
                // A void method with no fields and no written argument shows nothing.
                // A constructor that refused an input says nothing about the method.
                let mut calls = x.iter().chain(y).filter(|o| {
                    !matches!(
                        o.result["type"].as_str(),
                        Some("ctor_throw" | "input_throw")
                    )
                });
                let unobserved = count == 0 && calls.all(silent);
                if unobserved {
                    if record["reason"].is_null() {
                        record["reason"] = json!(
                            "no sampled call returned a value, kept state or wrote into an argument"
                        );
                    }
                } else {
                    compared += 1;
                }
                if count > 0
                    || (!unobserved
                        && !no_constructed
                        && unmatched == 0
                        && cmp.gap.is_none()
                        && (!with_state || cmp.state_complete))
                {
                    compared_members.insert((
                        operation.module.clone(),
                        target.class.clone(),
                        outline::signature(&target.method, &target.kind),
                    ));
                }
                if count > 0 {
                    changes += 1;
                    "difference_observed"
                } else if unmatched > 0 || no_constructed {
                    failed += 1;
                    "inconclusive"
                } else if cmp.gap.is_some() || with_state && !cmp.state_complete {
                    unreadable_state = true;
                    "inconclusive"
                } else if unobserved {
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
                        let sample = if ctor_arity > 0 {
                            let (ctor_val, method_val) = cases.split_input(i, ctor_arity);
                            json!({"constructor_input":ctor_val,"input":method_val,"result":value})
                        } else {
                            json!({"input":cases.input(i),"result":value})
                        };
                        samples.push(sample);
                    }
                }
                explored.insert((
                    operation.module.clone(),
                    target.class.clone(),
                    outline::signature(&target.method, &target.kind),
                ));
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
    let deferred = not_run.iter().filter_map(|key| members.get(key).cloned());
    let changed_results = changed_members(
        &before,
        &after,
        &compared_members,
        &explored,
        &deferred.collect(),
    );
    compared_members.retain(|key| !narrowed(&before, &after, key));
    // Without a reference nothing was edited, only new.
    let changed_members = Outline::unverified(&before.outline, &after.outline, &compared_members);
    let unverified = match a {
        Some(old) => unverified(
            old,
            b,
            [old_libraries, new_libraries],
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
        "scope":"eligible static methods, simple-argument constructors, and instance methods on a new object, in compiled main Java source sets",
        "dependencies":fetching.then(|| json!({
            "jars_before":old_libraries.map(Libraries::count),
            "jars_after":new_libraries.map(Libraries::count),
        })),
        "uncompiled_before":names(&before.uncompiled),"uncompiled_after":names(&after.uncompiled),
        "unverified_modules":unverified.iter().map(|m|snapshot::display(m)).collect::<Vec<_>>(),
        "changed_members":changed_results,
        "unverified_changes":changed_members.changes,
        "unverified_files":changed_members.files,
        "image":image,"input_counts":{"int":hints.ints.len(),"long":hints.longs.len()},"strategy":"combined","seed":42,
        "candidate_only":added,"reference_only":removed,"not_run":not_run,
        "numeric_hints_limited":hints.limited,
        "partial":uncompiled||hints.limited||results.iter().any(|r|r["truncated"]==true||r["unmatched_cases"].as_u64().unwrap_or(0)>0||matches!(r.get("state").and_then(Value::as_str),Some("unreadable"|"schema_changed"|"not_compared")))||added+removed+failed+not_run.len()>0||!before.skipped.is_empty()||!after.skipped.is_empty(),
        "compared":compared,"changed":changes,"failed":failed,"methods":results,
        "unsupported_before":before.skipped,"unsupported_after":after.skipped,
        "repeats_per_side":2
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_without_libraries_never_reports_no_difference() {
        let why = || "dependency fetch failed: nope".to_owned();
        for (seen, told) in [
            ("no_difference_observed", "inconclusive"),
            ("inconclusive", "inconclusive"),
            ("difference_observed", "difference_observed"),
        ] {
            let report = without_libraries(Ok(json!({"status":seen,"partial":false})), why());
            assert_eq!(report["status"], told, "{seen}");
            assert_eq!(report["partial"], true);
            assert_eq!(report["reason"], why());
        }
        let report = without_libraries(Err("nothing compiled".into()), why());
        assert_eq!(report["status"], "inconclusive");
        assert_eq!(report["reason"], why());
    }

    #[test]
    fn compare_common_enum_cases_and_shortest_string() {
        let old = Cases::plan("Tier=BASIC,java.lang.String", &[], &[], &[], &[]).unwrap();
        let new = Cases::plan("Tier=BASIC|VIP,java.lang.String", &[], &[], &[], &[]).unwrap();
        let x = vec![
            Observation {
                result: json!(0),
                state: None,
                arguments: BTreeMap::new(),
            };
            old.rows.len()
        ];
        let y = vec![
            Observation {
                result: json!(1),
                state: None,
                arguments: BTreeMap::new(),
            };
            new.rows.len()
        ];
        let cmp = compare_rows(&old, &x, &new, &y, 0);
        assert_eq!(cmp.changes, old.rows.len());
        assert_eq!(cmp.unmatched, new.rows.len() - old.rows.len());
        assert_eq!(cmp.witness["input"], json!(["BASIC", ""]));
        assert!(Cases::plan(&format!("Tier={}", "A".repeat(257)), &[], &[], &[], &[]).is_err());
    }
    #[test]
    fn a_differing_result_is_counted_and_shown_before_a_state_only_row() {
        let cases = Cases::plan("boolean", &[], &[], &[], &[]).unwrap();
        let obs = |result: &str, state: &str| Observation {
            result: json!({"type":"int","value":result}),
            state: Some([("count".to_owned(), Some(state.to_owned()))].into()),
            arguments: BTreeMap::new(),
        };
        let cmp = compare_rows(
            &cases,
            &[obs("1", "a"), obs("1", "a")],
            &cases,
            &[obs("1", "b"), obs("2", "a")],
            0,
        );
        assert_eq!(cmp.changes, 2);
        assert_eq!(cmp.result_changes, 1);
        assert_eq!(cmp.witness["input"], json!(true));
    }
    #[test]
    fn compare_rows_tracks_state_diffs_unreadable_and_schema_changes() {
        let cases = Cases::plan("int", &[0], &[], &[], &[]).unwrap();
        let obs = |entries: &[(&str, Option<&str>)]| {
            vec![Observation {
                result: json!({"type":"void","value":""}),
                state: Some(
                    entries
                        .iter()
                        .map(|(k, v)| ((*k).to_owned(), v.map(str::to_owned)))
                        .collect(),
                ),
                arguments: BTreeMap::new(),
            }]
        };
        let d1 = "0".repeat(32);
        let d2 = "1".repeat(32);
        let diff = compare_rows(
            &cases,
            &obs(&[("count", Some(&d1))]),
            &cases,
            &obs(&[("count", Some(&d2))]),
            0,
        );
        assert_eq!(diff.changes, 1);
        assert!(diff.state_complete);
        assert_eq!(diff.witness["state_differences"], json!(["count"]));
        assert!(!diff.witness.to_string().contains(&d1));

        let unread = compare_rows(
            &cases,
            &obs(&[("d", None)]),
            &cases,
            &obs(&[("d", None)]),
            0,
        );
        assert_eq!(unread.changes, 0);
        assert!(!unread.state_complete);
        assert_eq!(unread.unreadable_fields, BTreeSet::from(["d".into()]));

        let renamed = compare_rows(
            &cases,
            &obs(&[("a", Some(&d1))]),
            &cases,
            &obs(&[("b", None)]),
            0,
        );
        assert_eq!(renamed.changes, 0);
        assert!(renamed.schema_changed);
        assert!(!renamed.state_complete);
        assert_eq!(renamed.unreadable_fields, BTreeSet::from(["b".into()]));

        let empty = compare_rows(&cases, &obs(&[]), &cases, &obs(&[]), 0);
        assert_eq!(empty.matched, 1);
        assert!(empty.state_complete);

        let asym = compare_rows(
            &cases,
            &obs(&[("a", Some(&d1))]),
            &cases,
            &obs(&[("a", None)]),
            0,
        );
        assert_eq!(asym.changes, 0);
        assert!(!asym.state_complete);
        assert_eq!(asym.unreadable_fields, BTreeSet::from(["a".into()]));

        let both = compare_rows(
            &cases,
            &[Observation {
                result: json!({"type":"int","value":"1"}),
                state: Some(BTreeMap::from([("count".into(), Some(d1.clone()))])),
                arguments: BTreeMap::new(),
            }],
            &cases,
            &[Observation {
                result: json!({"type":"int","value":"2"}),
                state: Some(BTreeMap::from([("count".into(), Some(d2.clone()))])),
                arguments: BTreeMap::new(),
            }],
            0,
        );
        assert_eq!(both.changes, 1);
        assert_eq!(both.witness["state_differences"], json!(["count"]));

        let other = Cases::plan("int", &[99], &[], &[], &[]).unwrap();
        let none_matched = compare_rows(
            &cases,
            &obs(&[("a", Some(&d1))]),
            &other,
            &obs(&[("a", Some(&d1))]),
            0,
        );
        assert_eq!(none_matched.matched, 0);
        assert!(!none_matched.state_complete);
    }
    #[test]
    fn compare_rows_handles_ctor_throw_and_split_witness() {
        let cases = Cases::plan("int,int", &[0, 1], &[], &[], &[]).unwrap();
        let ctor_throw = || Observation {
            result: json!({"type":"ctor_throw","value":"java.lang.IllegalArgumentException"}),
            state: None,
            arguments: BTreeMap::new(),
        };
        let ok = |v: &str| Observation {
            result: json!({"type":"int","value":v}),
            state: Some(BTreeMap::new()),
            arguments: BTreeMap::new(),
        };
        let x: Vec<_> = cases
            .rows
            .iter()
            .map(|r| if r[0] == 0 { ctor_throw() } else { ok("1") })
            .collect();
        let y: Vec<_> = cases
            .rows
            .iter()
            .map(|r| if r[0] == 0 { ctor_throw() } else { ok("2") })
            .collect();
        let cmp = compare_rows(&cases, &x, &cases, &y, 1);
        assert_eq!(cmp.matched, 2);
        assert_eq!(cmp.unmatched, 0);
        assert_eq!(cmp.changes, 2);
        assert_eq!(cmp.witness["constructor_input"], json!(1));
        assert_eq!(cmp.witness["input"], json!(0));

        let x_all_throw = vec![ctor_throw(); cases.rows.len()];
        let y_all_throw = vec![ctor_throw(); cases.rows.len()];
        let none = compare_rows(&cases, &x_all_throw, &cases, &y_all_throw, 1);
        assert_eq!(none.matched, 0);
        assert_eq!(none.unmatched, 0);
        assert_eq!(none.changes, 0);

        let one_sided = compare_rows(&cases, &x_all_throw, &cases, &y, 1);
        assert_eq!(one_sided.matched, 0);
        assert_eq!(one_sided.unmatched, 2);
        assert_eq!(one_sided.ctor_throw_asymmetry, 2);

        // Constructor throwing on one side and succeeding on the other is a result difference,
        // not a spurious schema change, and still records unreadable fields from the constructed side.
        let single = Cases::plan("int", &[0], &[], &[], &[]).unwrap();
        let ctor_diff = compare_rows(
            &single,
            &[Observation {
                result: json!({"type":"throw","value":"java.lang.IllegalArgumentException"}),
                state: None,
                arguments: BTreeMap::new(),
            }],
            &single,
            &[Observation {
                result: json!({"type":"new","value":""}),
                state: Some(BTreeMap::from([("secret".into(), None)])),
                arguments: BTreeMap::new(),
            }],
            0,
        );
        assert_eq!(ctor_diff.changes, 1);
        assert!(!ctor_diff.schema_changed);
        assert!(!ctor_diff.state_complete);
        assert_eq!(
            ctor_diff.unreadable_fields,
            BTreeSet::from(["secret".into()])
        );

        // Constructor throwing on both sides for every input leaves state_compared == 0.
        let ctor_both_throw = compare_rows(
            &single,
            &[Observation {
                result: json!({"type":"throw","value":"java.lang.IllegalArgumentException"}),
                state: None,
                arguments: BTreeMap::new(),
            }],
            &single,
            &[Observation {
                result: json!({"type":"throw","value":"java.lang.IllegalArgumentException"}),
                state: None,
                arguments: BTreeMap::new(),
            }],
            0,
        );
        assert_eq!(ctor_both_throw.matched, 1);
        assert_eq!(ctor_both_throw.state_compared, 0);
        assert!(!ctor_both_throw.state_complete);
    }
    #[test]
    fn a_returned_object_is_compared_only_when_it_can_be() {
        let single = Cases::plan("int", &[0], &[], &[], &[]).unwrap();
        let rows = |result: Value| {
            let observation = Observation {
                result,
                state: None,
                arguments: BTreeMap::new(),
            };
            vec![observation; single.rows.len()]
        };
        let object = |class: &str, layout: &str, digest: &str| {
            rows(json!({"type":"object","value":class,"layout":layout,"digest":digest}))
        };
        let unread = rows(json!({"type":"object","value":"p.A"}));
        let compared = |old: &[Observation], new: &[Observation]| {
            let cmp = compare_rows(&single, old, &single, new, 0);
            (cmp.changes > 0, cmp.gap)
        };
        let base = object("p.A", "1.aa", "d1");
        assert_eq!(compared(&base, &base), (false, None));
        assert_eq!(compared(&base, &object("p.A", "1.aa", "d2")), (true, None));
        assert_eq!(compared(&base, &object("p.B", "2.bb", "d2")), (true, None));
        // Another class inside is behavior. Other fields on the same class are not comparable.
        assert_eq!(
            compared(&base, &object("p.A", "1.aa,3.cc", "d2")),
            (true, None)
        );
        assert_eq!(
            compared(&base, &object("p.A", "1.ab", "d2")),
            (false, Some("the fields of a returned object changed"))
        );
        let unreadable = (false, Some("a returned object could not be read"));
        assert_eq!(compared(&base, &unread), unreadable);
        assert_eq!(compared(&unread, &unread), unreadable);
        let thrown = rows(json!({"type":"throw","value":"java.lang.Exception"}));
        assert_eq!(compared(&unread, &thrown), (true, None));
    }

    #[test]
    fn a_method_that_never_got_an_object_is_not_compared() {
        let cases = Cases::plan("demo.A(int)", &[0], &[], &[], &[]).unwrap();
        let rows = |built: &str, argument: Option<&str>| {
            let observe = |row: &Vec<Value>| Observation {
                result: if row[0].is_null() {
                    json!({"type":"int","value":"0"})
                } else {
                    json!({"type":built,"value":"0"})
                },
                state: None,
                arguments: argument
                    .map(|digest| BTreeMap::from([(0, digest.to_owned())]))
                    .unwrap_or_default(),
            };
            cases.rows.iter().map(observe).collect::<Vec<_>>()
        };
        let compared = |old: &[Observation], new: &[Observation]| {
            let cmp = compare_rows(&cases, old, &cases, new, 0);
            (cmp.changes, cmp.unmatched, cmp.gap)
        };
        let fine = rows("int", None);
        assert_eq!(compared(&fine, &fine), (0, 0, None));
        let refused = rows("input_throw", None);
        assert_eq!(
            compared(&refused, &refused),
            (0, 0, Some("no compared call received a built object"))
        );
        assert_eq!(compared(&fine, &refused).1, 1);
        let unread = rows("int", Some("unread"));
        assert_eq!(
            compared(&unread, &unread),
            (0, 0, Some("an input object could not be read"))
        );
    }

    #[test]
    fn overloads_and_deferred_members_get_their_own_result() {
        let side = |hashes: [&str; 3]| Inventory {
            outline: Outline::listing(&[
                "p.A f() 1",
                &format!("p.A f() {}", hashes[0]),
                &format!("p.A g() {}", hashes[1]),
                &format!("p.A h() {}", hashes[2]),
                &format!("p.A declarations {}", hashes[2]),
            ]),
            ..Inventory::default()
        };
        let g = (String::new(), "p.A".into(), "g()".into());
        let results = changed_members(
            &side(["2", "1", "1"]),
            &side(["3", "2", "2"]),
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeSet::from([g]),
        );
        assert_eq!(
            results,
            [
                json!({"module":".","member":"p.A.f()","result":"skipped","reasons":["ambiguous_overload"]}),
                json!({"module":".","member":"p.A.g()","result":"not_run"}),
                json!({"module":".","member":"p.A.h()","result":"failed"}),
            ]
        );
    }

    #[test]
    fn an_unread_file_and_old_reasons_are_not_passed_off() {
        let empty = BTreeSet::new();
        let results = |before: &Inventory, after: &Inventory| {
            changed_members(before, after, &empty, &empty, &empty)
        };
        let listing = |members: &[&str]| Inventory {
            outline: Outline::listing(members),
            ..Inventory::default()
        };
        let mut unread = listing(&[]);
        unread.outline.leave_unread("p/A.java");
        // A file the helper could not parse lists nothing, on either side.
        for (before, after) in [
            (&listing(&["p.A f() 1"]), &unread),
            (&unread, &listing(&["p.A f() 1"])),
        ] {
            assert_eq!(results(before, after)[0]["result"], "not_compiled");
        }
        let (key, skip) = skip_line("", "p.A f() private not_public").unwrap();
        let mut before = listing(&["p.A f() 1"]);
        before.reasons.insert(key, skip);
        let entry = &results(&before, &listing(&["p.A f() 2"]))[0];
        assert_eq!(entry["result"], "skipped");
        assert_eq!(entry["reasons_from"], "before", "{entry}");
    }

    #[test]
    fn only_known_skip_lines_are_read() {
        let (key, skip) = skip_line(
            "app",
            "p.A f(List) private not_public,parameter_type:java.util.List",
        )
        .unwrap();
        assert_eq!(key, ("app".into(), "p.A".into(), "f(List)".into()));
        let reasons: Vec<_> = skip.reasons.into_iter().map(|(_, r)| r).collect();
        assert_eq!(reasons, ["not_public", "parameter_type:java.util.List"]);
        for bad in [
            "p.A f() public made_up",
            "p.A f() public parameter_type",
            "p.A f() public not_public:x",
            "p.A f() friend not_public",
            "p.A f() public",
            "p.A f() public not_public extra",
        ] {
            assert!(skip_line("app", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn overloads_and_partial_output() {
        let mut lines =
            "run 0\n0:int:0031\n0:int:0031\ndone\nrun 1\nfailed\ndone\nrun 2\nlate\ndone\nrun 3\nlate\nextra\ndone\n"
                .lines();
        assert!(matches!(
            decode(&mut lines, "0", 1, false, false, false).unwrap(),
            Decoded::Ran(Ok(_))
        ));
        assert!(matches!(
            decode(&mut lines, "1", 1, false, false, false).unwrap(),
            Decoded::Ran(Err(_))
        ));
        assert!(matches!(
            decode(&mut lines, "2", 1, true, false, false).unwrap(),
            Decoded::Late
        ));
        assert!(matches!(
            decode(&mut lines, "3", 1, true, false, false).unwrap(),
            Decoded::Ran(Err(_))
        ));
        assert!(decode(&mut "run 0\n".lines(), "0", 1, false, false, false).is_err());
    }

    #[test]
    fn choose_prioritizes_changed_members_and_uses_per_side_budget() {
        let listed = |class: &str, method: &str, kind: Kind| Listed {
            module: 0,
            class: class.into(),
            ctor_spec: String::new(),
            method: method.into(),
            spec: "int".into(),
            kind,
            tier: 0,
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
        // 70 unique statics on each side (140 union, 70 max per side -> 58 non-static slots).
        for i in 0..70 {
            old_side.listed.insert(
                format!("Old.s{i}(int)"),
                listed("Old", &format!("s{i}"), Kind::Static),
            );
            new_side.listed.insert(
                format!("New.s{i}(int)"),
                listed("New", &format!("s{i}"), Kind::Static),
            );
        }
        for (class, method, kind) in [
            ("Unchanged", "u", Kind::Instance),
            ("Edited", "sibling", Kind::Instance),
            ("Edited", "target", Kind::Instance),
            ("Edited", "<init>", Kind::Ctor),
        ] {
            let key = format!("{class}.{method}(int)");
            old_side
                .listed
                .insert(key.clone(), listed(class, method, kind));
            new_side.listed.insert(key, listed(class, method, kind));
        }
        // Mark `Edited.target(int)` and `Edited.<init>(int)` as changed via outline.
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
            o.read(&format!("member 0 Edited <init>(int) {hash}"))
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
                "Edited.<init>(int)",
                "Edited.target(int)",
                "Edited.sibling(int)",
                "Unchanged.u(int)"
            ]
        );

        // No reference: all listed methods keep deterministic alphabetical order.
        let (solo_order, solo_left) = choose(None, &new_side);
        assert!(solo_left.is_empty());
        assert_eq!(solo_order.len(), 4);

        // 128 statics on one side leaves zero room for non-static targets.
        for i in 70..128 {
            new_side.listed.insert(
                format!("New.s{i}(int)"),
                listed("New", &format!("s{i}"), Kind::Static),
            );
        }
        let (full_order, full_left) = choose(Some(&old_side), &new_side);
        assert!(full_order.is_empty());
        assert_eq!(full_left.len(), 4);
    }
}

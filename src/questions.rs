//! Turns what `explore` saved into questions about behavior nobody decided on. One question
//! covers one method, parameter, class of input and outcome. Saved decisions settle them.
use crate::{
    Result,
    check::Hints,
    decisions::{self, Asked, Seen},
    explore, protect, scenario,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};

mod branch;

pub const USAGE: &str =
    "mnm questions [repo] [--changes | --base REF] [--fetch] [--answer] [--protection]";
const EXAMPLES: usize = 3;
/// More distinct return values than this for one class of input make a single question.
const MANY: usize = 3;
/// Characters of a returned text that a question shows.
const TEXT: usize = 200;

pub fn run(args: &[String]) -> Result<Value> {
    let (mut answering, mut protecting, mut changes) = (false, false, false);
    let mut base = None;
    let mut rest = Vec::new();
    let mut given = args.iter();
    while let Some(arg) = given.next() {
        match arg.as_str() {
            "--answer" => answering = true,
            "--protection" => protecting = true,
            "--changes" => changes = true,
            "--base" => {
                base = Some(given.next().ok_or_else(|| format!("usage: {USAGE}"))?);
            }
            _ => rest.push(arg.clone()),
        }
    }
    // Read first, so a broken answer is refused before the long run.
    let answer = answering.then(read_answer).transpose()?;
    let mut asking = if changes || base.is_some() {
        branch::asking(&rest, base.map(String::as_str))?
    } else {
        asking(explore::explored(&rest, USAGE)?, true)
    };
    let mut saved = decisions::load(&asking.root)?;
    let root = asking.root.clone();
    let mut key = snapshot(&asking.root, &asking.report, &saved)?;
    let mut new = Vec::new();
    let records = match answer {
        Some(answer) => {
            let today = decisions::today()?;
            let methods = callable(&asking.project);
            let (asked, methods) = (&asking.asked, &methods);
            decisions::accept(&answer, &key, asked, methods, &saved, &today)?
        }
        None => Vec::new(),
    };
    // One run for the scenarios of what is saved and of what is about to be.
    let added = records.iter().map(|(_, record)| record);
    run_scenarios(&asking.project, saved.values(), added, &mut asking.seen)?;
    if !records.is_empty() {
        decisions::save(&asking.root, &records)?;
        new = records.iter().map(|(_, r)| r["id"].clone()).collect();
        saved = decisions::load(&asking.root)?;
        key = snapshot(&asking.root, &asking.report, &saved)?;
    }
    let mut report = report(asking, &saved, key);
    if answering {
        report["saved"] = new.into();
    }
    if protecting {
        protect_decisions(&root, &mut report);
    }
    Ok(report)
}

/// Checks the test of every decision that holds. The rest are not run, and say why.
fn protect_decisions(root: &str, report: &mut Value) {
    let mut counts = BTreeMap::<String, usize>::new();
    for record in report["decisions"].as_array_mut().into_iter().flatten() {
        let found = match record["check"]["state"].as_str() {
            _ if record["overruled"] == true || record["disputed"] == true => continue,
            Some("satisfied") => protect::check(root, record),
            _ => {
                json!({"state":"not_checked","reason":"the decision is not satisfied by the code"})
            }
        };
        let state = found["state"].as_str().unwrap_or_default().to_owned();
        *counts.entry(state).or_default() += 1;
        record["protection"] = found;
    }
    report["protection"] = json!(counts);
}

fn read_answer() -> Result<Value> {
    let mut bytes = Vec::new();
    std::io::stdin().take(1_000_001).read_to_end(&mut bytes)?;
    if bytes.len() > 1_000_000 {
        return Err("answers exceed 1 MB".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "invalid answer JSON".into())
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Class {
    Ordinary,
    Negative,
    Zero,
    Empty,
    Missing,
    NotANumber,
    Lowest,
    Highest,
    Combined,
}

impl Class {
    fn name(self) -> &'static str {
        match self {
            Self::Ordinary => "ordinary",
            Self::Negative => "negative",
            Self::Zero => "zero",
            Self::Empty => "empty",
            Self::Missing => "missing",
            Self::NotANumber => "not-a-number",
            Self::Lowest => "lowest",
            Self::Highest => "highest",
            Self::Combined => "combined",
        }
    }
}

/// What an answer about a method has to match when it names no question.
fn callable(project: &scenario::Project) -> BTreeMap<String, Asked> {
    let methods = project.listed.iter();
    let methods = methods.filter(|(_, listed)| listed.takes_earlier_calls());
    methods
        .map(|(key, listed)| {
            let (types, constructor_parameters) = listed.input_types();
            let asked = Asked {
                method: key.clone(),
                types,
                constructor_parameters,
                inputs: BTreeSet::new(),
            };
            (key.clone(), asked)
        })
        .collect()
}

/// Runs every scenario the decisions expect something of, and adds what each did to `seen`. A new
/// one that cannot be run is refused, so that a mistake in it is not saved.
fn run_scenarios<'a>(
    project: &scenario::Project,
    saved: impl Iterator<Item = &'a Value>,
    added: impl Iterator<Item = &'a Value>,
    seen: &mut BTreeMap<String, Seen>,
) -> Result<()> {
    let records = saved.map(|r| (false, r)).chain(added.map(|r| (true, r)));
    let mut wanted = Vec::new();
    for (new, record) in records {
        let method = record["method"].as_str().unwrap_or_default();
        for example in record["expected"].as_array().into_iter().flatten() {
            if example.get("before").is_some() {
                wanted.push((new, method, example));
            }
        }
    }
    if wanted.is_empty() {
        return Ok(());
    }
    let examples = wanted.iter().map(|&(_, method, example)| (method, example));
    let ran = scenario::run(project, &examples.collect::<Vec<_>>())?;
    for ((new, method, example), ran) in wanted.into_iter().zip(ran) {
        if let (true, Err(why)) = (new, &ran) {
            return Err(format!("an expected example of {method} cannot be run: {why}").into());
        }
        // A method that is gone is reported as that.
        let Some(listed) = project.listed.get(method) else {
            continue;
        };
        let found = seen.entry(method.to_owned()).or_insert_with(|| Seen {
            types: listed.input_types().0,
            results: BTreeMap::new(),
            failed: BTreeMap::new(),
        });
        let key = decisions::example_key(example);
        match ran {
            Ok(result) => {
                let results = found.results.entry(key).or_default();
                if !results.contains(&result) {
                    results.push(result);
                }
            }
            Err(why) => {
                found.failed.insert(key, why);
            }
        }
    }
    Ok(())
}

struct Row {
    input: Vec<Value>,
    result: Value,
    /// What the call wrote into its arguments. Asked about only as a difference not covered.
    wrote: Value,
}

struct Method {
    module: Value,
    types: Vec<String>,
    constructor_parameters: usize,
    rows: Vec<Row>,
}

/// Rows that will share one question.
#[derive(Default)]
struct Group {
    rows: Vec<usize>,
    /// Rows merged in from a class of their own.
    merged: BTreeSet<usize>,
    varies: bool,
}

type Key = (Option<usize>, Class, String);

fn primitive(spec: &str) -> &str {
    match spec {
        "java.lang.Integer" => "int",
        "java.lang.Long" => "long",
        "java.lang.Byte" => "byte",
        "java.lang.Short" => "short",
        "java.lang.Character" => "char",
        "java.lang.Float" => "float",
        "java.lang.Double" => "double",
        other => other,
    }
}

fn class(spec: &str, value: &Value) -> Class {
    if value.is_null() {
        return Class::Missing;
    }
    let spec = primitive(spec);
    let ends = match spec {
        "byte" => Some((i64::from(i8::MIN), i64::from(i8::MAX))),
        "short" => Some((i64::from(i16::MIN), i64::from(i16::MAX))),
        "int" => Some((i64::from(i32::MIN), i64::from(i32::MAX))),
        "long" => Some((i64::MIN, i64::MAX)),
        _ => None,
    };
    if let (Some((low, high)), Some(n)) = (ends, value.as_i64()) {
        return match n {
            0 => Class::Zero,
            _ if n == low => Class::Lowest,
            _ if n == high => Class::Highest,
            _ if n < 0 => Class::Negative,
            _ => Class::Ordinary,
        };
    }
    if matches!(spec, "float" | "double") {
        let max = if spec == "float" {
            f64::from(f32::MAX)
        } else {
            f64::MAX
        };
        return match (value.as_str(), value.as_f64()) {
            (Some("NaN"), _) => Class::NotANumber,
            (Some("-Infinity"), _) => Class::Lowest,
            (Some(_), _) => Class::Highest,
            (_, Some(0.0)) => Class::Zero,
            (_, Some(n)) if n == -max => Class::Lowest,
            (_, Some(n)) if n == max => Class::Highest,
            (_, Some(n)) if n < 0.0 => Class::Negative,
            _ => Class::Ordinary,
        };
    }
    match spec {
        "char" if value == "\u{0}" => Class::Lowest,
        "char" if value == "\u{ffff}" => Class::Highest,
        "java.lang.String" if value == "" => Class::Empty,
        "java.math.BigDecimal" if value == "0" => Class::Zero,
        "java.math.BigDecimal" if value.as_str().is_some_and(|n| n.starts_with('-')) => {
            Class::Negative
        }
        "byte[]" | "java.nio.ByteBuffer" if length(value) == Some(0) => Class::Empty,
        _ if value["list"].as_array().is_some_and(Vec::is_empty) => Class::Empty,
        _ => Class::Ordinary,
    }
}

/// Bytes a method can read from an array or from a buffer's window.
fn length(value: &Value) -> Option<i64> {
    match value {
        Value::Array(bytes) => i64::try_from(bytes.len()).ok(),
        Value::Object(buffer) => Some(buffer["limit"].as_i64()? - buffer["position"].as_i64()?),
        _ => None,
    }
}

/// Orders the floating point numbers as integers, so that the next one up is one more.
fn ordinal(bits: i64, lowest: i64) -> i64 {
    if bits < 0 { lowest - bits } else { bits }
}

fn double(n: f64) -> i64 {
    ordinal(n.to_bits().cast_signed(), i64::MIN)
}

fn single(n: f64) -> i64 {
    let bits = (n as f32).to_bits().cast_signed();
    ordinal(bits.into(), i32::MIN.into())
}

/// Where a value sits relative to the numbers in the code: itself, or its length for a text or
/// bytes. Only the inputs sampled for a length count, because they differ in nothing else.
fn measure(spec: &str, value: &Value) -> Option<i64> {
    match primitive(spec) {
        "byte" | "short" | "int" | "long" => value.as_i64(),
        "float" => value.as_f64().map(single),
        "double" => value.as_f64().map(double),
        "char" => value
            .as_str()?
            .chars()
            .next()
            .map(|c| i64::from(u32::from(c))),
        "java.lang.String" => {
            let text = value.as_str()?;
            text.bytes()
                .all(|b| b == b'A')
                .then_some(i64::try_from(text.len()).ok()?)
        }
        // The sampled lengths count up from zero.
        "byte[]" | "java.nio.ByteBuffer" => {
            let mut bytes = value.as_array()?.iter().enumerate();
            bytes
                .all(|(i, b)| b.as_i64() == Some(i64::from(i as u8 as i8)))
                .then(|| length(value))?
        }
        _ => None,
    }
}

/// The numbers in the code as this type measures them, with how to write each.
fn limits(spec: &str, hints: &Hints) -> Vec<(i64, String)> {
    let whole = hints.literals.iter();
    match primitive(spec) {
        kind @ ("float" | "double") => {
            let place = if kind == "float" { single } else { double };
            let numbers = hints.decimals.iter().copied();
            numbers
                .chain(whole.map(|&n| n as f64))
                .map(|n| (place(n), n.to_string()))
                .collect()
        }
        _ => whole.map(|&n| (n, n.to_string())).collect(),
    }
}

fn outcome(result: &Value) -> String {
    result.to_string()
}

fn threw(result: &Value) -> bool {
    matches!(result["type"].as_str(), Some("throw" | "ctor_throw"))
}

/// The values a saved row holds. One value is saved bare.
fn values(saved: &Value, count: usize) -> Vec<Value> {
    match count {
        0 => Vec::new(),
        1 => vec![saved.clone()],
        _ => saved.as_array().cloned().unwrap_or_default(),
    }
}

fn types(signature: &Value) -> Vec<String> {
    let signature = signature.as_str().unwrap_or_default();
    let types = signature.split(',').filter(|t| !t.is_empty());
    types.map(str::to_owned).collect()
}

/// The observed calls by method. A constructor that threw while a method's object was built is
/// that constructor's behavior, so those calls are counted there.
fn methods(records: &BTreeMap<String, Value>) -> BTreeMap<String, Method> {
    let mut methods = BTreeMap::new();
    let mut rejected = Vec::new();
    for (key, record) in records {
        let Some(observations) = record["observations"].as_array() else {
            continue;
        };
        let built = types(&record["constructor"]);
        let given = types(&record["parameters"]);
        let constructor = format!(
            "{}.<init>({})",
            record["class"].as_str().unwrap_or_default(),
            built.join(",")
        );
        let known = records
            .get(&constructor)
            .is_some_and(|r| r["observations"].is_array());
        let mut rows = Vec::new();
        for observation in observations {
            let mut input = values(&observation["constructor_input"], built.len());
            let result = observation["result"].clone();
            if result["type"] == "ctor_throw" && known {
                let result = json!({"type":"throw","value":result["value"]});
                let wrote = Value::Null;
                rejected.push((
                    constructor.clone(),
                    Row {
                        input,
                        result,
                        wrote,
                    },
                ));
                continue;
            }
            input.extend(values(&observation["input"], given.len()));
            let wrote = observation["wrote"].clone();
            rows.push(Row {
                input,
                result,
                wrote,
            });
        }
        let method = Method {
            module: record["module"].clone(),
            constructor_parameters: built.len(),
            types: built.into_iter().chain(given).collect(),
            rows,
        };
        methods.insert(key.clone(), method);
    }
    for (constructor, row) in rejected {
        if let Some(method) = methods.get_mut(&constructor) {
            method.rows.push(row);
        }
    }
    methods
}

/// Merges groups of many different return values for one class of input into one.
fn collapse(groups: &mut BTreeMap<Key, Group>, method: &Method) {
    let mut returned: BTreeMap<(Option<usize>, Class), Vec<Key>> = BTreeMap::new();
    for (key, group) in groups.iter() {
        let result = &method.rows[group.rows[0]].result;
        if !threw(result) && result["type"] != "null" {
            returned
                .entry((key.0, key.1))
                .or_default()
                .push(key.clone());
        }
    }
    for ((param, class), keys) in returned {
        if keys.len() <= MANY {
            continue;
        }
        let mut all = Group {
            varies: true,
            ..Group::default()
        };
        for key in keys {
            if let Some(group) = groups.remove(&key) {
                all.rows.extend(group.rows);
                all.merged.extend(group.merged);
            }
        }
        groups.insert((param, class, String::new()), all);
    }
}

fn add(groups: &mut BTreeMap<Key, Group>, key: Key, row: usize, merged: bool) {
    let group = groups.entry(key).or_default();
    group.rows.push(row);
    if merged {
        group.merged.insert(row);
    }
}

/// Every row lands in exactly one group.
fn groups(method: &Method) -> BTreeMap<Key, Group> {
    let mut groups = BTreeMap::new();
    let only = (method.types.len() == 1).then_some(0);
    let (mut ends, mut mixed) = (Vec::new(), Vec::new());
    for (at, row) in method.rows.iter().enumerate() {
        let special = method
            .types
            .iter()
            .zip(&row.input)
            .map(|(spec, value)| class(spec, value))
            .enumerate()
            .filter(|(_, class)| *class != Class::Ordinary)
            .collect::<Vec<_>>();
        let result = outcome(&row.result);
        match special.as_slice() {
            [] => add(&mut groups, (only, Class::Ordinary, result), at, false),
            [(param, class @ (Class::Lowest | Class::Highest))] => {
                ends.push((at, *param, *class, result));
            }
            [(param, class)] => add(&mut groups, (Some(*param), *class, result), at, false),
            _ => mixed.push((at, special, result)),
        }
    }
    // The ends of a type join the inputs on their side when they behave the same.
    for (at, param, end, result) in ends {
        let sides: &[Class] = match end {
            Class::Lowest => &[Class::Negative, Class::Ordinary],
            _ => &[Class::Ordinary],
        };
        let side = sides
            .iter()
            .map(|&class| (Some(param), class, result.clone()))
            .find(|key| groups.contains_key(key));
        let merged = side.is_some();
        let key = side.unwrap_or((Some(param), end, result));
        add(&mut groups, key, at, merged);
    }
    collapse(&mut groups, method);
    // Several special values at once join a question about one of them, if the outcome matches.
    // Only the ends of a type may also join ordinary inputs.
    for (at, special, result) in mixed {
        let matching = |key: &Key, group: &Group| {
            let gives = |&row: &usize| outcome(&method.rows[row].result) == result;
            key.2 == result || group.varies && group.rows.iter().any(gives)
        };
        let theirs = |key: &Key| {
            special
                .iter()
                .any(|(p, c)| key.0 == Some(*p) && key.1 == *c)
        };
        let ends = special
            .iter()
            .all(|(_, c)| matches!(c, Class::Lowest | Class::Highest));
        let found = groups
            .iter()
            .filter(|(key, group)| {
                let joins = theirs(key) || ends && key.1 == Class::Ordinary;
                joins && matching(key, group)
            })
            .map(|(key, _)| key.clone())
            .min_by_key(|key| (!theirs(key), key.clone()));
        let key = found.unwrap_or((None, Class::Combined, result));
        add(&mut groups, key, at, true);
    }
    collapse(&mut groups, method);
    groups
}

/// A number in the code that separates a group from another on the same side.
struct Limit {
    param: usize,
    at: i64,
    label: String,
}

/// For each group, the first number in the code at which its outcome stops.
fn boundaries(
    method: &Method,
    groups: &BTreeMap<Key, Group>,
    hints: &Hints,
) -> BTreeMap<Key, Limit> {
    let others = |row: &Row, param: usize| {
        let mut input = row.input.clone();
        input[param] = Value::Null;
        Value::Array(input).to_string()
    };
    let compared = |key: &Key, group: &Group| {
        !group.varies && matches!(key.1, Class::Ordinary | Class::Negative)
    };
    let mut found: BTreeMap<Key, (usize, u8, Limit)> = BTreeMap::new();
    for (param, spec) in method.types.iter().enumerate() {
        let limits = limits(spec, hints);
        let mut order = BTreeMap::new();
        for (place, (at, text)) in limits.iter().enumerate() {
            order.entry(*at).or_insert((place, text));
        }
        // Which groups hold a value, for the same other inputs.
        let mut held: BTreeMap<(Class, String, i64), BTreeSet<&Key>> = BTreeMap::new();
        let mine = |key: &Key| key.0.is_none_or(|p| p == param);
        for (key, group) in groups.iter().filter(|(k, g)| mine(k) && compared(k, g)) {
            for &at in &group.rows {
                let row = &method.rows[at];
                if let Some(value) = measure(spec, &row.input[param]) {
                    let place = (key.1, others(row, param), value);
                    held.entry(place).or_default().insert(key);
                }
            }
        }
        for ((class, rest, value), here) in &held {
            for (step, near) in [(1, value.checked_add(1)), (-1, value.checked_sub(1))] {
                let Some(near) = near else { continue };
                let Some(there) = held.get(&(*class, rest.clone(), near)) else {
                    continue;
                };
                // The value is a number in the code, or its neighbor is.
                for (limit, side) in [(*value, 0), (near, step)] {
                    let Some(&(place, text)) = order.get(&limit) else {
                        continue;
                    };
                    let length = matches!(
                        spec.as_str(),
                        "java.lang.String" | "byte[]" | "java.nio.ByteBuffer"
                    );
                    let word = match (side, length) {
                        (0, false) => "limit",
                        (0, true) => "length",
                        (1, false) => "below",
                        (1, true) => "shorter-than",
                        (_, false) => "above",
                        (_, true) => "longer-than",
                    };
                    for key in here.iter().filter(|key| !there.contains(*key)) {
                        let rank = u8::from(side != 0);
                        let better = found
                            .get(*key)
                            .is_none_or(|best| (place, rank) < (best.0, best.1));
                        if better {
                            let limit = Limit {
                                param,
                                at: limit,
                                label: format!("{word}:{text}"),
                            };
                            found.insert((*key).clone(), (place, rank, limit));
                        }
                    }
                }
            }
        }
    }
    found.into_iter().map(|(k, v)| (k, v.2)).collect()
}

/// A returned text is cut when long. Everything else is shown as it is.
fn shown(result: &Value) -> Value {
    let mut shown = result.clone();
    let text = result["value"].as_str().unwrap_or_default();
    let length = text.chars().count();
    if length > TEXT {
        shown["value"] = json!(text.chars().take(TEXT).collect::<String>());
        shown["cut"] = json!(true);
        shown["length"] = json!(length);
        if let Some(units) = result["utf16"].as_str() {
            shown["utf16"] = json!(&units[..units.len().min(TEXT * 4)]);
        }
    }
    shown
}

struct Question {
    rank: u8,
    value: Value,
    /// Where each of its observations sits in the method's rows.
    rows: Vec<usize>,
}

fn questions(key: &str, method: &Method, hints: &Hints) -> Vec<Question> {
    let groups = groups(method);
    let boundaries = boundaries(method, &groups, hints);
    let numbers = method
        .types
        .iter()
        .map(|spec| limits(spec, hints).into_iter().map(|l| l.0).collect())
        .collect::<Vec<BTreeSet<i64>>>();
    // How close a row is to a number in the code.
    let near = |row: &Row| {
        method.types.iter().enumerate().any(|(i, spec)| {
            measure(spec, &row.input[i]).is_some_and(|v| {
                let around = [v.checked_sub(1), Some(v), v.checked_add(1)];
                around.iter().flatten().any(|n| numbers[i].contains(n))
            })
        })
    };
    let extreme = |row: &Row| {
        let mut values = method.types.iter().zip(&row.input);
        values.any(|(s, v)| matches!(class(s, v), Class::Lowest | Class::Highest))
    };
    let magnitude = |row: &Row| {
        let values = method.types.iter().zip(&row.input);
        values
            .filter_map(|(spec, value)| measure(spec, value))
            .fold(0u64, |sum, v| sum.saturating_add(v.unsigned_abs()))
    };
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut questions = Vec::new();
    for (group_key, group) in &groups {
        let (param, class, _) = group_key;
        let limit = boundaries.get(group_key);
        let param = limit.map(|l| l.param).or(*param);
        let label = match limit {
            Some(limit) if *class == Class::Negative => format!("negative:{}", limit.label),
            Some(limit) => limit.label.clone(),
            None => class.name().to_owned(),
        };
        let place = param.map_or_else(|| "*".to_owned(), |p| p.to_string());
        let mut id = format!("{key}#{place}:{label}");
        let count = seen.entry(id.clone()).or_default();
        *count += 1;
        if *count > 1 {
            id = format!("{id}:{count}");
        }
        let mut rows = group.rows.clone();
        rows.sort_by_cached_key(|&at| {
            let row = &method.rows[at];
            let distance = limit.and_then(|l| {
                let value = measure(&method.types[l.param], &row.input[l.param])?;
                Some(value.abs_diff(l.at))
            });
            (
                distance.unwrap_or(u64::MAX),
                !near(row),
                !extreme(row),
                magnitude(row),
                Value::from(row.input.clone()).to_string(),
            )
        });
        // A varying question shows different outcomes before repeating one.
        if group.varies {
            let mut outcomes = BTreeSet::new();
            rows.sort_by_cached_key(|&at| !outcomes.insert(outcome(&method.rows[at].result)));
        }
        let examples = rows
            .iter()
            .take(EXAMPLES)
            .map(|&at| {
                let row = &method.rows[at];
                json!({"input":row.input,"observed":shown(&row.result)})
            })
            .collect::<Vec<_>>();
        // Inputs that joined from elsewhere, or sit next to a number in the code.
        let merged = rows
            .iter()
            .filter(|&&at| {
                group.merged.contains(&at) || *class == Class::Ordinary && near(&method.rows[at])
            })
            .map(|&at| Value::from(method.rows[at].input.clone()))
            .collect::<Vec<_>>();
        let first = &method.rows[group.rows[0]].result;
        let rank = if threw(first) {
            0
        } else if limit.is_some() {
            1
        } else {
            2
        };
        let mut value = json!({"id":id,"method":key,"module":method.module,"parameter":param,
            "class":label,"examples":examples,"merged":merged,"observations":group.rows.len(),
            "state":"open"});
        if group.varies {
            value["varies"] = json!(true);
        } else {
            value["observed"] = shown(first);
        }
        if method.constructor_parameters > 0 {
            value["constructor_parameters"] = json!(method.constructor_parameters);
        }
        let rows = group.rows.clone();
        questions.push(Question { rank, value, rows });
    }
    questions.sort_by_cached_key(|q| (q.rank, q.value["id"].as_str().map(str::to_owned)));
    questions
}

/// What could not be observed, with why.
fn not_checked(explored: &Value) -> Vec<Value> {
    let list = |field: &str| explored[field].as_array().cloned().unwrap_or_default();
    let mut all = Vec::new();
    for entry in list("failures").into_iter().chain(list("not_run")) {
        all.push(json!({"method":entry["method"],"reasons":[entry["reason"]]}));
    }
    for entry in list("skipped") {
        all.push(
            json!({"method":entry["member"],"module":entry["module"],"reasons":entry["reasons"]}),
        );
    }
    for module in list("uncompiled") {
        all.push(json!({"module":module,"reasons":["not_compiled"]}));
    }
    all
}

/// Why each method that could not be observed was not.
fn not_run(not_checked: &[Value]) -> BTreeMap<String, String> {
    let mut why = BTreeMap::new();
    for entry in not_checked {
        let reasons = entry["reasons"].as_array().into_iter().flatten();
        let reasons = reasons.map(|r| r.as_str().map_or_else(|| r.to_string(), str::to_owned));
        if let Some(method) = entry["method"].as_str() {
            why.insert(method.to_owned(), reasons.collect::<Vec<_>>().join(", "));
        }
    }
    why
}

/// What each method of the project at `repo` did, to run a decision against it.
pub(crate) fn observed(repo: &str) -> Result<(BTreeMap<String, Seen>, BTreeMap<String, String>)> {
    let asking = asking(explore::explored(&[repo.to_owned()], USAGE)?, false);
    let why = not_run(&not_checked(&asking.report));
    Ok((asking.seen, why))
}

/// The questions over one exploration, and what an answer to each has to match.
struct Asking {
    root: String,
    report: Value,
    questions: Vec<Value>,
    asked: BTreeMap<String, Asked>,
    /// What each method did, for running the saved decisions again.
    seen: BTreeMap<String, Seen>,
    observations: usize,
    /// Set when only a branch is asked about.
    change: Option<branch::Change>,
    /// The compiled current version, for scenarios.
    project: scenario::Project,
}

/// What each method did, for running decisions again. Results seen twice are kept once.
fn seen(methods: &BTreeMap<String, Method>, seen: &mut BTreeMap<String, Seen>) {
    for (key, method) in methods {
        let found = seen.entry(key.clone()).or_insert_with(|| Seen {
            types: method.types.clone(),
            results: BTreeMap::new(),
            failed: BTreeMap::new(),
        });
        for row in &method.rows {
            if let Some(input) = decisions::input_key(&method.types, &row.input) {
                let results = found.results.entry(input).or_default();
                if !results.contains(&row.result) {
                    results.push(row.result.clone());
                }
            }
        }
    }
}

/// What an answer to a question about these rows of a method has to match.
fn matching(key: &str, method: &Method, rows: &[usize]) -> Asked {
    Asked {
        method: key.to_owned(),
        types: method.types.clone(),
        constructor_parameters: method.constructor_parameters,
        inputs: rows
            .iter()
            .filter_map(|&at| decisions::input_key(&method.types, &method.rows[at].input))
            .collect(),
    }
}

/// With `scenarios`, also makes earlier calls up and asks about what only they reach.
fn asking(explored: explore::Explored, scenarios: bool) -> Asking {
    let explore::Explored {
        root,
        mut report,
        records,
        hints,
        project,
        ..
    } = explored;
    let methods = methods(&records);
    let mut asked = BTreeMap::new();
    let mut questions = Vec::new();
    for (key, method) in &methods {
        for question in self::questions(key, method, &hints) {
            let id = question.value["id"].as_str().unwrap_or_default().to_owned();
            asked.insert(id, matching(key, method, &question.rows));
            questions.push(question);
        }
    }
    // Exceptions first, then values next to a number in the code, then the rest.
    questions.sort_by_key(|q| q.rank);
    let mut questions = questions.into_iter().map(|q| q.value).collect::<Vec<_>>();
    if scenarios {
        let (literals, decimals) = (&hints.literals, &hints.decimals);
        let made = scenario::generate::make(&project, &records, literals, decimals, false);
        for question in made.questions {
            asked.insert(question.id, question.asked);
            questions.push(question.value);
        }
        report["scenarios"] = made.summary;
    }
    let mut results = BTreeMap::new();
    seen(&methods, &mut results);
    Asking {
        root,
        report,
        questions,
        asked,
        seen: results,
        observations: methods.values().map(|m| m.rows.len()).sum(),
        change: None,
        project,
    }
}

/// Names the sources and the saved decisions, so an answer to an older report is refused.
fn snapshot(root: &str, explored: &Value, saved: &decisions::Decisions) -> Result<String> {
    let data = serde_json::to_vec(&("mnm.questions.1", &explored["snapshot"], saved))?;
    explore::hash(root, &data)
}

fn report(asking: Asking, saved: &decisions::Decisions, snapshot: String) -> Value {
    let Asking {
        report,
        questions,
        asked,
        seen,
        observations,
        change,
        ..
    } = asking;
    let mut settled = decisions::settle(questions, &asked, saved);
    let not_checked = not_checked(&report);
    decisions::recheck(&mut settled, &seen, &not_run(&not_checked));
    // Questions the branch did not raise are counted apart and decide nothing about it.
    let mut older = Vec::new();
    if let Some(change) = &change {
        let (old, raised) = std::mem::take(&mut settled.open)
            .into_iter()
            .partition(|q| q["id"].as_str().is_some_and(|id| change.older.contains(id)));
        older = old;
        settled.open = raised;
    }
    let decided = settled.by_user.len() + settled.by_source.len();
    let status = if !settled.violated.is_empty() {
        "violated"
    } else if !settled.open.is_empty() {
        "needs_answers"
    } else if !settled.unchecked.is_empty() {
        "decisions_not_checked"
    } else if let Some(change) = &change {
        change.status()
    } else if decided > 0 {
        "decisions_hold"
    } else {
        "inconclusive"
    };
    let mut out = json!({
        "status": status,
        "scope":"what calls on the current version returned or threw, sampled inputs, and what they returned, threw or changed after sampled earlier calls; a saved example without earlier calls is checked only on inputs this run observed",
        "snapshot":snapshot,
        "progress":report["progress"],
        "partial":report["partial"],
        "numeric_hints_limited":report["numeric_hints_limited"],
        "failed":report["failed"],
        "counts":{"open":settled.open.len(),"decided_by_user":settled.by_user.len(),
            "decided_by_source":settled.by_source.len(),
            "violated":settled.violated.len(),
            "decisions_not_checked":settled.unchecked.len(),"observations":observations,
            "not_checked":not_checked.len()},
        "questions":settled.open,
        "decided_by_user":settled.by_user,
        "decided_by_source":settled.by_source,
        "violated":settled.violated,
        "decisions_not_checked":settled.unchecked,
        "decisions":settled.decisions,
        "not_checked":not_checked,
    });
    if let Some(scenarios) = report.get("scenarios") {
        out["scenarios"] = scenarios.clone();
    }
    if let Some(change) = change {
        change.describe(&mut out, older);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_cut_text_does_not_carry_all_its_units() {
        let length = super::TEXT + 5;
        let result = serde_json::json!({
            "type": "java.lang.String",
            "value": "a".repeat(length),
            "utf16": "0061".repeat(length),
        });
        let shown = super::shown(&result);
        assert_eq!(shown["utf16"].as_str().unwrap().len(), super::TEXT * 4);
    }

    use super::*;

    fn hints(literals: &[i64]) -> Hints {
        Hints {
            ints: Vec::new(),
            longs: Vec::new(),
            literals: literals.to_vec(),
            decimals: Vec::new(),
            limited: false,
        }
    }

    fn record(parameters: &str, rows: &[(Value, &str, &str)]) -> Value {
        let observations = rows
            .iter()
            .map(|(input, kind, value)| json!({"input":input,"result":{"type":kind,"value":value}}))
            .collect::<Vec<_>>();
        json!({"module":".","class":"A","parameters":parameters,"observations":observations})
    }

    fn ask(records: &[(&str, Value)], literals: &[i64]) -> Vec<Value> {
        let records = records
            .iter()
            .map(|(key, record)| ((*key).to_owned(), record.clone()))
            .collect();
        let hints = hints(literals);
        methods(&records)
            .iter()
            .flat_map(|(key, method)| questions(key, method, &hints))
            .map(|q| q.value)
            .collect()
    }

    fn covered(questions: &[Value]) -> u64 {
        questions
            .iter()
            .map(|q| q["observations"].as_u64().unwrap())
            .sum()
    }

    fn ids(questions: &[Value]) -> Vec<&str> {
        questions
            .iter()
            .map(|q| q["id"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn many_results_ask_once_and_exceptions_stay_apart() {
        let mut rows = (1..=9)
            .map(|n| {
                (
                    json!(n),
                    "int",
                    ["1", "2", "3", "4", "5", "6", "7", "8", "9"][n - 1],
                )
            })
            .collect::<Vec<_>>();
        rows.push((json!(50), "throw", "java.lang.IllegalStateException"));
        let asked = ask(&[("A.f(int)", record("int", &rows))], &[]);
        assert_eq!(
            ids(&asked),
            ["A.f(int)#0:ordinary:2", "A.f(int)#0:ordinary"]
        );
        let varies = &asked[1];
        assert_eq!(varies["varies"], true);
        assert_eq!(varies["examples"].as_array().unwrap().len(), 3);
        assert_eq!(covered(&asked), 10);
    }

    #[test]
    fn a_boundary_that_is_greater_than_keeps_the_limit_on_its_side() {
        let rows = [
            (json!(9), "int", "0"),
            (json!(10), "int", "0"),
            (json!(11), "int", "1"),
        ];
        let asked = ask(&[("A.f(int)", record("int", &rows))], &[10]);
        assert_eq!(ids(&asked), ["A.f(int)#0:above:10", "A.f(int)#0:limit:10"]);
    }

    #[test]
    fn several_parameters_leave_nothing_over() {
        let mut rows = Vec::new();
        for x in [-1i64, 0, 1, 7, 9, 11] {
            for y in [-1i64, 0, 1, 7, 9, 11] {
                rows.push((json!([x, y]), x + y));
            }
        }
        let sums = rows.iter().map(|r| r.1.to_string()).collect::<Vec<_>>();
        let rows = rows
            .into_iter()
            .zip(&sums)
            .map(|((input, _), sum)| (input, "int", sum.as_str()))
            .collect::<Vec<_>>();
        let asked = ask(&[("A.add(int,int)", record("int,int", &rows))], &[]);
        assert_eq!(covered(&asked), 36);
        // Each parameter alone at zero or below, ordinary values, and the sums only several
        // special values give.
        assert_eq!(
            ids(&asked),
            [
                "A.add(int,int)#*:combined",
                "A.add(int,int)#*:combined:2",
                "A.add(int,int)#*:combined:3",
                "A.add(int,int)#*:ordinary",
                "A.add(int,int)#0:negative",
                "A.add(int,int)#0:zero",
                "A.add(int,int)#1:negative",
                "A.add(int,int)#1:zero",
            ]
        );
    }

    #[test]
    fn texts_that_differ_in_more_than_length_give_no_length_limit() {
        let rows = [(json!("x"), "int", "1"), (json!("yz"), "int", "2")];
        let asked = ask(
            &[("A.f(java.lang.String)", record("java.lang.String", &rows))],
            &[1],
        );
        let spec = "A.f(java.lang.String)#0:ordinary";
        assert_eq!(ids(&asked), [spec.to_owned(), format!("{spec}:2")]);

        let rows = [(json!("A"), "int", "1"), (json!("AA"), "int", "2")];
        let asked = ask(
            &[("A.f(java.lang.String)", record("java.lang.String", &rows))],
            &[1],
        );
        assert!(ids(&asked)[0].contains(":length:1"), "{:?}", ids(&asked));
    }

    #[test]
    fn saved_numbers_read_back_exactly() {
        for n in [
            99.99999999999999f64,
            100.00000000000001,
            f64::from(f32::MAX),
        ] {
            let saved = json!(n).to_string();
            let read: Value = serde_json::from_str(&saved).unwrap();
            assert_eq!(read.as_f64(), Some(n), "{saved}");
        }
    }

    #[test]
    fn a_limit_stays_with_the_parameter_of_its_question() {
        let rows = [
            (json!([-5, 9]), "int", "2"),
            (json!([-5, 10]), "int", "1"),
            (json!([5, 9]), "int", "3"),
        ];
        let asked = ask(&[("A.f(int,int)", record("int,int", &rows))], &[10]);
        let negative = ids(&asked)
            .into_iter()
            .filter(|id| id.contains("negative"))
            .collect::<Vec<_>>();
        assert_eq!(
            negative,
            ["A.f(int,int)#0:negative", "A.f(int,int)#0:negative:2"]
        );
    }

    #[test]
    fn no_result_stays_apart_from_many_values() {
        let mut rows = (1..=5)
            .map(|n| {
                (
                    json!(n),
                    "java.lang.String",
                    ["a", "b", "c", "d", "e"][n - 1],
                )
            })
            .collect::<Vec<_>>();
        rows.push((json!(50), "null", ""));
        let asked = ask(&[("A.f(int)", record("int", &rows))], &[]);
        assert!(
            asked.iter().any(|q| q["observed"]["type"] == "null"),
            "{:?}",
            ids(&asked)
        );
    }

    #[test]
    fn several_missing_values_do_not_join_ordinary_inputs() {
        let rows = [
            (json!(["a", "a"]), "boolean", "true"),
            (json!([null, null]), "boolean", "true"),
        ];
        let spec = "java.lang.String,java.lang.String";
        let asked = ask(&[("A.same(S,S)", record(spec, &rows))], &[]);
        assert_eq!(
            ids(&asked),
            ["A.same(S,S)#*:combined", "A.same(S,S)#*:ordinary"]
        );
    }

    #[test]
    fn a_long_text_is_cut_and_still_told_apart() {
        let long = "a".repeat(300);
        let longer = "a".repeat(301);
        let rows = [
            (json!(true), "java.lang.String", long.as_str()),
            (json!(false), "java.lang.String", longer.as_str()),
        ];
        let asked = ask(&[("A.f(boolean)", record("boolean", &rows))], &[]);
        assert_eq!(asked.len(), 2);
        assert_eq!(asked[0]["observed"]["cut"], true);
        assert_eq!(asked[0]["observed"]["value"].as_str().unwrap().len(), TEXT);
    }

    #[test]
    fn a_rejected_receiver_is_asked_about_the_constructor() {
        let mut method = record("int", &[(json!(5), "int", "5")]);
        method["class"] = json!("A");
        method["constructor"] = json!("int");
        method["observations"] = json!([
            {"constructor_input":-1,"input":3,
             "result":{"type":"ctor_throw","value":"java.lang.IllegalArgumentException"}},
            {"constructor_input":1,"input":3,"result":{"type":"int","value":"3"}},
        ]);
        let built = record("int", &[(json!(1), "new", "")]);
        let asked = ask(&[("A.f(int)", method), ("A.<init>(int)", built)], &[]);
        assert_eq!(
            ids(&asked),
            [
                "A.<init>(int)#0:negative",
                "A.<init>(int)#0:ordinary",
                "A.f(int)#*:ordinary"
            ]
        );
        assert_eq!(covered(&asked), 3);
    }
}

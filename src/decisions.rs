//! Answers to questions, saved as one file per decision under `.mnm/decisions/` in the checked
//! project. The files are meant to be committed. Nothing here deletes one.
use crate::{Result, explore, sandbox};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const SCHEMA: &str = "mnm.decision.1";
const FILES: usize = 1024;
const FILE_LIMIT: u64 = 64 * 1024;

/// What an answer to one question has to match.
pub struct Asked {
    pub method: String,
    /// The types of an input, the constructor's first.
    pub types: Vec<String>,
    pub constructor_parameters: usize,
    /// The observed inputs the question covers, written by [`input_key`].
    pub inputs: BTreeSet<String>,
}

/// One input in the shape that compares equal however it was written. After the constructor's
/// values, it may use what any of `earlier` calls returned.
fn canonical(
    types: &[String],
    input: &[Value],
    constructor_parameters: usize,
    earlier: usize,
) -> Result<Vec<Value>> {
    if input.len() != types.len() {
        return Err(format!("input needs {} values", types.len()).into());
    }
    types
        .iter()
        .zip(input)
        .enumerate()
        .map(|(at, (spec, value))| {
            let earlier = if at < constructor_parameters {
                0
            } else {
                earlier
            };
            if !refers_back(value, earlier) {
                return Err("an input uses a call that is not made before it".into());
            }
            if value.get("from").is_some() {
                return Ok(value.clone());
            }
            typed(spec, value).ok_or_else(|| format!("an input value is not a {spec}").into())
        })
        .collect()
}

/// Whether every value taken from an earlier call, at any depth, names one of the `earlier` calls
/// and at most a field: `{"from":0}` or `{"from":0,"field":"id"}`.
fn refers_back(value: &Value, earlier: usize) -> bool {
    match value {
        Value::Object(map) if map.contains_key("from") => {
            let call = map["from"].as_u64();
            let field = map.get("field").map(|f| f.as_str().is_some_and(identifier));
            call.is_some_and(|n| n < earlier as u64)
                && field.unwrap_or(true)
                && map.len() == 1 + usize::from(field.is_some())
        }
        Value::Object(map) => map.values().all(|v| refers_back(v, earlier)),
        Value::Array(items) => items.iter().all(|v| refers_back(v, earlier)),
        _ => true,
    }
}

/// How an example is looked up: its input, with the earlier calls when there are any.
pub fn example_key(example: &Value) -> String {
    match example.get("before") {
        Some(before) => json!({"before":before,"input":example["input"]}).to_string(),
        None => example["input"].to_string(),
    }
}

/// The earlier calls of an example, checked as far as the files alone can tell. The run finds the
/// methods and checks what they take.
fn earlier_calls(calls: &Value, constructor_parameters: usize) -> Result<Vec<Value>> {
    let calls = calls
        .as_array()
        .filter(|a| a.len() <= 32)
        .ok_or("before is a list of at most 32 calls")?;
    let named = |method: &str| {
        let (name, types) = match method.split_once('(') {
            Some((name, rest)) => (name, rest.strip_suffix(')')),
            None => (method, Some("")),
        };
        let part = |c: char| c.is_alphanumeric() || "_$.[],".contains(c);
        identifier(name) && types.is_some_and(|t| t.chars().all(part))
    };
    for (made, call) in calls.iter().enumerate() {
        let call = object(call, &["on", "method", "input"], "an earlier call")?;
        let method = call.get("method").and_then(Value::as_str);
        if !method.is_some_and(|m| m.len() <= 400 && named(m)) {
            return Err(
                "an earlier call names a method, with its types if the name is not enough".into(),
            );
        }
        let elsewhere = call.get("on").is_some_and(|on| {
            let place = on
                .as_u64()
                .is_some_and(|n| n < constructor_parameters as u64);
            let returned = on.get("from").is_some() && refers_back(on, made);
            !place && !returned
        });
        if elsewhere {
            return Err("on is the place of a constructor argument, counted from 0, or what an earlier call returned".into());
        }
        let given = |v: &Value| {
            refers_back(v, made)
                && match v {
                    Value::Object(_) if v.get("from").is_some() => true,
                    Value::Object(_) => {
                        built_class(v, 3).is_some()
                            || listed(v, 3)
                            || typed("java.nio.ByteBuffer", v).is_some()
                    }
                    Value::Array(_) => bytes(v).is_some(),
                    Value::String(text) => text.len() <= 4096,
                    _ => true,
                }
        };
        let input = call.get("input").and_then(Value::as_array);
        if !input.is_some_and(|a| a.len() <= 8 && a.iter().all(given)) {
            return Err("an earlier call needs an input list of values an answer can state".into());
        }
    }
    Ok(calls.clone())
}

/// How an observed input is looked up. Nothing for a value an answer could not give.
pub fn input_key(types: &[String], input: &[Value]) -> Option<String> {
    let input = canonical(types, input, 0, 0).ok()?;
    Some(Value::from(input).to_string())
}

/// How a scenario a question shows is looked up, when an answer can state it.
pub fn scenario_key(
    types: &[String],
    constructor_parameters: usize,
    before: &[Value],
    input: &[Value],
) -> Option<String> {
    let before = earlier_calls(&Value::from(before.to_vec()), constructor_parameters).ok()?;
    let input = canonical(types, input, constructor_parameters, before.len()).ok()?;
    Some(example_key(&json!({"before":before,"input":input})))
}

/// The types without the constants of their enums, so that a new constant changes nothing.
pub fn type_names(types: &[String]) -> String {
    let names = types
        .iter()
        .map(|t| t.split('=').next().unwrap_or_default());
    names.collect::<Vec<_>>().join(",")
}

/// Whether the decision says something about an input the question covers. A question ID alone is
/// not enough: it can move to other behavior when the code changes.
fn speaks_about(record: &Value, question: &Asked) -> bool {
    let mut examples = record["expected"].as_array().into_iter().flatten();
    record["method"] == question.method.as_str()
        && type_names(&strings(&record["parameters"])) == type_names(&question.types)
        && examples.any(|e| question.inputs.contains(&example_key(e)))
}

/// Saved decisions by their number.
pub type Decisions = BTreeMap<u64, Value>;

/// Keys are refused when unknown, so that a misspelled one is never silently lost.
fn object<'a>(value: &'a Value, keys: &[&str], what: &str) -> Result<&'a Map<String, Value>> {
    let map = value
        .as_object()
        .ok_or_else(|| format!("{what} is not an object"))?;
    match map.keys().find(|key| !keys.contains(&key.as_str())) {
        Some(key) => Err(format!("{what} has an unknown key {key:?}").into()),
        None => Ok(map),
    }
}

fn short<'a>(value: &'a Value, what: &str) -> Result<&'a str> {
    value
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 800 && !s.chars().any(char::is_control))
        .ok_or_else(|| format!("{what} must be a short line of text").into())
}

fn whole(value: &Value, min: i64, max: i64) -> Option<Value> {
    value.as_i64().filter(|n| (min..=max).contains(n))?;
    Some(value.clone())
}

fn bytes(value: &Value) -> Option<&Vec<Value>> {
    let bytes = value.as_array().filter(|a| a.len() <= 1025)?;
    let signed = |b: &Value| whole(b, i8::MIN.into(), i8::MAX.into()).is_some();
    bytes.iter().all(signed).then_some(bytes)
}

/// The values of a list or set as an answer states it. The run checks their types.
fn listed(value: &Value, depth: usize) -> bool {
    let list = value.as_object().filter(|o| o.len() == 1);
    let values = list.and_then(|o| o.get("list")).and_then(Value::as_array);
    values.is_some_and(|values| {
        let known = |v: &Value| {
            !v.is_array()
                && (!v.is_object() || v.get("from").is_some() || built_class(v, depth).is_some())
        };
        values.len() <= 64 && values.iter().all(known)
    })
}

/// The class of an object as an answer states it: the class and its constructor's arguments, which
/// may be lists and objects too, down to `depth` objects.
fn built_class(value: &Value, depth: usize) -> Option<&str> {
    let object = value.as_object().filter(|o| o.len() == 2)?;
    let arguments = object.get("arguments")?.as_array()?;
    let inner = depth.saturating_sub(1);
    let known = |a: &Value| {
        !a.is_object()
            || a.get("from").is_some()
            || listed(a, inner)
            || inner > 0 && built_class(a, inner).is_some()
    };
    let class = object.get("object")?.as_str()?;
    (arguments.len() <= 8 && arguments.iter().all(known)).then_some(class)
}

/// The value in the one shape that can be compared and run again, if it is of this type.
fn typed(spec: &str, value: &Value) -> Option<Value> {
    if value.is_null() {
        let primitive = matches!(
            spec,
            "boolean" | "byte" | "char" | "short" | "int" | "long" | "float" | "double"
        );
        return (!primitive).then_some(Value::Null);
    }
    let spec = match spec {
        "java.lang.Boolean" => "boolean",
        "java.lang.Byte" => "byte",
        "java.lang.Character" => "char",
        "java.lang.Short" => "short",
        "java.lang.Integer" => "int",
        "java.lang.Long" => "long",
        "java.lang.Float" => "float",
        "java.lang.Double" => "double",
        other => other,
    };
    match spec {
        "boolean" => value.is_boolean().then(|| value.clone()),
        "byte" => whole(value, i8::MIN.into(), i8::MAX.into()),
        "short" => whole(value, i16::MIN.into(), i16::MAX.into()),
        "int" => whole(value, i32::MIN.into(), i32::MAX.into()),
        "long" => whole(value, i64::MIN, i64::MAX),
        "char" => value
            .as_str()
            .filter(|s| s.encode_utf16().count() == 1)
            .map(Value::from),
        kind @ ("float" | "double") => match value.as_str() {
            Some("NaN" | "Infinity" | "-Infinity") => Some(value.clone()),
            Some(_) => None,
            None => {
                let n = value.as_f64()?;
                let n = if kind == "float" {
                    f64::from(n as f32)
                } else {
                    n
                };
                n.is_finite().then(|| json!(n))
            }
        },
        "java.lang.String" => value.as_str().filter(|s| s.len() <= 4096).map(Value::from),
        "java.math.BigDecimal"
        | "java.time.LocalDate"
        | "java.time.LocalDateTime"
        | "java.time.Instant"
        | "java.time.YearMonth" => value
            .as_str()
            .filter(|s| s.len() <= 100 && shows(spec, s))
            .map(Value::from),
        "byte[]" => bytes(value).map(|_| value.clone()),
        "java.nio.ByteBuffer" => {
            if bytes(value).is_some() {
                return Some(value.clone());
            }
            let buffer = value.as_object().filter(|b| b.len() == 3)?;
            let end = bytes(buffer.get("bytes")?)?.len() as u64;
            let (position, limit) = (
                buffer.get("position")?.as_u64()?,
                buffer.get("limit")?.as_u64()?,
            );
            if position > limit || limit > end {
                return None;
            }
            // The whole buffer is also written as its bytes. Both must compare equal.
            let whole = position == 0 && limit == end;
            Some(if whole { &buffer["bytes"] } else { value }.clone())
        }
        // An object is its class and what its constructor was given. The types of those are not
        // recorded, so they are compared as written.
        "java.util.List" | "java.util.Set" | "java.util.Collection" => {
            listed(value, 3).then(|| value.clone())
        }
        _ if value.is_object() => (built_class(value, 3)? == spec).then(|| value.clone()),
        // Anything else MNM can build is an enum, written as the name of a constant.
        _ => {
            let constant = value.as_str().filter(|s| s.len() <= 200 && identifier(s))?;
            // The type lists its constants after `=`.
            let listed = spec.split_once('=');
            let known = listed.is_none_or(|(_, all)| all.split('|').any(|c| c == constant));
            known.then(|| Value::from(constant))
        }
    }
}

fn identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || "_$".contains(c))
}

/// Whether a report can show this text for a result of this type, as Java writes it.
fn shows(kind: &str, value: &str) -> bool {
    fn plain<T: std::str::FromStr + ToString>(value: &str) -> bool {
        value.parse::<T>().is_ok_and(|n| n.to_string() == value)
    }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match kind {
        "null" | "void" | "new" => value.is_empty(),
        "boolean" | "java.lang.Boolean" => matches!(value, "true" | "false"),
        "byte" | "java.lang.Byte" => plain::<i8>(value),
        "short" | "java.lang.Short" => plain::<i16>(value),
        "int" | "java.lang.Integer" => plain::<i32>(value),
        "long" | "java.lang.Long" => plain::<i64>(value),
        "char" | "java.lang.Character" => value.encode_utf16().count() == 1,
        "float" | "double" | "java.lang.Float" | "java.lang.Double" => {
            let unsigned = value.strip_prefix('-').unwrap_or(value);
            let (number, exponent) = match unsigned.split_once('E') {
                Some((number, exponent)) => (number, Some(exponent)),
                None => (unsigned, None),
            };
            let decimal = number
                .split_once('.')
                .is_some_and(|(a, b)| digits(a) && digits(b));
            let power = exponent.is_none_or(|e| digits(e.strip_prefix('-').unwrap_or(e)));
            matches!(value, "NaN" | "Infinity" | "-Infinity") || (decimal && power)
        }
        "java.lang.String" => true,
        "java.math.BigDecimal" => {
            let unsigned = value.strip_prefix('-').unwrap_or(value);
            let (number, exponent) = match unsigned.split_once('E') {
                Some((number, exponent)) => (number, Some(exponent)),
                None => (unsigned, None),
            };
            let whole = match number.split_once('.') {
                Some((before, after)) => digits(before) && digits(after),
                None => digits(number),
            };
            whole && exponent.is_none_or(|e| e.strip_prefix(['+', '-']).is_some_and(digits))
        }
        // The shape Java writes, with every digit as 0. A part of a second may follow.
        "java.time.LocalDate"
        | "java.time.LocalDateTime"
        | "java.time.Instant"
        | "java.time.YearMonth" => {
            let shape: String = value
                .chars()
                .map(|c| if c.is_ascii_digit() { '0' } else { c })
                .collect();
            let fraction = |rest: &str| {
                rest.is_empty()
                    || rest
                        .strip_prefix('.')
                        .is_some_and(|f| !f.is_empty() && f.bytes().all(|b| b == b'0'))
            };
            match kind {
                "java.time.LocalDate" => shape == "0000-00-00",
                "java.time.YearMonth" => shape == "0000-00",
                "java.time.LocalDateTime" => {
                    shape == "0000-00-00T00:00"
                        || shape
                            .strip_prefix("0000-00-00T00:00:00")
                            .is_some_and(fraction)
                }
                _ => shape
                    .strip_prefix("0000-00-00T00:00:00")
                    .and_then(|rest| rest.strip_suffix('Z'))
                    .is_some_and(fraction),
            }
        }
        "enum" => value.contains('.') && value.split('.').all(identifier),
        _ => false,
    }
}

/// A class name with its package. Code in a package cannot name a class outside one, so a name
/// without a package is a mistake there.
fn thrown_by(method: &str, name: &str) -> bool {
    let member = method.split('(').next().unwrap_or_default();
    let owner = member.rsplit_once('.').map_or("", |(owner, _)| owner);
    name.split('.').all(identifier) && (name.contains('.') || !owner.contains('.'))
}

/// Whether this is a returned value as a question writes it: plain values, lists, sets,
/// optionals, and objects given by their class and fields.
fn written(value: &Value, depth: usize) -> bool {
    let Some(map) = value.as_object() else {
        return !value.is_array();
    };
    if depth == 0 {
        return false;
    }
    let inner = |v: &Value| written(v, depth - 1);
    let held = |name: &str| map.get(name).filter(|_| map.len() == 1);
    if let Some(items) = held("list").or_else(|| held("set")) {
        return items.as_array().is_some_and(|a| a.iter().all(inner));
    }
    if let Some(value) = held("optional") {
        return inner(value);
    }
    if let Some(entries) = held("map") {
        let entries = entries.as_array();
        return entries.is_some_and(|entries| {
            let pair = |e: &Value| e.as_array().is_some_and(|p| p.len() == 2);
            entries
                .iter()
                .all(|e| pair(e) && e.as_array().into_iter().flatten().all(inner))
        });
    }
    if let Some(unread) = held("unread") {
        return unread == &Value::Bool(true);
    }
    let fields = map.get("fields").and_then(Value::as_object);
    map.len() == 2
        && map.get("object").is_some_and(Value::is_string)
        && fields.is_some_and(|f| f.values().all(inner))
}

/// The changes an example expects, written as a run shows them, in one order.
fn stated_changes(items: &Value) -> Result<Vec<Value>> {
    let invalid = "changes is a list of a field with from, to or both, as a run shows them";
    let items = items.as_array().filter(|a| a.len() <= 64).ok_or(invalid)?;
    let mut found = BTreeMap::new();
    for item in items {
        let change = object(item, &["field", "from", "to"], "a change")?;
        let field = short(&item["field"], "changes.field")?;
        let values = [change.get("from"), change.get("to")];
        let fits = |v: &Value| written(v, 9) && v.to_string().len() <= 2048;
        if values == [None, None] || !values.into_iter().flatten().all(fits) {
            return Err(invalid.into());
        }
        let change = sandbox::comparable(item.clone());
        if found.insert(field.to_owned(), change).is_some() {
            return Err("a field is listed twice in changes".into());
        }
    }
    Ok(found.into_values().collect())
}

/// Examples that can be run again: each gives an input and what it returns or throws.
fn expected(
    items: &Value,
    types: &[String],
    method: &str,
    constructor_parameters: usize,
) -> Result<Vec<Value>> {
    let items = items
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 64)
        .ok_or("expected needs at least one input with what it returns or throws")?;
    let mut seen = BTreeSet::new();
    let mut checked = Vec::new();
    for item in items {
        let keys = ["before", "input", "returns", "throws", "changes"];
        let item = object(item, &keys, "an expected example")?;
        let changes = item.get("changes").map(stated_changes).transpose()?;
        let before = match item.get("before") {
            // A call on a new object can still say what it changes.
            Some(calls) if changes.is_some() && calls == &json!([]) => Vec::new(),
            Some(calls) => earlier_calls(calls, constructor_parameters)?,
            None if changes.is_some() => {
                return Err("changes are stated in an example with before".into());
            }
            None => Vec::new(),
        };
        let input = item
            .get("input")
            .and_then(Value::as_array)
            .ok_or("an expected example needs an input list")?;
        let input = canonical(types, input, constructor_parameters, before.len())?;
        let mut example = json!({"input":input});
        // An empty list of calls counts only beside the changes it is there for.
        if !before.is_empty() || changes.is_some() && item.contains_key("before") {
            example["before"] = before.into();
        }
        if let Some(changes) = changes {
            example["changes"] = changes.into();
        }
        if !seen.insert(example_key(&example)) {
            return Err("an input is listed twice".into());
        }
        let outcome = match (item.get("returns"), item.get("throws")) {
            (Some(result), None) => {
                object(result, &["type", "value", "utf16"], "returns")?;
                let kind = short(&result["type"], "returns.type")?;
                if matches!(kind, "throw" | "ctor_throw") {
                    return Err("write an exception as throws".into());
                }
                if kind == "object" {
                    let value = result
                        .get("value")
                        .filter(|v| !v.is_null() && written(v, 9) && v.to_string().len() <= 2048)
                        .filter(|_| result.get("utf16").is_none())
                        .ok_or("returns.value of an object is written as the question shows it")?;
                    let value = sandbox::comparable(value.clone());
                    example["returns"] = json!({"type":kind,"value":value});
                    checked.push(example);
                    continue;
                }
                let value = result["value"]
                    .as_str()
                    .filter(|v| v.len() <= 2048)
                    .ok_or("returns.value must be text")?;
                if !shows(kind, value) {
                    return Err(format!("{value:?} is not a result of type {kind}").into());
                }
                let mut returns = json!({"type":kind,"value":value});
                if let Some(units) = result.get("utf16") {
                    let units = units
                        .as_str()
                        .filter(|u| u.len() <= 8192 && u.len() % 4 == 0)
                        .filter(|u| u.bytes().all(|b| b.is_ascii_hexdigit()))
                        .ok_or("returns.utf16 is copied from the question")?;
                    returns["utf16"] = json!(units);
                }
                ("returns", returns)
            }
            (None, Some(thrown)) => {
                let name = short(thrown, "throws")?;
                if !thrown_by(method, name) {
                    return Err("throws is the full class name, with its package".into());
                }
                ("throws", json!(name))
            }
            _ => return Err("an example has either returns or throws".into()),
        };
        example[outcome.0] = outcome.1;
        checked.push(example);
    }
    Ok(checked)
}

fn origin(value: &Value) -> Result<Value> {
    match value["kind"].as_str() {
        Some("user") => {
            object(value, &["kind"], "a user origin")?;
        }
        Some("source") => {
            object(value, &["kind", "reference", "revision"], "a source origin")?;
            short(&value["reference"], "origin.reference")?;
            short(&value["revision"], "origin.revision")?;
        }
        _ => return Err("origin.kind is user or source".into()),
    }
    Ok(value.clone())
}

fn from_user(record: &Value) -> bool {
    record["origin"]["kind"] == "user"
}

fn strings(value: &Value) -> Vec<String> {
    let items = value.as_array().into_iter().flatten();
    items.filter_map(Value::as_str).map(str::to_owned).collect()
}

fn number(id: &str) -> Option<u64> {
    let digits = id.strip_prefix("D-")?;
    let plain = digits.len() >= 4 && digits.bytes().all(|b| b.is_ascii_digit());
    let n = digits
        .parse()
        .ok()
        .filter(|n| plain && *n < 1_000_000_000)?;
    (format!("D-{n:04}") == id).then_some(n)
}

fn replaced(decisions: &Decisions) -> BTreeSet<u64> {
    let links = decisions.values();
    links
        .filter_map(|record| number(record["replaces"].as_str()?))
        .collect()
}

/// Checks all answers against the report they were given to, and returns the decisions to save.
/// Nothing is saved unless every answer is sound.
pub fn accept(
    input: &Value,
    snapshot: &str,
    asked: &BTreeMap<String, Asked>,
    methods: &BTreeMap<String, Asked>,
    saved: &Decisions,
    date: &str,
) -> Result<Vec<(u64, Value)>> {
    object(input, &["snapshot", "answers"], "the input")?;
    if input["snapshot"] != snapshot {
        return Err("missing or stale questions snapshot; run mnm questions again".into());
    }
    let answers = input["answers"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 256)
        .ok_or("answers must list at least one answer")?;
    if saved.len() + answers.len() > FILES {
        return Err("too many decisions".into());
    }
    let first = saved.keys().next_back().map_or(1, |n| n + 1);
    let mut gone = replaced(saved);
    let mut records = Vec::new();
    for (next, answer) in (first..).zip(answers) {
        let keys = [
            "questions",
            "method",
            "rule",
            "expected",
            "origin",
            "replaces",
        ];
        object(answer, &keys, "an answer")?;
        let questions = strings(&answer["questions"]);
        let listed = answer["questions"].as_array().map_or(0, Vec::len);
        let unique = questions.iter().collect::<BTreeSet<_>>().len();
        // An answer names its questions, or a method when it speaks only about scenarios.
        let named = answer.get("method").map(Value::as_str);
        if named.is_some() != questions.is_empty() || questions.len() != listed || unique != listed
        {
            return Err("questions must list different question IDs".into());
        }
        let mut method: Option<&Asked> = match named {
            Some(name) => {
                let name = name.ok_or("method is the name of a method")?;
                let found = methods.get(name);
                Some(found.ok_or_else(|| {
                    format!("{name:?} is not a method that MNM can make earlier calls on")
                })?)
            }
            None => None,
        };
        for id in &questions {
            let found = asked
                .get(id)
                .ok_or_else(|| format!("unknown question {id:?}"))?;
            if method.is_some_and(|first| first.method != found.method) {
                return Err("one answer covers the questions of one method".into());
            }
            method = Some(found);
        }
        let method = method.ok_or("missing question")?;
        let rule = short(&answer["rule"], "rule")?;
        let examples = expected(
            &answer["expected"],
            &method.types,
            &method.method,
            method.constructor_parameters,
        )?;
        if named.is_some() && examples.iter().any(|e| e.get("before").is_none()) {
            return Err(
                "an answer that names a method needs earlier calls in every example".into(),
            );
        }
        let origin = origin(&answer["origin"])?;
        let replaces = match &answer["replaces"] {
            Value::Null => Value::Null,
            link => {
                let old = link
                    .as_str()
                    .and_then(number)
                    .and_then(|n| saved.get(&n).map(|record| (n, record)))
                    .ok_or("replaces names no saved decision")?;
                if !gone.insert(old.0) {
                    return Err("that decision is already replaced".into());
                }
                if from_user(old.1) && origin["kind"] != "user" {
                    return Err("only the user replaces what the user decided".into());
                }
                let other = old.1["method"] != method.method.as_str();
                let gone = asked.values().all(|q| old.1["method"] != q.method.as_str());
                if other && !(gone && origin["kind"] == "user") {
                    return Err("replaces is a decision about another method".into());
                }
                link.clone()
            }
        };
        let record = json!({"schema":SCHEMA,"id":format!("D-{next:04}"),"method":method.method,
            "parameters":method.types,"constructor_parameters":method.constructor_parameters,
            "questions":questions,"rule":rule,"expected":examples,"origin":origin,
            "decided_on":date,"test":null,"replaces":replaces});
        if let Some(id) = questions
            .iter()
            .find(|id| asked.get(*id).is_none_or(|q| !speaks_about(&record, q)))
        {
            return Err(format!("expected has no input from question {id:?}").into());
        }
        // Nothing is written that a later run would refuse to load.
        check(record.clone(), &format!("D-{next:04}"))?;
        records.push((next, record));
    }
    Ok(records)
}

fn folder(root: &str) -> Result<PathBuf> {
    let mnm = Path::new(root).join(".mnm");
    let folder = mnm.join("decisions");
    if mnm.is_symlink() || folder.is_symlink() {
        return Err("refusing a symlinked folder under .mnm".into());
    }
    Ok(folder)
}

/// A saved record as far as MNM relies on it. The agent may add the protecting test by hand.
fn check(mut record: Value, id: &str) -> Result<Value> {
    let keys = [
        "schema",
        "id",
        "method",
        "parameters",
        "constructor_parameters",
        "questions",
        "rule",
        "expected",
        "origin",
        "decided_on",
        "test",
        "replaces",
    ];
    object(&record, &keys, "a decision")?;
    if record["schema"] != SCHEMA || record["id"] != id {
        return Err("unknown schema or an ID that differs from the file name".into());
    }
    let method = short(&record["method"], "method")?.to_owned();
    short(&record["rule"], "rule")?;
    origin(&record["origin"])?;
    let types = strings(&record["parameters"]);
    if record["parameters"].as_array().map(Vec::len) != Some(types.len())
        || !record["questions"].is_array()
    {
        return Err("parameters or questions are missing".into());
    }
    let link = &record["replaces"];
    if !link.is_null() && link.as_str().and_then(number).is_none() {
        return Err("replaces is not a decision ID".into());
    }
    linked(&record)?;
    let built = record["constructor_parameters"]
        .as_u64()
        .unwrap_or_default();
    let built = usize::try_from(built)?;
    let examples = expected(&record["expected"], &types, &method, built)?;
    if strings(&record["questions"]).is_empty()
        && examples.iter().any(|e| e.get("before").is_none())
    {
        return Err("parameters or questions are missing".into());
    }
    record["expected"] = examples.into();
    Ok(record)
}

/// Every saved decision. A file that cannot be read stops the run, so none goes unnoticed.
pub fn load(root: &str) -> Result<Decisions> {
    let folder = folder(root)?;
    let mut decisions = Decisions::new();
    if !folder.try_exists()? {
        return Ok(decisions);
    }
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(id) = name.strip_suffix(".json") else {
            continue;
        };
        let bad = |why: String| format!(".mnm/decisions/{name}: {why}");
        let n = number(id).ok_or_else(|| bad("not named like D-0001.json".into()))?;
        // `file_type` does not follow links.
        if !entry.file_type()?.is_file() || decisions.len() >= FILES {
            return Err(bad("not a file, or too many decisions".into()).into());
        }
        let mut body = Vec::new();
        std::fs::File::open(entry.path())?
            .take(FILE_LIMIT + 1)
            .read_to_end(&mut body)?;
        if body.len() as u64 > FILE_LIMIT {
            return Err(bad("larger than 64 KB".into()).into());
        }
        let record = serde_json::from_slice(&body).map_err(|e| bad(e.to_string()))?;
        decisions.insert(n, check(record, id).map_err(|e| bad(e.to_string()))?);
    }
    for (n, record) in &decisions {
        if !record["replaces"].is_null() && !may_replace(record, *n, &decisions) {
            let why = "replaces is missing, not earlier, or not for it to replace";
            return Err(format!(".mnm/decisions/D-{n:04}.json: {why}").into());
        }
    }
    Ok(decisions)
}

/// What an answer could have replaced, as far as the files alone can tell.
fn may_replace(record: &Value, n: u64, decisions: &Decisions) -> bool {
    let target = record["replaces"].as_str().and_then(number);
    let old = target.filter(|t| *t < n).and_then(|t| decisions.get(&t));
    old.is_some_and(|old| {
        from_user(record) || (!from_user(old) && old["method"] == record["method"])
    })
}

/// Writes all the new decisions or none of them. An existing file is never overwritten.
pub fn save(root: &str, records: &[(u64, Value)]) -> Result<()> {
    let folder = folder(root)?;
    explore::create_folder(&Path::new(root).join(".mnm"))?;
    explore::create_folder(&folder)?;
    let mut written = Vec::new();
    let result = records.iter().try_for_each(|(n, record)| -> Result<()> {
        let mut body = serde_json::to_vec_pretty(record)?;
        body.push(b'\n');
        if body.len() as u64 > FILE_LIMIT {
            return Err("a decision is larger than 64 KB".into());
        }
        let mut file = tempfile::Builder::new()
            .suffix(".part")
            .tempfile_in(&folder)?;
        file.write_all(&body)?;
        let path = folder.join(format!("D-{n:04}.json"));
        file.persist_noclobber(&path)?;
        written.push(path);
        Ok(())
    });
    if result.is_err() {
        for path in written {
            std::fs::remove_file(path)?;
        }
    }
    result
}

/// Questions sorted by who settled them, and the decisions that are in force.
pub struct Settled {
    pub open: Vec<Value>,
    pub by_user: Vec<Value>,
    pub by_source: Vec<Value>,
    pub decisions: Vec<Value>,
    /// Decisions the code contradicts, set by [`recheck`].
    pub violated: Vec<Value>,
    /// Decisions that could not be run again, set by [`recheck`].
    pub unchecked: Vec<Value>,
}

/// The user outranks a source. Decisions of one rank that expect different things for the same
/// input settle nothing until one of them is replaced.
pub fn settle(
    questions: Vec<Value>,
    asked: &BTreeMap<String, Asked>,
    saved: &Decisions,
) -> Settled {
    let gone = replaced(saved);
    let active = saved
        .iter()
        .filter(|(n, _)| !gone.contains(n))
        .map(|(_, record)| record)
        .collect::<Vec<_>>();
    // What the decisions expect for each input of each method.
    let mut said: BTreeMap<(String, String, String), Vec<(usize, Value)>> = BTreeMap::new();
    for (at, record) in active.iter().enumerate() {
        let method = record["method"].as_str().unwrap_or_default();
        let types = type_names(&strings(&record["parameters"]));
        for example in record["expected"].as_array().into_iter().flatten() {
            let input = example_key(example);
            let outcome = json!([example["returns"], example["throws"]]);
            let key = (method.to_owned(), types.clone(), input);
            said.entry(key).or_default().push((at, outcome));
        }
    }
    let mut against = vec![BTreeSet::new(); active.len()];
    let mut overruled = BTreeSet::new();
    let mut disputed = BTreeSet::new();
    let mut unsettled = BTreeMap::new();
    for (input, all) in &said {
        // Sources do not dispute an input the user decided.
        let user_spoke = all.iter().any(|(at, _)| from_user(active[*at]));
        for (a, expects) in all {
            for (b, _) in all.iter().filter(|(_, other)| other != expects) {
                let (a, b) = (*a, *b);
                if !from_user(active[a]) && from_user(active[b]) {
                    overruled.insert(a);
                    against[a].insert(b);
                } else if from_user(active[a]) == from_user(active[b])
                    && (from_user(active[a]) || !user_spoke)
                {
                    disputed.insert(a);
                    against[a].insert(b);
                    let both = unsettled.entry(input).or_insert_with(BTreeSet::new);
                    both.extend([a, b]);
                }
            }
        }
    }

    let id = |at: usize| active[at]["id"].clone();
    let mut settled = Settled {
        open: Vec::new(),
        by_user: Vec::new(),
        by_source: Vec::new(),
        decisions: Vec::new(),
        violated: Vec::new(),
        unchecked: Vec::new(),
    };
    let mut attached = BTreeSet::new();
    for mut question in questions {
        let name = question["id"].as_str().unwrap_or_default().to_owned();
        let found = asked.get(&name);
        let citing = (0..active.len())
            .filter(|&at| {
                strings(&active[at]["questions"]).contains(&name)
                    && found.is_some_and(|q| speaks_about(active[at], q))
            })
            .collect::<Vec<_>>();
        attached.extend(citing.iter().copied());
        let standing = citing
            .iter()
            .copied()
            .filter(|at| !overruled.contains(at))
            .collect::<Vec<_>>();
        // A disputed input keeps every question that covers it open, whoever cites it.
        let clashes = found.into_iter().flat_map(|q| {
            let types = type_names(&q.types);
            let keys = q.inputs.iter();
            keys.map(move |input| (q.method.clone(), types.clone(), input.clone()))
        });
        let clashes = clashes
            .filter_map(|key| unsettled.get(&key))
            .flatten()
            .copied()
            .collect::<BTreeSet<_>>();
        if standing.is_empty()
            || standing.iter().any(|at| disputed.contains(at))
            || !clashes.is_empty()
        {
            let clashing = citing.iter().filter(|&&at| !against[at].is_empty());
            let mut all = clashing
                .flat_map(|&at| std::iter::once(at).chain(against[at].iter().copied()))
                .collect::<BTreeSet<_>>();
            all.extend(clashes);
            if !all.is_empty() {
                question["disagreement"] = all.into_iter().map(id).collect();
            }
            settled.open.push(question);
            continue;
        }
        question["decisions"] = standing.iter().map(|&at| id(at)).collect();
        if standing.iter().any(|&at| from_user(active[at])) {
            question["state"] = json!("decided_by_user");
            settled.by_user.push(question);
        } else {
            question["state"] = json!("decided_by_source");
            settled.by_source.push(question);
        }
    }
    for (at, record) in active.iter().enumerate() {
        let mut record = (*record).clone();
        if overruled.contains(&at) {
            record["overruled"] = json!(true);
        }
        if disputed.contains(&at) {
            record["disputed"] = json!(true);
        }
        // Kept and listed even when no question matches it any more.
        if !attached.contains(&at) && !strings(&record["questions"]).is_empty() {
            record["orphaned"] = json!(true);
        }
        settled.decisions.push(record);
    }
    settled
}

/// What one method did in the current run.
pub struct Seen {
    /// The types of an input, the constructor's first.
    pub types: Vec<String>,
    /// What each observed input gave, by [`input_key`], and each scenario by [`example_key`].
    pub results: BTreeMap<String, Vec<Value>>,
    /// Why a scenario has no result, by [`example_key`].
    pub failed: BTreeMap<String, String>,
}

/// A boxed type and its primitive are one type to a decision.
fn kind(name: &str) -> &str {
    match name {
        "java.lang.Boolean" => "boolean",
        "java.lang.Byte" => "byte",
        "java.lang.Character" => "char",
        "java.lang.Short" => "short",
        "java.lang.Integer" => "int",
        "java.lang.Long" => "long",
        "java.lang.Float" => "float",
        "java.lang.Double" => "double",
        other => other,
    }
}

fn agrees(example: &Value, result: &Value) -> bool {
    let threw = matches!(result["type"].as_str(), Some("throw" | "ctor_throw"));
    let value = result["value"].as_str().unwrap_or_default();
    let changed = example.get("changes");
    if changed.is_some_and(|changes| result["changes"] != *changes) {
        return false;
    }
    match example["throws"].as_str() {
        Some(name) => threw && value == name,
        None => {
            let returns = &example["returns"];
            let kinds = kind(returns["type"].as_str().unwrap_or_default())
                == kind(result["type"].as_str().unwrap_or_default());
            // Half a character shows as a stand-in sign, so its units are compared too.
            let same = returns["value"] == result["value"] && returns["utf16"] == result["utf16"];
            !threw && kinds && same
        }
    }
}

/// A long observed text is cut. Nothing is hidden: the length is said.
fn shown(result: &Value) -> Value {
    let text = result["value"].as_str().unwrap_or_default();
    let length = text.chars().count();
    let mut shown = result.clone();
    if length > 2048 {
        shown["value"] = json!(text.chars().take(2048).collect::<String>());
        shown["cut"] = json!(true);
        shown["length"] = json!(length);
    }
    shown
}

/// Runs one decision's examples against what the current run observed. The first is the state,
/// the second what the report shows about it.
fn judge(
    record: &Value,
    seen: &BTreeMap<String, Seen>,
    not_run: &BTreeMap<String, String>,
) -> (&'static str, Value) {
    let method = record["method"].as_str().unwrap_or_default();
    let Some(seen) = seen.get(method) else {
        let why = match not_run.get(method) {
            Some(reasons) => format!("MNM could not run the method: {reasons}"),
            None => "the method was not observed; it may be gone or renamed".to_owned(),
        };
        return ("not_checked", json!({"reason":why}));
    };
    if type_names(&strings(&record["parameters"])) != type_names(&seen.types) {
        let why = "the method now takes other parameter types";
        return ("not_checked", json!({"reason":why}));
    }
    let (mut wrong, mut missing) = (Vec::new(), Vec::new());
    let mut unreached = None;
    for example in record["expected"].as_array().into_iter().flatten() {
        let input = example_key(example);
        let Some(results) = seen.results.get(&input) else {
            unreached = unreached.or(seen.failed.get(&input));
            missing.push(example["input"].clone());
            continue;
        };
        if results.iter().any(|result| !agrees(example, result)) {
            let mut expected = json!({"returns":example["returns"],"throws":example["throws"]});
            if let Some(changes) = example.get("changes") {
                expected["changes"] = changes.clone();
            }
            let observed = results.iter().map(shown).collect::<Vec<_>>();
            wrong.push(json!({"input":example["input"],"expected":expected,"observed":observed}));
        }
    }
    if !wrong.is_empty() {
        return ("violated", json!({"examples":wrong}));
    }
    if !missing.is_empty() {
        let why = match (unreached, not_run.get(method)) {
            (Some(why), _) => format!("a scenario was not checked: {why}"),
            (None, Some(reasons)) => format!("these inputs were not checked: {reasons}"),
            (None, None) => {
                "the code no longer produced these inputs, so they were not run".to_owned()
            }
        };
        return ("not_checked", json!({"reason":why,"inputs":missing}));
    }
    ("satisfied", Value::Null)
}

/// Whether the code agrees with a decision: `satisfied`, `violated` or `not_checked`.
pub fn holds(
    record: &Value,
    seen: &BTreeMap<String, Seen>,
    not_run: &BTreeMap<String, String>,
) -> &'static str {
    judge(record, seen, not_run).0
}

/// The test a decision names, as a path under `src/test/java/` and a method name.
pub fn linked(record: &Value) -> Result<Option<(String, String)>> {
    let test = &record["test"];
    if test.is_null() {
        return Ok(None);
    }
    let test = object(test, &["path", "method"], "test")?;
    let path = test.get("path").and_then(Value::as_str).unwrap_or_default();
    let method = test
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let class = path
        .strip_prefix("src/test/java/")
        .and_then(|p| p.strip_suffix(".java"))
        .ok_or("test.path is a Java file under src/test/java/")?;
    if !class.split('/').all(identifier) || !identifier(method) {
        return Err("test.path and test.method must be plain names".into());
    }
    Ok(Some((path.to_owned(), method.to_owned())))
}

/// Sets each decision's `check`, lists the ones the code contradicts and the ones that could not
/// be run, and takes their questions out of the decided ones. Neither kind counts as decided.
pub fn recheck(
    settled: &mut Settled,
    seen: &BTreeMap<String, Seen>,
    not_run: &BTreeMap<String, String>,
) {
    let mut taken: Vec<Value> = Vec::new();
    for record in &mut settled.decisions {
        // An overruled decision does not speak for anything.
        if record["overruled"] == true {
            continue;
        }
        let (state, mut detail) = judge(record, seen, not_run);
        record["check"] = json!({"state":state});
        if state == "satisfied" {
            continue;
        }
        taken.push(record["id"].clone());
        detail["decision"] = record["id"].clone();
        detail["method"] = record["method"].clone();
        detail["rule"] = record["rule"].clone();
        detail["origin"] = record["origin"].clone();
        detail["questions"] = record["questions"].clone();
        record["check"] = detail.clone();
        record["check"]["state"] = json!(state);
        if state == "violated" {
            settled.violated.push(detail);
        } else {
            settled.unchecked.push(detail);
        }
    }
    let kept = |question: &Value| {
        let cited = question["decisions"].as_array().into_iter().flatten();
        !cited.into_iter().any(|id| taken.contains(id))
    };
    settled.by_user.retain(kept);
    settled.by_source.retain(kept);
}

/// The date in UTC, by Howard Hinnant's algorithm for days since 1970.
fn date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Months counted from March, which puts the leap day at the end of the year.
    let month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

pub fn today() -> Result<String> {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    Ok(date(i64::try_from(seconds / 86_400)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEGATIVE: &str = "A.cost(int)#0:negative";
    const LIMIT: &str = "A.cost(int)#0:limit:10";
    const OTHER: &str = "A.name(java.lang.String)#0:empty";

    fn asked() -> BTreeMap<String, Asked> {
        let ask = |method: &str, spec: &str, inputs: &[Value]| {
            let types = vec![spec.to_owned()];
            let inputs = inputs
                .iter()
                .filter_map(|v| input_key(&types, std::slice::from_ref(v)))
                .collect();
            Asked {
                method: method.to_owned(),
                types,
                constructor_parameters: 0,
                inputs,
            }
        };
        let cost = |inputs: &[Value]| ask("A.cost(int)", "int", inputs);
        BTreeMap::from([
            (NEGATIVE.to_owned(), cost(&[json!(-1), json!(10)])),
            (LIMIT.to_owned(), cost(&[json!(10)])),
            (
                OTHER.to_owned(),
                ask("A.name(java.lang.String)", "java.lang.String", &[json!("")]),
            ),
        ])
    }

    fn user() -> Value {
        json!({"kind":"user"})
    }

    fn source(reference: &str) -> Value {
        json!({"kind":"source","reference":reference,"revision":"2026-12-20"})
    }

    fn answer(question: &str, input: i64, value: i64, origin: Value) -> Value {
        json!({"questions":[question],"rule":"A rule.","origin":origin,
            "expected":[{"input":[input],"returns":{"type":"int","value":value.to_string()}}]})
    }

    fn give(saved: &mut Decisions, answers: &[Value]) -> Result<()> {
        let input = json!({"snapshot":"s","answers":answers});
        let records = accept(&input, "s", &asked(), &asked(), saved, "2026-12-22")?;
        saved.extend(records);
        Ok(())
    }

    fn settled(saved: &Decisions) -> Settled {
        let questions = [NEGATIVE, LIMIT]
            .map(|id| json!({"id":id,"state":"open"}))
            .to_vec();
        settle(questions, &asked(), saved)
    }

    fn ids(questions: &[Value]) -> Vec<&str> {
        questions.iter().filter_map(|q| q["id"].as_str()).collect()
    }

    #[test]
    fn an_answer_becomes_a_decision_of_the_user_or_a_source() {
        let mut saved = Decisions::new();
        let answers = [
            answer(NEGATIVE, -1, 500, user()),
            answer(LIMIT, 10, 0, source("SHOP-142")),
        ];
        give(&mut saved, &answers).unwrap();
        let first = &saved[&1];
        assert_eq!(first["id"], "D-0001");
        assert_eq!(first["method"], "A.cost(int)");
        assert_eq!(first["parameters"], json!(["int"]));
        assert_eq!(first["decided_on"], "2026-12-22");
        assert_eq!(first["test"], Value::Null);
        let settled = settled(&saved);
        assert!(settled.open.is_empty());
        assert_eq!(ids(&settled.by_user), [NEGATIVE]);
        assert_eq!(ids(&settled.by_source), [LIMIT]);
        assert_eq!(settled.by_source[0]["decisions"], json!(["D-0002"]));
    }

    #[test]
    fn a_bad_answer_refuses_the_whole_input() {
        let good = answer(NEGATIVE, -1, 500, user());
        let with = |key: &str, value: Value| {
            let mut bad = answer(LIMIT, 10, 0, user());
            bad[key] = value;
            bad
        };
        let bad = [
            with("questions", json!(["A.cost(int)#0:zero"])),
            with("questions", json!([LIMIT, OTHER])),
            with("questions", json!([LIMIT, LIMIT])),
            with("rule", json!("")),
            with("rule", json!("two\nlines")),
            with("expected", json!([])),
            with("expected", json!([{"input":[10]}])),
            with("expected", json!([{"input":["10"],"throws":"E"}])),
            with("expected", json!([{"input":[1_i64 << 40],"throws":"E"}])),
            with("expected", json!([{"input":[1, 2],"throws":"E"}])),
            with(
                "expected",
                json!([{"input":[1],"throws":"E"},{"input":[1],"throws":"F"}]),
            ),
            with(
                "expected",
                json!([{"input":[1],"throws":"E","returns":{"type":"int","value":"1"}}]),
            ),
            with("origin", json!({"kind":"agent"})),
            with("origin", json!({"kind":"source","reference":"SHOP-1"})),
            with("replaces", json!("D-0009")),
            with("test", json!("MyTest")),
        ];
        for answer in bad {
            let mut saved = Decisions::new();
            let refused = give(&mut saved, &[good.clone(), answer.clone()]);
            assert!(refused.is_err(), "{answer}");
            assert!(saved.is_empty());
        }
        let stale = json!({"snapshot":"old","answers":[good]});
        assert!(
            accept(
                &stale,
                "s",
                &asked(),
                &asked(),
                &Decisions::new(),
                "2026-12-22"
            )
            .is_err()
        );
    }

    #[test]
    fn inputs_are_checked_by_type() {
        for (spec, value) in [
            ("boolean", json!(true)),
            ("java.lang.Boolean", Value::Null),
            ("byte", json!(-128)),
            ("java.lang.Byte", json!(127)),
            ("short", json!(32767)),
            ("java.lang.Short", json!(1)),
            ("int", json!(5)),
            ("java.lang.Integer", json!(5)),
            ("long", json!(i64::MIN)),
            ("java.lang.Long", json!(1)),
            ("char", json!("é")),
            ("java.lang.Character", json!("a")),
            ("float", json!("NaN")),
            ("java.lang.Float", json!(0.5)),
            ("double", json!("-Infinity")),
            ("java.lang.Double", json!(-0.0)),
            ("java.lang.String", json!("")),
            ("java.lang.String", Value::Null),
            ("byte[]", json!([0, -1])),
            ("java.nio.ByteBuffer", json!([1])),
            (
                "java.nio.ByteBuffer",
                json!({"position":0,"limit":1,"bytes":[1]}),
            ),
            ("demo.Color", json!("RED")),
        ] {
            assert!(typed(spec, &value).is_some(), "{spec} {value}");
        }
        for (spec, value) in [
            ("boolean", Value::Null),
            ("byte", json!(128)),
            ("int", json!(1.5)),
            ("char", json!("ab")),
            ("double", json!("large")),
            ("float", json!(1e300)),
            ("byte[]", json!([200])),
            (
                "java.nio.ByteBuffer",
                json!({"position":2,"limit":1,"bytes":[1]}),
            ),
            ("demo.Color", json!("RED; rm")),
        ] {
            assert!(typed(spec, &value).is_none(), "{spec} {value}");
        }
        // One number however it is written.
        assert_eq!(typed("double", &json!(100)), typed("double", &json!(100.0)));
    }

    #[test]
    fn sources_that_disagree_leave_the_question_open_and_show_both() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, source("SHOP-1"))]).unwrap();
        give(&mut saved, &[answer(LIMIT, 10, 500, source("SHOP-2"))]).unwrap();
        let settled = settled(&saved);
        assert_eq!(ids(&settled.open), [NEGATIVE, LIMIT]);
        assert_eq!(settled.open[1]["disagreement"], json!(["D-0001", "D-0002"]));
        assert!(settled.decisions.iter().all(|d| d["disputed"] == true));
    }

    #[test]
    fn a_disagreement_reaches_a_question_cited_by_neither_side_alone() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(NEGATIVE, 10, 0, source("SHOP-1"))]).unwrap();
        give(&mut saved, &[answer(LIMIT, 10, 500, source("SHOP-2"))]).unwrap();
        assert_eq!(ids(&settled(&saved).open), [NEGATIVE, LIMIT]);
    }

    #[test]
    fn the_user_overrules_a_source() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(NEGATIVE, 10, 0, source("SHOP-1"))]).unwrap();
        give(&mut saved, &[answer(LIMIT, 10, 500, user())]).unwrap();
        let settled = settled(&saved);
        assert_eq!(ids(&settled.by_user), [LIMIT]);
        // The overruled source no longer answers its own question.
        assert_eq!(ids(&settled.open), [NEGATIVE]);
        assert_eq!(settled.decisions[0]["overruled"], true);
    }

    #[test]
    fn a_replacement_keeps_a_link_and_only_the_user_replaces_the_user() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, user())]).unwrap();
        let replacing = |origin| {
            let mut next = answer(LIMIT, 10, 500, origin);
            next["replaces"] = json!("D-0001");
            next
        };
        assert!(give(&mut saved, &[replacing(source("SHOP-1"))]).is_err());
        assert!(give(&mut saved, &[replacing(user()), replacing(user())]).is_err());
        give(&mut saved, &[replacing(user())]).unwrap();
        assert!(give(&mut saved, &[replacing(user())]).is_err());
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[&2]["replaces"], "D-0001");
        let settled = settled(&saved);
        assert_eq!(settled.by_user[0]["decisions"], json!(["D-0002"]));
        assert_eq!(settled.decisions.len(), 1);
    }

    fn expecting(question: &str, pairs: &[(i64, i64)], origin: Value) -> Value {
        let examples = pairs
            .iter()
            .map(|(i, v)| json!({"input":[i],"returns":{"type":"int","value":v.to_string()}}))
            .collect::<Vec<_>>();
        json!({"questions":[question],"rule":"A rule.","origin":origin,"expected":examples})
    }

    #[test]
    fn sources_overruled_on_one_input_still_dispute_the_others() {
        let mut saved = Decisions::new();
        let first = expecting(NEGATIVE, &[(-1, 1), (10, 1)], source("SHOP-1"));
        give(&mut saved, &[first]).unwrap();
        give(&mut saved, &[answer(LIMIT, 10, 2, source("SHOP-2"))]).unwrap();
        give(&mut saved, &[answer(NEGATIVE, -1, 9, user())]).unwrap();
        let settled = settled(&saved);
        // NEGATIVE covers the disputed 10 too.
        assert_eq!(ids(&settled.open), [NEGATIVE, LIMIT]);
        assert_eq!(settled.decisions[1]["disputed"], true);
    }

    #[test]
    fn a_disputed_input_keeps_every_question_that_covers_it_open() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 1, source("SHOP-1"))]).unwrap();
        give(&mut saved, &[answer(LIMIT, 10, 2, source("SHOP-2"))]).unwrap();
        // NEGATIVE also covers 10, and the user spoke about another of its inputs.
        give(&mut saved, &[answer(NEGATIVE, -1, 9, user())]).unwrap();
        let settled = settled(&saved);
        assert_eq!(ids(&settled.open), [NEGATIVE, LIMIT]);
        assert_eq!(settled.open[0]["disagreement"], json!(["D-0001", "D-0002"]));
    }

    #[test]
    fn a_decision_about_one_method_cannot_be_retired_by_another() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, user())]).unwrap();
        let mut unrelated = json!({"questions":[OTHER],"rule":"A rule.","origin":user(),
            "expected":[{"input":[""],"throws":"demo.Empty"}]});
        unrelated["replaces"] = json!("D-0001");
        assert!(give(&mut saved, &[unrelated]).is_err());
    }

    #[test]
    fn only_the_user_moves_a_decision_to_a_renamed_method() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, source("SHOP-1"))]).unwrap();
        saved.get_mut(&1).unwrap()["method"] = json!("A.price(int)");
        let moving = |origin| {
            let mut next = answer(LIMIT, 10, 0, origin);
            next["replaces"] = json!("D-0001");
            next
        };
        assert!(give(&mut saved, &[moving(source("SHOP-1"))]).is_err());
        give(&mut saved, &[moving(user())]).unwrap();
    }

    #[test]
    fn a_full_buffer_is_one_input_however_it_is_written() {
        let whole = json!({"position":0,"limit":1,"bytes":[1]});
        assert_eq!(typed("java.nio.ByteBuffer", &whole), Some(json!([1])));
    }

    #[test]
    fn a_decision_made_for_other_parameter_types_does_not_settle() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, user())]).unwrap();
        // The constructor now takes a long, and the input looks the same.
        let mut now = asked();
        now.get_mut(LIMIT).unwrap().types = vec!["long".to_owned()];
        let settled = settle(vec![json!({"id":LIMIT,"state":"open"})], &now, &saved);
        assert_eq!(ids(&settled.open), [LIMIT]);
        assert_eq!(settled.decisions[0]["orphaned"], true);
    }

    #[test]
    fn half_a_character_is_answered_only_by_its_own_units() {
        let observed = json!({"type":"char","value":"\u{fffd}","utf16":"d800"});
        let example = |returns: Value| json!({"input":["x"],"returns":returns});
        assert!(agrees(&example(observed.clone()), &observed));
        for other in [
            json!({"type":"char","value":"\u{fffd}"}),
            json!({"type":"char","value":"\u{fffd}","utf16":"d801"}),
        ] {
            assert!(!agrees(&example(other), &observed));
        }
        // The answer copied from a question keeps the units, and nothing else may stand there.
        let types = ["int".to_owned()];
        let checked = |utf16: Value| {
            let returns = json!({"type":"char","value":"\u{fffd}","utf16":utf16});
            let items = json!([{"input":[1],"returns":returns}]);
            expected(&items, &types, "A.f(int)", 0)
        };
        assert_eq!(
            checked(json!("d800")).unwrap()[0]["returns"]["utf16"],
            "d800"
        );
        assert!(checked(json!("zz")).is_err());
        assert!(checked(json!(1)).is_err());
    }

    #[test]
    fn a_returned_object_is_stated_as_the_question_shows_it() {
        let types = ["int".to_owned()];
        let checked = |value: Value| {
            let items = json!([{"input":[1],"returns":{"type":"object","value":value}}]);
            expected(&items, &types, "A.f(int)", 0)
        };
        let claim = json!({"object":"demo.Claim","fields":{"cents":5,"tags":{"list":["a"]},
            "seen":{"set":["b","a"]},"note":{"optional":null}}});
        let saved = checked(claim.clone()).unwrap();
        let observed = sandbox::comparable(claim.clone());
        let observed = json!({"type":"object","value":observed});
        assert!(agrees(&saved[0], &observed));
        let mut other = claim;
        other["fields"]["cents"] = json!(6);
        assert!(!agrees(&checked(other).unwrap()[0], &observed));
        for refused in [
            Value::Null,
            json!([1]),
            json!({"object":"demo.Claim"}),
            json!({"object":1,"fields":{}}),
            json!({"list":1}),
            json!({"list":[[1]]}),
            json!({"list":[],"set":[]}),
        ] {
            assert!(checked(refused.clone()).is_err(), "{refused}");
        }
    }

    #[test]
    fn a_scenario_names_its_method_and_is_refused_when_it_cannot_be_run() {
        let methods = BTreeMap::from([(
            "A.take(int,java.lang.String)".to_owned(),
            Asked {
                method: "A.take(int,java.lang.String)".into(),
                types: vec!["int".into(), "java.lang.String".into()],
                constructor_parameters: 1,
                inputs: BTreeSet::new(),
            },
        )]);
        let answer = |before: Value, input: Value| {
            json!({"snapshot":"s","answers":[{"method":"A.take(int,java.lang.String)",
                "rule":"r","origin":{"kind":"user"},
                "expected":[{"before":before,"input":input,"returns":{"type":"int","value":"1"}}]}]})
        };
        let give = |input: Value| {
            accept(
                &input,
                "s",
                &BTreeMap::new(),
                &methods,
                &Decisions::new(),
                "d",
            )
        };
        let call = json!({"method":"put","input":["x"]});
        let saved = give(answer(json!([call]), json!([1, {"from":0,"field":"id"}]))).unwrap();
        let record = &saved[0].1;
        assert_eq!(record["questions"], json!([]));
        assert_eq!(check(record.clone(), "D-0001").unwrap(), *record);

        for (before, input) in [
            // No earlier call, a later one, a constructor value, a field that is no name.
            (json!([]), json!([1, "x"])),
            (json!([call]), json!([1, {"from":1}])),
            (json!([call]), json!([{"from":0}, "x"])),
            (json!([call]), json!([1, {"from":0,"field":"a.b"}])),
            (
                json!([{"method":"put","input":[{"from":0}]}]),
                json!([1, "x"]),
            ),
            (json!([{"method":"put|","input":[]}]), json!([1, "x"])),
            (json!([{"method":"put(a=b)","input":[]}]), json!([1, "x"])),
            (json!([{"on":1,"method":"put","input":[]}]), json!([1, "x"])),
            (json!([{"method":"put","input":[{"a":1}]}]), json!([1, "x"])),
            (json!([{"method":"put","input":[[1000]]}]), json!([1, "x"])),
        ] {
            assert!(
                give(answer(before.clone(), input.clone())).is_err(),
                "{before} {input}"
            );
        }
    }

    #[test]
    fn a_stated_change_has_to_match_what_the_call_changed() {
        let types = vec!["int".to_owned()];
        let example = |extra: Value| {
            let mut example = json!({"input":[1],"returns":{"type":"void","value":""}});
            for (key, value) in extra.as_object().unwrap() {
                example[key] = value.clone();
            }
            expected(&json!([example]), &types, "A.put(int)", 0)
        };
        let change = json!({"field":"kept","from":{"list":[]},"to":{"list":[1]}});
        let stated = example(json!({"before":[],"changes":[change]})).unwrap();
        assert_eq!(stated[0]["before"], json!([]));
        let ran = |changes: Value| json!({"type":"void","value":"","changes":changes});
        assert!(agrees(&stated[0], &ran(json!([change]))));
        assert!(!agrees(&stated[0], &ran(json!([]))));
        // An example that states no changes says nothing about them.
        let silent = example(json!({})).unwrap();
        assert!(agrees(&silent[0], &ran(json!([change]))));

        for bad in [
            json!({"changes":[change]}),
            json!({"before":[],"changes":[{"field":"kept"}]}),
            json!({"before":[],"changes":[change, change]}),
            json!({"before":[],"changes":[{"field":"kept","was":1}]}),
        ] {
            assert!(example(bad.clone()).is_err(), "{bad}");
        }
    }

    #[test]
    fn answers_that_could_never_be_checked_are_refused() {
        let returns =
            |kind: &str, value: &str| json!({"input":[10],"returns":{"type":kind,"value":value}});
        let thrown = |name: &str| json!({"input":[10],"throws":name});
        // The same questions about a class in a package.
        let mut packaged = asked();
        packaged.get_mut(LIMIT).unwrap().method = "demo.A.cost(int)".to_owned();
        let give = |next: Value| {
            let input = json!({"snapshot":"s","answers":[next]});
            accept(
                &input,
                "s",
                &packaged,
                &packaged,
                &Decisions::new(),
                "2026-12-22",
            )
        };
        for bad in [
            returns("integer", "0"),
            returns("int", "zero"),
            returns("byte", "200"),
            returns("boolean", "yes"),
            returns("double", "much"),
            returns("char", "ab"),
            returns("null", "null"),
            returns("enum", "RED"),
            thrown("IllegalArgumentException"),
            thrown("demo.Not a class"),
        ] {
            let mut next = answer(LIMIT, 10, 0, user());
            next["expected"] = json!([bad]);
            assert!(give(next).is_err(), "{bad}");
        }
        for good in [
            returns("java.lang.Integer", "-5"),
            returns("double", "1.0E10"),
            returns("float", "NaN"),
            returns("null", ""),
            returns("void", ""),
            returns("enum", "demo.Color.RED"),
            returns("java.lang.String", ""),
            thrown("demo.Shipping$Refused"),
        ] {
            let mut next = answer(LIMIT, 10, 0, user());
            next["expected"] = json!([good]);
            give(next).unwrap();
        }
    }

    #[test]
    fn a_saved_file_cannot_retire_what_an_answer_could_not() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, user())]).unwrap();
        give(&mut saved, &[answer(LIMIT, 10, 0, source("SHOP-1"))]).unwrap();
        save(root, &saved.clone().into_iter().collect::<Vec<_>>()).unwrap();
        let folder = dir.path().join(".mnm/decisions");
        let write = |name: &str, change: &dyn Fn(&mut Value)| {
            let mut record = saved[&2].clone();
            change(&mut record);
            std::fs::write(folder.join(name), record.to_string()).unwrap();
        };
        // Itself, a missing one, the user's, and a misspelled or invented key.
        for (key, value) in [
            ("replaces", json!("D-0002")),
            ("replaces", json!("D-0007")),
            ("replaces", json!("D-0001")),
            ("replace", json!("D-0001")),
            ("disputed", json!(true)),
        ] {
            write("D-0002.json", &|record| record[key] = value.clone());
            assert!(load(root).is_err(), "{key} {value}");
        }
        write("D-0002.json", &|_| {});
        write("D-18446744073709551615.json", &|record| {
            record["id"] = json!("D-18446744073709551615");
        });
        assert!(load(root).is_err());
    }

    #[test]
    fn answers_past_the_file_limit_are_refused_before_saving() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, user())]).unwrap();
        let one = saved[&1].clone();
        saved.extend((2..=FILES as u64).map(|n| (n, one.clone())));
        assert!(give(&mut saved, &[answer(LIMIT, 10, 0, user())]).is_err());
    }

    #[test]
    fn a_decision_without_a_question_is_still_listed() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, user())]).unwrap();
        let settled = settle(Vec::new(), &asked(), &saved);
        assert_eq!(settled.decisions[0]["orphaned"], true);
    }

    #[test]
    fn a_question_is_settled_only_by_an_expected_input_it_covers() {
        let mut saved = Decisions::new();
        // The second question is listed, but nothing is expected for its input.
        let mut both = answer(NEGATIVE, -1, 500, user());
        both["questions"] = json!([NEGATIVE, LIMIT]);
        assert!(give(&mut saved, &[both]).is_err());
        assert!(saved.is_empty());

        // The ID now stands for other inputs, as `:2` can after the code changes.
        give(&mut saved, &[answer(NEGATIVE, -1, 500, user())]).unwrap();
        let mut moved = asked();
        moved.get_mut(NEGATIVE).unwrap().inputs = BTreeSet::from(["[-7]".to_owned()]);
        let settled = settle(vec![json!({"id":NEGATIVE,"state":"open"})], &moved, &saved);
        assert_eq!(ids(&settled.open), [NEGATIVE]);
        assert_eq!(settled.decisions[0]["orphaned"], true);
    }

    #[test]
    fn saved_decisions_load_again_and_are_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        assert!(load(root).unwrap().is_empty());
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, user())]).unwrap();
        let records = saved.clone().into_iter().collect::<Vec<_>>();
        save(root, &records).unwrap();
        assert_eq!(load(root).unwrap(), saved);

        // The second record collides, so the first is taken back.
        let mut again = records.clone();
        again.insert(0, (2, records[0].1.clone()));
        assert!(save(root, &again).is_err());
        let folder = dir.path().join(".mnm/decisions");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

        std::fs::write(folder.join("D-0002.json"), "{}").unwrap();
        assert!(load(root).is_err());
        std::fs::remove_file(folder.join("D-0002.json")).unwrap();
        std::fs::write(folder.join("notes.json"), "{}").unwrap();
        assert!(load(root).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_folder_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        std::fs::create_dir(dir.path().join(".mnm")).unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), dir.path().join(".mnm/decisions")).unwrap();
        assert!(load(root).is_err());
        assert!(save(root, &[(1, json!({}))]).is_err());
        assert_eq!(std::fs::read_dir(elsewhere.path()).unwrap().count(), 0);
    }

    #[test]
    fn dates_cross_leap_days() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(11_016), "2000-02-29");
        assert_eq!(date(11_017), "2000-03-01");
        assert_eq!(date(20_809), "2026-12-22");
    }

    fn seen(inputs: &[(i64, &str, &str)]) -> BTreeMap<String, Seen> {
        let types = vec!["int".to_owned()];
        let mut results: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for (input, kind, value) in inputs {
            let key = input_key(&types, &[json!(input)]).unwrap();
            results
                .entry(key)
                .or_default()
                .push(json!({"type":kind,"value":value}));
        }
        let failed = BTreeMap::new();
        BTreeMap::from([(
            "A.cost(int)".to_owned(),
            Seen {
                types,
                results,
                failed,
            },
        )])
    }

    fn rechecked(saved: &Decisions, seen: &BTreeMap<String, Seen>) -> Settled {
        let mut settled = settled(saved);
        recheck(&mut settled, seen, &BTreeMap::new());
        settled
    }

    #[test]
    fn a_decision_the_code_contradicts_is_violated_and_never_decided() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, user())]).unwrap();
        let settled = rechecked(&saved, &seen(&[(10, "int", "500")]));
        assert!(settled.by_user.is_empty() && settled.by_source.is_empty());
        assert_eq!(settled.violated.len(), 1);
        let violation = &settled.violated[0];
        assert_eq!(violation["decision"], "D-0001");
        let example = &violation["examples"][0];
        assert_eq!(example["input"], json!([10]));
        assert_eq!(example["expected"]["returns"]["value"], "0");
        assert_eq!(example["observed"][0]["value"], "500");
        assert_eq!(settled.decisions[0]["check"]["state"], "violated");
    }

    #[test]
    fn a_decision_that_holds_stays_decided() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, user())]).unwrap();
        // A boxed result is the same type as its primitive.
        let settled = rechecked(&saved, &seen(&[(10, "java.lang.Integer", "0")]));
        assert_eq!(ids(&settled.by_user), [LIMIT]);
        assert!(settled.violated.is_empty() && settled.unchecked.is_empty());
        assert_eq!(settled.decisions[0]["check"]["state"], "satisfied");
    }

    #[test]
    fn an_exception_is_compared_by_its_class() {
        let mut saved = Decisions::new();
        let mut next = answer(LIMIT, 10, 0, user());
        next["expected"] = json!([{"input":[10],"throws":"demo.Refused"}]);
        let mut packaged = asked();
        packaged.get_mut(LIMIT).unwrap().method = "demo.A.cost(int)".to_owned();
        let input = json!({"snapshot":"s","answers":[next]});
        saved.extend(accept(&input, "s", &packaged, &packaged, &saved, "2026-12-22").unwrap());
        let on = |value: &str| {
            let mut seen = seen(&[(10, "throw", value)]);
            let one = seen.remove("A.cost(int)").unwrap();
            BTreeMap::from([("demo.A.cost(int)".to_owned(), one)])
        };
        let check = |seen: &BTreeMap<String, Seen>| {
            let mut settled = settle(Vec::new(), &packaged, &saved);
            recheck(&mut settled, seen, &BTreeMap::new());
            settled.decisions[0]["check"]["state"].clone()
        };
        assert_eq!(check(&on("demo.Refused")), "satisfied");
        assert_eq!(check(&on("demo.Other")), "violated");
        // Returning where the decision expects a throw is a violation.
        let returned = seen(&[(10, "int", "0")]);
        let returned = BTreeMap::from([(
            "demo.A.cost(int)".to_owned(),
            returned.into_iter().next().unwrap().1,
        )]);
        assert_eq!(check(&returned), "violated");
    }

    #[test]
    fn a_decision_that_cannot_be_run_is_not_checked_and_not_decided() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, source("SHOP-1"))]).unwrap();
        // The method is gone.
        let gone = rechecked(&saved, &BTreeMap::new());
        assert!(gone.by_source.is_empty());
        assert_eq!(gone.unchecked.len(), 1);
        assert!(
            gone.unchecked[0]["reason"]
                .as_str()
                .unwrap()
                .contains("gone")
        );
        // The decision is still listed.
        assert_eq!(gone.decisions.len(), 1);
        assert_eq!(gone.decisions[0]["check"]["state"], "not_checked");

        // The method ran, but not on the input the decision is about.
        let moved = rechecked(&saved, &seen(&[(11, "int", "0")]));
        assert_eq!(moved.unchecked.len(), 1);
        assert_eq!(moved.unchecked[0]["inputs"], json!([[10]]));

        // MNM could not run the method at all.
        let mut settled = settled(&saved);
        let why = BTreeMap::from([("A.cost(int)".to_owned(), "constructor".to_owned())]);
        recheck(&mut settled, &BTreeMap::new(), &why);
        assert!(
            settled.unchecked[0]["reason"]
                .as_str()
                .unwrap()
                .contains("constructor")
        );
    }

    #[test]
    fn an_overruled_decision_is_not_run() {
        let mut saved = Decisions::new();
        give(&mut saved, &[answer(LIMIT, 10, 0, source("SHOP-1"))]).unwrap();
        give(&mut saved, &[answer(LIMIT, 10, 500, user())]).unwrap();
        let settled = rechecked(&saved, &seen(&[(10, "int", "500")]));
        assert!(settled.violated.is_empty());
        assert_eq!(ids(&settled.by_user), [LIMIT]);
        assert!(settled.decisions[0].get("check").is_none());
    }
}

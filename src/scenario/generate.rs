//! Makes scenarios up: a few earlier calls, then the call a question asks about, with values from
//! a small pool so that they meet. The choices look random and are the same on every run.
use super::{Project, row};
use crate::{Result, cases, check, decisions, sandbox::Observation};
use serde_json::{Value, json};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
};

/// Scenarios made for one method.
const SCENARIOS: usize = 96;
/// Of those, the ones with no earlier call, to tell what a new object already does.
const ALONE: usize = 12;
const CALLS: usize = 4;
/// Methods whose scenarios run in one container. Starting one compiles the project again.
const TOGETHER: usize = 4;
const EXAMPLES: usize = 4;
/// Methods of every object, which no scenario is about and none calls first.
const PLAIN: [&str; 3] = ["equals", "hashCode", "toString"];

/// A question about what calls after other calls do, and what an answer to it has to match.
pub(crate) struct Question {
    pub value: Value,
    pub id: String,
    pub asked: decisions::Asked,
}

pub(crate) struct Made {
    pub questions: Vec<Question>,
    /// What was tried and what was left out.
    pub summary: Value,
    pub answered: Vec<Answered>,
}

/// Every scenario of one method that reached its call, with what it did.
pub(crate) struct Answered {
    method: String,
    types: Vec<String>,
    constructor_parameters: usize,
    ran: Vec<(Value, Value)>,
}

/// What the same scenarios did differently on another version.
#[derive(Default)]
pub(crate) struct Compared {
    pub questions: Vec<Question>,
    /// The scenarios that differ, by method, as an answer looks them up.
    pub differing: BTreeMap<String, BTreeSet<String>>,
    /// Scenarios that could not be set side by side.
    pub lost: usize,
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n.max(1) as u64) as usize
    }
}

/// FNV-1a. It names things the same way on every run and computer.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// What a later call can take from what an earlier one returned.
#[derive(Clone)]
struct Given {
    field: Option<String>,
    kind: Kind,
}

#[derive(Clone, PartialEq)]
enum Kind {
    Text,
    Number,
    Object(String),
}

/// What a call goes to.
#[derive(Clone, PartialEq)]
enum On {
    /// The object asked about.
    Itself,
    /// An argument of its constructor, by place.
    Argument(usize),
    /// An object of this class that an earlier call returned.
    Returned(String),
}

/// A method that can be called before the one asked about.
struct Callee<'a> {
    on: On,
    name: String,
    params: Vec<&'a str>,
    gives: Vec<Given>,
}

/// What an earlier call of this method has returned, as far as a call on a new object showed.
fn gives(record: Option<&Value>) -> Vec<Given> {
    let observations = record.and_then(|r| r["observations"].as_array());
    for observation in observations.into_iter().flatten() {
        let result = &observation["result"];
        let mut found = Vec::new();
        let mut give = |field: Option<&str>, kind| {
            let field = field.map(str::to_owned);
            found.push(Given { field, kind });
        };
        match result["type"].as_str() {
            Some("java.lang.String") => give(None, Kind::Text),
            Some("int" | "long" | "java.lang.Integer" | "java.lang.Long") => {
                give(None, Kind::Number)
            }
            // What `explore` keeps of an object is what it holds.
            Some("object") => {
                let mut held = &result["value"];
                if let Some(inner) = held.get("optional") {
                    held = inner;
                }
                if let Some(class) = held["object"].as_str() {
                    give(None, Kind::Object(class.to_owned()));
                }
                for (name, value) in held["fields"].as_object().into_iter().flatten() {
                    if value.is_string() {
                        give(Some(name), Kind::Text);
                    } else if value.is_i64() {
                        give(Some(name), Kind::Number);
                    }
                }
            }
            _ => {}
        }
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

/// The class a parameter spec builds, when it builds an object.
fn built(spec: &str) -> Option<(&str, &str)> {
    let list = spec.find('<');
    let open = spec.find('(')?;
    if list.is_some_and(|at| at < open) {
        return None;
    }
    Some((&spec[..open], spec[open + 1..].strip_suffix(')')?))
}

struct Maker<'a> {
    rng: Rng,
    literals: &'a [i64],
    decimals: &'a [f64],
    names: &'a [String],
}

impl Maker<'_> {
    /// One value for a parameter, sometimes one that an earlier call returned.
    fn value(&mut self, spec: &str, earlier: &[(usize, Given)]) -> Result<Value> {
        let kind = match built(spec) {
            Some((class, _)) => Some(Kind::Object(class.to_owned())),
            None => match cases::unboxed(spec).unwrap_or(spec) {
                "java.lang.String" => Some(Kind::Text),
                "int" | "long" => Some(Kind::Number),
                _ => None,
            },
        };
        let fitting = earlier
            .iter()
            .filter(|(_, given)| Some(&given.kind) == kind.as_ref())
            .collect::<Vec<_>>();
        // An object made before is nearly always the one meant.
        let often = if matches!(kind, Some(Kind::Object(_))) {
            3
        } else {
            2
        };
        if !fitting.is_empty() && self.rng.below(4) < often {
            let (call, given) = fitting[self.rng.below(fitting.len())];
            return Ok(match &given.field {
                Some(field) => json!({"from":call,"field":field}),
                None => json!({"from":call}),
            });
        }
        if let Some((class, inner)) = built(spec) {
            let types = cases::constructor_types(inner).ok_or("unsupported parameter")?;
            // A new object may hold one made before, not a text or number of another kind.
            let objects = earlier
                .iter()
                .filter(|(_, given)| matches!(given.kind, Kind::Object(_)))
                .cloned()
                .collect::<Vec<_>>();
            let arguments = types
                .into_iter()
                .map(|t| self.value(t, &objects))
                .collect::<Result<Vec<_>>>()?;
            return Ok(json!({"object":class,"arguments":arguments}));
        }
        if let Some(element) = spec.strip_suffix('>').and_then(|s| s.split_once('<')) {
            let values = (0..self.rng.below(3))
                .map(|_| self.value(element.1, earlier))
                .collect::<Result<Vec<_>>>()?;
            return Ok(json!({"list":values}));
        }
        // Now and then a text is a name from the code. Mostly it stays one of two, so that two
        // calls can mean the same thing.
        if spec == "java.lang.String" && !self.names.is_empty() && self.rng.below(4) == 0 {
            let at = self.rng.below(self.names.len());
            return Ok(self.names[at].as_str().into());
        }
        let values = match spec.split_once('=') {
            // Every constant of an enum.
            Some((_, names)) => names
                .split('|')
                .filter(|n| !n.is_empty())
                .map(Value::from)
                .collect(),
            None => cases::pool(spec, self.literals, self.decimals)?,
        };
        let at = self.rng.below(values.len());
        values
            .into_iter()
            .nth(at)
            .ok_or_else(|| "a parameter has no value".into())
    }

    fn scenario(
        &mut self,
        callees: &[Callee],
        params: &[&str],
        made_of: &[&str],
        calls: usize,
    ) -> Result<Value> {
        let object = made_of
            .iter()
            .map(|spec| self.value(spec, &[]))
            .collect::<Result<Vec<_>>>()?;
        let mut before = Vec::new();
        let mut earlier = Vec::new();
        for made in 0..calls {
            // The calls made so far that returned an object of a class.
            let returned = |class: &str| {
                let fits = |(_, given): &&(usize, Given)| {
                    given.field.is_none() && matches!(&given.kind, Kind::Object(of) if of == class)
                };
                let made = earlier.iter().filter(fits).map(|(call, _)| *call);
                made.collect::<Vec<usize>>()
            };
            let possible = callees
                .iter()
                .filter(|c| match &c.on {
                    On::Returned(class) => !returned(class).is_empty(),
                    _ => true,
                })
                .collect::<Vec<_>>();
            if possible.is_empty() {
                return Err("no method can be called first".into());
            }
            let callee = possible[self.rng.below(possible.len())];
            let on = match &callee.on {
                On::Itself => None,
                On::Argument(at) => Some(json!(at)),
                On::Returned(class) => {
                    let of = returned(class);
                    Some(json!({"from":of[self.rng.below(of.len())]}))
                }
            };
            let input = callee
                .params
                .iter()
                .map(|spec| self.value(spec, &earlier))
                .collect::<Result<Vec<_>>>()?;
            let mut call = json!({"method":callee.name,"input":input});
            if let Some(on) = on {
                call["on"] = on;
            }
            before.push(call);
            earlier.extend(callee.gives.iter().map(|g| (made, g.clone())));
        }
        let mut input = object;
        for spec in params {
            input.push(self.value(spec, &earlier)?);
        }
        Ok(json!({"before":before,"input":input}))
    }
}

/// The public methods a scenario can call first: those of the object, those of the objects its
/// constructor was given, and those of the objects that these return.
fn callees<'a>(
    listed: &'a BTreeMap<String, check::Listed>,
    of: &check::Listed,
    records: &BTreeMap<String, Value>,
) -> Vec<Callee<'a>> {
    let (module, class) = of.class();
    // The object, and what its constructor was given.
    let mut classes = vec![(On::Itself, class.to_owned())];
    for (at, spec) in of.specs().1.into_iter().enumerate() {
        if let Some((class, _)) = built(spec) {
            classes.push((On::Argument(at), class.to_owned()));
        }
    }
    let methods_of = |on: &On, class: &str| {
        let methods = listed
            .iter()
            .filter(|(_, l)| l.takes_earlier_calls() && l.class() == (module, class))
            .filter(|(_, l)| !PLAIN.contains(&l.method()))
            .collect::<Vec<_>>();
        let callee = |(key, method): &(&String, &'a check::Listed)| {
            let shared = methods
                .iter()
                .filter(|(_, l)| l.method() == method.method());
            let name = if shared.count() > 1 {
                let (types, constructed) = method.input_types();
                format!("{}({})", method.method(), types[constructed..].join(","))
            } else {
                method.method().to_owned()
            };
            Callee {
                on: on.clone(),
                name,
                params: method.specs().0,
                gives: gives(records.get(*key)),
            }
        };
        methods.iter().map(callee).collect::<Vec<_>>()
    };
    let mut found = classes
        .iter()
        .flat_map(|(on, class)| methods_of(on, class))
        .collect::<Vec<_>>();
    // What those return is looked at once, not what their own methods return.
    let mut returned = Vec::new();
    for given in found.iter().flat_map(|c| &c.gives) {
        if let (None, Kind::Object(class)) = (&given.field, &given.kind)
            && !returned.contains(class)
        {
            returned.push(class.clone());
        }
    }
    for class in returned {
        found.extend(methods_of(&On::Returned(class.clone()), &class));
    }
    found
}

/// Every value of the input that names an earlier call.
fn referred(value: &Value, found: &mut BTreeSet<u64>) {
    match value {
        Value::Object(map) => match map.get("from").and_then(Value::as_u64) {
            Some(call) => {
                found.insert(call);
            }
            None => map.values().for_each(|v| referred(v, found)),
        },
        Value::Array(items) => items.iter().for_each(|v| referred(v, found)),
        _ => {}
    }
}

fn renumber(value: &mut Value, now: &BTreeMap<u64, u64>) {
    match value {
        Value::Object(map) => match map.get("from").and_then(Value::as_u64) {
            Some(call) => {
                map.insert(
                    "from".into(),
                    now.get(&call).copied().unwrap_or(call).into(),
                );
            }
            None => map.values_mut().for_each(|v| renumber(v, now)),
        },
        Value::Array(items) => items.iter_mut().for_each(|v| renumber(v, now)),
        _ => {}
    }
}

/// The scenario without the earlier calls that changed nothing and gave nothing that is used.
fn shortened(scenario: &Value, idle: &[u64]) -> Option<Value> {
    let calls = scenario["before"].as_array()?;
    let mut used = BTreeSet::new();
    referred(&scenario["input"], &mut used);
    for call in calls {
        referred(&call["input"], &mut used);
        referred(&call["on"], &mut used);
    }
    let dropped = idle
        .iter()
        .filter(|n| !used.contains(n))
        .collect::<BTreeSet<_>>();
    if dropped.is_empty() {
        return None;
    }
    let mut now = BTreeMap::new();
    let mut kept = Vec::new();
    for (at, call) in calls.iter().enumerate() {
        if !dropped.contains(&(at as u64)) {
            now.insert(at as u64, kept.len() as u64);
            kept.push(call.clone());
        }
    }
    let mut short = json!({"before":kept,"input":scenario["input"]});
    renumber(&mut short, &now);
    Some(short)
}

fn sign(number: f64) -> &'static str {
    if number < 0.0 {
        "negative"
    } else if number == 0.0 {
        "zero"
    } else {
        "positive"
    }
}

/// Whether a text reads as an enum constant.
fn constant(text: &str) -> bool {
    text.bytes().any(|b| b.is_ascii_uppercase())
        && text
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// A written value as far as it tells outcomes apart: constants and flags as they are, and of
/// numbers, texts and collections only their kind.
fn gist(value: &Value) -> Value {
    match value {
        Value::Number(n) => sign(n.as_f64().unwrap_or_default()).into(),
        Value::String(s) if constant(s) => value.clone(),
        Value::String(_) => "text".into(),
        Value::Array(items) => items.iter().map(gist).collect(),
        Value::Object(map) => {
            if let Some(items) = map.get("list").or_else(|| map.get("set")) {
                let empty = items.as_array().is_none_or(Vec::is_empty);
                return if empty { "empty" } else { "some" }.into();
            }
            if let Some(entries) = map.get("map") {
                let empty = entries.as_array().is_none_or(Vec::is_empty);
                return if empty { "empty" } else { "some" }.into();
            }
            if let Some(held) = map.get("optional") {
                return if held.is_null() {
                    "empty".into()
                } else {
                    gist(held)
                };
            }
            match map.get("fields").and_then(Value::as_object) {
                Some(fields) => {
                    let fields = fields.iter().map(|(k, v)| (k.clone(), gist(v)));
                    Value::Object(fields.collect())
                }
                None => value.clone(),
            }
        }
        other => other.clone(),
    }
}

/// A result as an answer states it: what it returns or throws.
fn stated(result: &Value) -> Option<Value> {
    let value = match result["type"].as_str()? {
        "setup_failed" | "ctor_throw" | "input_throw" => return None,
        "throw" => return Some(json!({"throws":result["value"]})),
        "object" => {
            let held = result.get("holds")?;
            (held.to_string().len() <= 2048).then(|| json!({"type":"object","value":held}))?
        }
        _ => {
            let mut shown = json!({"type":result["type"],"value":result["value"]});
            if let Some(units) = result.get("utf16") {
                shown["utf16"] = units.clone();
            }
            (shown.to_string().len() <= 2048).then_some(shown)?
        }
    };
    Some(json!({"returns":value}))
}

/// What one question is about: how the call ends, and which fields it changes and how.
fn outcome(stated: &Value, changes: &[Value]) -> String {
    let ends = match stated.get("returns") {
        None => stated.clone(),
        Some(returns) => {
            let text = returns["value"].as_str();
            let ends = match returns["type"].as_str().unwrap_or_default() {
                "object" => gist(&returns["value"]),
                "boolean" | "java.lang.Boolean" | "enum" | "null" | "void" => {
                    returns["value"].clone()
                }
                "java.lang.String" | "char" | "java.lang.Character" => {
                    if text == Some("") { "empty" } else { "text" }.into()
                }
                kind if kind.starts_with("java.time.") => "a time".into(),
                _ => sign(text.and_then(|t| t.parse().ok()).unwrap_or(1.0)).into(),
            };
            json!({"returns":ends})
        }
    };
    let changed = changes
        .iter()
        .map(|change| {
            // Which entry or place changed does not make it another kind of change.
            let mut field = String::new();
            let mut inside = 0usize;
            for c in change["field"].as_str().unwrap_or_default().chars() {
                if c == ']' {
                    inside = inside.saturating_sub(1);
                }
                if inside == 0 {
                    field.push(c);
                }
                if c == '[' {
                    inside += 1;
                }
            }
            let held = |name: &str| {
                let value = change.get(name)?;
                let items = ["list", "set", "map"].into_iter();
                items.filter_map(|k| value.get(k)?.as_array()).next()
            };
            // How many there were before is not part of the outcome, only which way it went.
            if let (Some(from), Some(to)) = (held("from"), held("to")) {
                let way = match to.len().cmp(&from.len()) {
                    Ordering::Greater => "grows",
                    Ordering::Less => "shrinks",
                    Ordering::Equal => "differs",
                };
                return json!([field, way]).to_string();
            }
            let side = |name: &str| change.get(name).map(gist);
            json!([field, side("from"), side("to")]).to_string()
        })
        .collect::<BTreeSet<_>>();
    json!([ends, changed]).to_string()
}

/// How the values of a scenario relate: the constants, flags and signs of the call, and whether
/// its texts were seen in an earlier call. Scenarios that differ here make separate examples.
fn shape(scenario: &Value) -> String {
    fn walk(value: &Value, before: &str, found: &mut Vec<String>) {
        match value {
            Value::Bool(b) => found.push(b.to_string()),
            Value::Number(n) => found.push(sign(n.as_f64().unwrap_or_default()).into()),
            Value::String(s) if constant(s) => found.push(s.clone()),
            Value::String(_) => {
                let seen = before.contains(&value.to_string());
                found.push(if seen { "seen" } else { "new" }.into());
            }
            Value::Array(items) => items.iter().for_each(|v| walk(v, before, found)),
            Value::Object(map) if map.contains_key("from") => found.push("returned".into()),
            Value::Object(map) => {
                let inner = map.get("arguments").or_else(|| map.get("list"));
                if let Some(inner) = inner {
                    walk(inner, before, found);
                }
            }
            Value::Null => found.push("null".into()),
        }
    }
    let mut found = Vec::new();
    walk(
        &scenario["input"],
        &scenario["before"].to_string(),
        &mut found,
    );
    found.join(",")
}

struct Ran {
    scenario: Value,
    stated: Value,
    changes: Vec<Value>,
    unread: Value,
    /// What another version did, when that differs.
    was: Value,
}

impl Ran {
    /// What an answer states, from a result. `None` when it cannot be stated.
    fn of(scenario: Value, result: &Value) -> Option<Self> {
        Some(Ran {
            scenario,
            stated: stated(result)?,
            changes: result["changes"].as_array().cloned().unwrap_or_default(),
            unread: result["unread"].clone(),
            was: Value::Null,
        })
    }

    fn calls(&self) -> usize {
        self.scenario["before"].as_array().map_or(0, Vec::len)
    }

    fn length(&self) -> (usize, usize, String) {
        let text = self.scenario.to_string();
        (self.calls(), text.len(), text)
    }
}

#[derive(Default)]
struct Left {
    made: usize,
    not_reached: usize,
    unstable: usize,
    unstated: usize,
}

/// One method and what its scenarios did.
struct Tried<'a> {
    key: &'a str,
    listed: &'a check::Listed,
    waiting: Vec<Value>,
    known: BTreeSet<String>,
    found: Vec<Ran>,
    /// Every one that reached its call, also those that were then shortened.
    answered: Vec<(Value, Value)>,
    /// Whether an earlier call changed something in any of them.
    mattered: bool,
    error: Option<String>,
}

type Results = Result<Vec<Option<Observation>>>;

/// Runs the scenarios of a few methods at a time.
fn run(project: &Project, wanted: &[(&str, &[Value])]) -> Vec<Results> {
    let path = project.dir.path().join("snapshot");
    let together = |wanted: &[(&str, &[Value])]| {
        let groups = wanted
            .iter()
            .map(|(key, scenarios)| (*key, scenarios.iter().map(row).collect()))
            .collect::<Vec<_>>();
        check::run_rows(&path, &project.listed, &groups, &project.image)
    };
    wanted
        .chunks(TOGETHER)
        .flat_map(|chunk| {
            together(chunk).unwrap_or_else(|_| {
                // One of them took the container down with it, so each gets its own.
                let alone = |one| {
                    together(one)
                        .and_then(|mut ran| ran.pop().ok_or("the scenarios were not run")?)
                };
                chunk.chunks(1).map(alone).collect()
            })
        })
        .collect()
}

impl Tried<'_> {
    /// Reads one round. In the first, a scenario with calls that changed nothing waits for the
    /// second without them.
    fn take(&mut self, results: Vec<Option<Observation>>, first: bool, left: &mut Left) {
        for (scenario, observation) in std::mem::take(&mut self.waiting).into_iter().zip(results) {
            left.made += 1;
            let Some(observation) = observation else {
                left.unstable += 1;
                continue;
            };
            let result = observation.result;
            // Neither the constructor, a value nor an earlier call threw.
            let reached = !matches!(
                result["type"].as_str(),
                Some("setup_failed" | "ctor_throw" | "input_throw")
            );
            let idle = result["idle"].as_array().into_iter().flatten();
            let idle = idle.filter_map(Value::as_u64).collect::<Vec<_>>();
            let calls = scenario["before"].as_array().map_or(0, Vec::len);
            self.mattered |= reached && calls > idle.len();
            if reached {
                self.answered.push((scenario.clone(), result.clone()));
            }
            if first
                && reached
                && let Some(short) = shortened(&scenario, &idle)
            {
                if self.known.insert(short.to_string()) {
                    self.waiting.push(short);
                }
                continue;
            }
            match Ran::of(scenario, &result) {
                Some(ran) => self.found.push(ran),
                None if result["type"] == "object" => left.unstated += 1,
                None => left.not_reached += 1,
            }
        }
    }
}

/// Runs what waits for every method, then what was shortened. What a question shows was run
/// exactly as written.
fn try_out(project: &Project, methods: &mut [Tried], left: &mut Left) {
    for first in [true, false] {
        let busy = methods
            .iter_mut()
            .filter(|m| !m.waiting.is_empty() && m.error.is_none())
            .collect::<Vec<_>>();
        let wanted = busy
            .iter()
            .map(|m| (m.key, m.waiting.as_slice()))
            .collect::<Vec<_>>();
        let results = run(project, &wanted);
        for (method, results) in busy.into_iter().zip(results) {
            match results {
                Ok(results) => method.take(results, first, left),
                Err(error) => method.error = Some(error.to_string()),
            }
        }
    }
}

/// The examples of one question, shortest first and no two alike, and how an answer finds them.
fn shown(
    types: &[String],
    constructor_parameters: usize,
    mut group: Vec<Ran>,
) -> (Vec<Value>, BTreeSet<String>) {
    group.sort_by_cached_key(Ran::length);
    let mut shapes = BTreeSet::new();
    let mut examples = Vec::new();
    let mut inputs = BTreeSet::new();
    for ran in group {
        if examples.len() == EXAMPLES || !shapes.insert(shape(&ran.scenario)) {
            continue;
        }
        let before = ran.scenario["before"].as_array().cloned();
        let input = ran.scenario["input"].as_array().cloned();
        let (before, input) = (before.unwrap_or_default(), input.unwrap_or_default());
        let looked_up = decisions::scenario_key(types, constructor_parameters, &before, &input);
        let Some(looked_up) = looked_up else {
            continue;
        };
        inputs.insert(looked_up);
        let mut example = ran.scenario;
        for (name, value) in ran.stated.as_object().into_iter().flatten() {
            example[name] = value.clone();
        }
        example["changes"] = ran.changes.into();
        if !ran.unread.is_null() {
            example["unread"] = ran.unread;
        }
        if !ran.was.is_null() {
            example["was"] = ran.was;
        }
        examples.push(example);
    }
    (examples, inputs)
}

/// The result of a scenario without what only the making of scenarios reads.
fn seen(result: &Value) -> Value {
    let mut result = result.clone();
    if let Some(map) = result.as_object_mut() {
        map.remove("idle");
    }
    result
}

/// Runs the same scenarios on another version and asks where it answered differently. So the
/// current version is what an answer states, and `was` is the other one.
pub(crate) fn compare(
    other: &Project,
    answered: &[Answered],
    comparable: &BTreeSet<String>,
) -> Compared {
    let wanted = answered
        .iter()
        .filter(|a| comparable.contains(&a.method) && !a.ran.is_empty())
        .collect::<Vec<_>>();
    let scenarios = wanted
        .iter()
        .map(|a| a.ran.iter().map(|(s, _)| s.clone()).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let groups = wanted
        .iter()
        .zip(&scenarios)
        .map(|(a, s)| (a.method.as_str(), s.as_slice()))
        .collect::<Vec<_>>();
    let mut out = Compared::default();
    for (method, results) in wanted.iter().zip(run(other, &groups)) {
        let Ok(results) = results else {
            out.lost += method.ran.len();
            continue;
        };
        let mut moved = BTreeMap::<String, Vec<Ran>>::new();
        let mut moves = BTreeMap::<String, Vec<String>>::new();
        for ((scenario, now), was) in method.ran.iter().zip(results) {
            let Some(was) = was.map(|o| seen(&o.result)) else {
                out.lost += 1;
                continue;
            };
            let now = seen(now);
            if now == was {
                continue;
            }
            let ran = Ran::of(scenario.clone(), &now);
            let (Some(mut ran), Some(old)) = (ran, Ran::of(Value::Null, &was)) else {
                out.lost += 1;
                continue;
            };
            if ran.stated == old.stated && ran.changes == old.changes {
                continue;
            }
            let group = json!([
                outcome(&ran.stated, &ran.changes),
                outcome(&old.stated, &old.changes)
            ])
            .to_string();
            if let (Some(before), Some(input)) =
                (scenario["before"].as_array(), scenario["input"].as_array())
                && let Some(key) = decisions::scenario_key(
                    &method.types,
                    method.constructor_parameters,
                    before,
                    input,
                )
            {
                let differing = out.differing.entry(method.method.clone()).or_default();
                differing.insert(key);
            }
            let mut old_side = old.stated;
            old_side["changes"] = old.changes.into();
            moves
                .entry(group.clone())
                .or_default()
                .push(json!([scenario, old_side, ran.stated, ran.changes]).to_string());
            ran.was = old_side;
            moved.entry(group).or_default().push(ran);
        }
        for (group, ran) in moved {
            let mut moves = moves.remove(&group).unwrap_or_default();
            moves.sort();
            let observations = ran.len();
            let (examples, inputs) = shown(&method.types, method.constructor_parameters, ran);
            if examples.is_empty() {
                out.lost += observations;
                continue;
            }
            let key = &method.method;
            let id = format!("{key}#calls:changed:{:016x}", hash(&moves.join("\n")));
            let value = json!({"id":id,"method":key,"class":"changed",
                "ask":"Was this change intended?","examples":examples,
                "observations":observations,"state":"open"});
            let asked = decisions::Asked {
                method: key.clone(),
                types: method.types.clone(),
                constructor_parameters: method.constructor_parameters,
                inputs,
            };
            out.questions.push(Question { value, id, asked });
        }
    }
    // A change seen after fewer calls is likelier the cause of the others.
    let calls = |q: &Question| q.value["examples"][0]["before"].as_array().map(Vec::len);
    out.questions.sort_by_key(calls);
    out
}

/// One question for each outcome that only earlier calls reach, and for each change a method that
/// returns nothing makes to a new object.
fn questions(key: &str, listed: &check::Listed, ran: Vec<Ran>) -> Vec<Question> {
    let (types, constructor_parameters) = listed.input_types();
    let mut alone = BTreeSet::new();
    let mut groups = BTreeMap::<String, Vec<Ran>>::new();
    for ran in ran {
        let outcome = outcome(&ran.stated, &ran.changes);
        if ran.calls() == 0 {
            alone.insert(outcome.clone());
            // A call on a new object is already asked about, unless it returns nothing.
            let silent = ran.stated["returns"]["type"] == "void" && !ran.changes.is_empty();
            if !silent {
                continue;
            }
        }
        groups.entry(outcome).or_default().push(ran);
    }
    let mut questions = Vec::new();
    for (outcome, group) in groups {
        if group.iter().all(|r| r.calls() > 0) && alone.contains(&outcome) {
            continue;
        }
        let observations = group.len();
        let (examples, inputs) = shown(&types, constructor_parameters, group);
        if examples.is_empty() {
            continue;
        }
        let id = format!("{key}#calls:{:016x}", hash(&outcome));
        let value = json!({"id":id,"method":key,"class":"after_calls","examples":examples,
            "observations":observations,"state":"open"});
        let asked = decisions::Asked {
            method: key.to_owned(),
            types: types.clone(),
            constructor_parameters,
            inputs,
        };
        questions.push(Question { value, id, asked });
    }
    // Ones that need fewer calls first.
    questions.sort_by_cached_key(|q| q.value["examples"][0]["before"].to_string().len());
    questions
}

/// Makes, runs and groups scenarios for every method that other calls can come before. With
/// `every`, also for the classes where no earlier call changed anything, to compare them: another
/// version may change something there.
pub(crate) fn make(
    project: &Project,
    records: &BTreeMap<String, Value>,
    hints: &check::Hints,
    every: bool,
) -> Made {
    let mut methods = Vec::new();
    for (key, listed) in &project.listed {
        if !listed.takes_earlier_calls()
            || PLAIN.contains(&listed.method())
            || !records.contains_key(key)
        {
            continue;
        }
        let callees = callees(&project.listed, listed, records);
        if callees.is_empty() {
            continue;
        }
        let (params, made_of) = listed.specs();
        let mut maker = Maker {
            rng: Rng(hash(key)),
            literals: &hints.literals,
            decimals: &hints.decimals,
            names: &hints.names,
        };
        let mut known = BTreeSet::new();
        let waiting = (0..SCENARIOS)
            .filter_map(|i| {
                let calls = if i < ALONE {
                    0
                } else {
                    1 + maker.rng.below(CALLS)
                };
                maker.scenario(&callees, &params, &made_of, calls).ok()
            })
            .filter(|s| known.insert(s.to_string()))
            .collect();
        methods.push(Tried {
            key,
            listed,
            waiting,
            known,
            found: Vec::new(),
            answered: Vec::new(),
            mattered: false,
            error: None,
        });
    }

    // One method of each class first. Where no earlier call changes anything for it, as in a
    // value class, the others are not tried.
    let mut left = Left::default();
    let mut classes = BTreeSet::new();
    let (mut tried, rest): (Vec<_>, Vec<_>) = methods
        .into_iter()
        .partition(|m| classes.insert(m.listed.class()));
    try_out(project, &mut tried, &mut left);
    let inert = tried
        .iter()
        .filter(|m| !every && m.error.is_none() && !m.mattered)
        .map(|m| m.listed.class())
        .collect::<BTreeSet<_>>();
    let (skipped, mut rest): (Vec<_>, Vec<_>) = rest
        .into_iter()
        .partition(|m| inert.contains(&m.listed.class()));
    try_out(project, &mut rest, &mut left);
    tried.append(&mut rest);
    tried.sort_by_key(|m| m.key);

    let mut all = Vec::new();
    let mut failed = Vec::new();
    let mut alone_only = skipped.iter().map(|m| m.key).collect::<Vec<_>>();
    let mut answered = Vec::new();
    for method in tried {
        if let Some(reason) = method.error {
            failed.push(json!({"method":method.key,"reason":reason}));
            continue;
        }
        if method.found.iter().all(|r| r.calls() == 0) {
            alone_only.push(method.key);
        }
        all.extend(questions(method.key, method.listed, method.found));
        let (types, constructor_parameters) = method.listed.input_types();
        answered.push(Answered {
            method: method.key.to_owned(),
            types,
            constructor_parameters,
            ran: method.answered,
        });
    }
    alone_only.sort_unstable();
    let summary = json!({
        "ran":left.made,
        "never_reached_the_call":left.not_reached,
        "answered_differently_twice":left.unstable,
        "result_cannot_be_stated":left.unstated,
        "only_asked_about_on_a_new_object":alone_only,
        "failed":failed,
    });
    Made {
        questions: all,
        summary,
        answered,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_that_changed_nothing_is_left_out_unless_its_result_is_used() {
        let call = |input: Value| json!({"method":"m","input":input});
        let scenario = json!({
            "before":[call(json!([])), call(json!([])), call(json!([{"from":1,"field":"id"}]))],
            "input":[{"from":2}],
        });
        assert_eq!(
            shortened(&scenario, &[0, 1]),
            Some(json!({
                "before":[call(json!([])), call(json!([{"from":0,"field":"id"}]))],
                "input":[{"from":1}],
            }))
        );
        assert_eq!(shortened(&scenario, &[1, 2]), None);
    }

    #[test]
    fn outcomes_differ_by_the_end_and_the_kind_of_change() {
        let returns = |kind: &str, value: &str| json!({"returns":{"type":kind,"value":value}});
        let removed = |at: u8| json!({"field":format!("all[{at}].gone"),"from":false,"to":true});
        assert_eq!(
            outcome(&returns("int", "3"), &[removed(0)]),
            outcome(&returns("int", "700"), &[removed(4)])
        );
        assert_ne!(
            outcome(&returns("int", "0"), &[]),
            outcome(&returns("int", "1"), &[])
        );
        let grown =
            |from: &[u8], to: &[u8]| json!({"field":"all","from":{"list":from},"to":{"list":to}});
        assert_eq!(
            outcome(&returns("void", ""), &[grown(&[], &[1])]),
            outcome(&returns("void", ""), &[grown(&[1], &[1, 2])])
        );
        let status = |from: &str| json!({"field":"status","from":from,"to":"CLOSED"});
        assert_ne!(
            outcome(&returns("void", ""), &[status("OPEN")]),
            outcome(&returns("void", ""), &[status("RESOLVED")])
        );
    }

    #[test]
    fn a_value_is_taken_from_an_earlier_call_or_from_the_pool() {
        let given = Given {
            field: Some("id".into()),
            kind: Kind::Text,
        };
        let mut maker = Maker {
            rng: Rng(1),
            literals: &[],
            decimals: &[],
            names: &[],
        };
        let values = (0..40)
            .map(|_| {
                maker
                    .value("java.lang.String", &[(0, given.clone())])
                    .unwrap()
            })
            .collect::<Vec<_>>();
        for expected in [json!("a"), json!("b"), json!({"from":0,"field":"id"})] {
            assert!(values.contains(&expected), "{values:?}");
        }
        let user = maker
            .value("demo.User(java.lang.String;demo.Role=MEMBER|ADMIN)", &[])
            .unwrap();
        assert_eq!(user["object"], "demo.User");
        assert!(["MEMBER", "ADMIN"].contains(&user["arguments"][1].as_str().unwrap()));
    }
}

//! Runs the scenarios that decisions name: a few earlier calls, then the call they are about.
//! Rust only writes the rows. The helper finds the methods and makes the calls.
use crate::{Result, cases, check};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub(crate) mod generate;

/// One compiled version of the project, kept so that more calls can be run on it.
pub(crate) struct Project {
    pub dir: tempfile::TempDir,
    pub listed: BTreeMap<String, check::Listed>,
    pub image: String,
}

/// What one scenario did: its result as a question shows it, or why there is none.
pub(crate) type Ran = std::result::Result<Value, String>;

/// An example as the helper reads it: each earlier call ended by `|`, then the call itself.
fn row(example: &Value) -> String {
    let values = |list: &Value| {
        let list = list.as_array().map(Vec::as_slice);
        cases::wire_row(list.unwrap_or_default())
    };
    let mut row = String::new();
    for call in example["before"].as_array().into_iter().flatten() {
        // A place among the constructor's arguments, or what an earlier call returned.
        let on = match &call["on"] {
            Value::Null => "-".to_owned(),
            Value::Object(_) => cases::wire_row(std::slice::from_ref(&call["on"])),
            place => place.to_string(),
        };
        let method = call["method"].as_str().unwrap_or_default();
        let (name, types) = match method.split_once('(') {
            Some((name, types)) => (name, types.trim_end_matches(')')),
            None => (method, "?"),
        };
        row.push_str(&format!("{on}={name}={types}={}|", values(&call["input"])));
    }
    row.push_str(&values(&example["input"]));
    row
}

/// The parts that differ between what entries held before and after a call, by where they are.
pub(crate) fn differences(before: &Map<String, Value>, after: &Map<String, Value>) -> Vec<Value> {
    let mut found = BTreeMap::new();
    for (name, value) in after {
        differ(name, before.get(name), Some(value), &mut found);
    }
    found.into_values().collect()
}

/// Looks inside two values of the same shape. Anything else is one change from the first to the
/// second. A list whose length changed is shown whole.
fn differ(
    path: &str,
    before: Option<&Value>,
    after: Option<&Value>,
    found: &mut BTreeMap<String, Value>,
) {
    if before == after {
        return;
    }
    if let (Some(a), Some(b)) = (before, after) {
        if a["object"].is_string() && a["object"] == b["object"] {
            let fields = |v: &Value| v["fields"].as_object().cloned().unwrap_or_default();
            let (a, b) = (fields(a), fields(b));
            if a.keys().eq(b.keys()) {
                for (name, value) in &a {
                    let path = format!("{path}.{name}");
                    differ(&path, Some(value), b.get(name), found);
                }
                return;
            }
        }
        if let (Some(a), Some(b)) = (a["list"].as_array(), b["list"].as_array())
            && a.len() == b.len()
        {
            for (at, (a, b)) in a.iter().zip(b).enumerate() {
                differ(&format!("{path}[{at}]"), Some(a), Some(b), found);
            }
            return;
        }
        if let (Some(a), Some(b)) = (a["map"].as_array(), b["map"].as_array()) {
            let entries = |entries: &[Value]| {
                let pairs = entries.iter();
                pairs
                    .map(|pair| (pair[0].to_string(), pair[1].clone()))
                    .collect::<BTreeMap<_, _>>()
            };
            let (a, b) = (entries(a), entries(b));
            for key in a.keys().chain(b.keys()) {
                let path = format!("{path}[{key}]");
                differ(&path, a.get(key), b.get(key), found);
            }
            return;
        }
    }
    let mut change = json!({"field":path});
    if let Some(value) = before {
        change["from"] = value.clone();
    }
    if let Some(value) = after {
        change["to"] = value.clone();
    }
    found.insert(path.to_owned(), change);
}

/// Runs each example on its method. The answers come back in the order asked.
pub(crate) fn run(project: &Project, wanted: &[(&str, &Value)]) -> Result<Vec<Ran>> {
    let mut answers = wanted
        .iter()
        .map(|_| Err("it was not run".to_owned()))
        .collect::<Vec<Ran>>();
    // One run of the helper for each method, with a row for each of its examples.
    let mut groups = BTreeMap::<&str, Vec<usize>>::new();
    for (at, (method, _)) in wanted.iter().enumerate() {
        match project.listed.get(*method) {
            Some(found) if found.takes_earlier_calls() => {
                groups.entry(method).or_default().push(at)
            }
            _ => {
                let why = "MNM makes earlier calls only before an instance method it can call";
                answers[at] = Err(why.to_owned());
            }
        }
    }
    if groups.is_empty() {
        return Ok(answers);
    }
    let rows = groups
        .iter()
        .map(|(method, places)| {
            let rows = places.iter().map(|&at| row(wanted[at].1));
            (*method, rows.collect::<Vec<_>>())
        })
        .collect::<Vec<_>>();
    let path = project.dir.path().join("snapshot");
    // A run that fails as a whole leaves every scenario unchecked, and says why.
    let ran = check::run_rows(&path, &project.listed, &rows, &project.image);
    let ran = ran.unwrap_or_else(|error| {
        let why = |_| Err(error.to_string().into());
        groups.values().map(why).collect()
    });
    for (places, ran) in groups.values().zip(ran) {
        match ran {
            Ok(seen) => {
                for (&at, seen) in places.iter().zip(seen) {
                    answers[at] = match seen {
                        Some(seen) => shown(seen.result),
                        None => Err("it answered differently when run again".to_owned()),
                    };
                }
            }
            Err(error) => {
                for &at in places {
                    answers[at] = Err(error.to_string());
                }
            }
        }
    }
    Ok(answers)
}

/// The result as a question shows it, or why the call was not reached or cannot be stated.
fn shown(result: Value) -> Ran {
    let value = result["value"].as_str().unwrap_or_default();
    match result["type"].as_str() {
        Some("setup_failed") => Err(value.to_owned()),
        Some("ctor_throw") => Err(format!("the constructor threw {value}")),
        Some("input_throw") => Err(format!("an input could not be built: {value}")),
        Some("object") => match result.get("holds") {
            Some(holds) => {
                let mut shown = json!({"type":"object","value":holds});
                for key in ["changes", "unread"] {
                    if let Some(held) = result.get(key) {
                        shown[key] = held.clone();
                    }
                }
                Ok(shown)
            }
            None => Err("it returns a value that an answer cannot state".to_owned()),
        },
        _ => {
            let mut result = result;
            // Which earlier calls mattered is for making scenarios, not for a decision.
            if let Some(map) = result.as_object_mut() {
                map.remove("idle");
            }
            Ok(result)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scenario_is_written_as_its_calls_and_then_the_call() {
        let user = json!({"object":"demo.User","arguments":["a","MEMBER"]});
        let example = json!({
            "before":[
                {"method":"post","input":[user,"hi"]},
                {"on":0,"method":"add(demo.Dinner)","input":[{"list":[{"from":0,"field":"id"}]}]},
                {"method":"clear","input":[]},
            ],
            "input":[{"from":0},2],
        });
        assert_eq!(
            row(&example),
            "-=post=?=ox61;x4d454d424552,x6869|\
             0=add=demo.Dinner=l[r0.id]|\
             -=clear=?=|\
             r0,2"
        );
    }

    #[test]
    fn a_change_is_named_by_where_it_is() {
        let entries = |value: Value| value.as_object().unwrap().clone();
        let comment =
            |removed: bool| json!({"object":"demo.Comment","fields":{"id":"c1","removed":removed}});
        let before = entries(json!({
            "comments":{"list":[comment(false)]},
            "cents":{"map":[["a",1],["b",2]]},
            "log":{"list":[]},
            "@1":{"unread":true},
        }));
        let after = entries(json!({
            "comments":{"list":[comment(true)]},
            "cents":{"map":[["a",1],["c",3]]},
            "log":{"list":["x"]},
            "@1":{"unread":true},
        }));
        assert_eq!(
            differences(&before, &after),
            vec![
                json!({"field":"cents[\"b\"]","from":2}),
                json!({"field":"cents[\"c\"]","to":3}),
                json!({"field":"comments[0].removed","from":false,"to":true}),
                json!({"field":"log","from":{"list":[]},"to":{"list":["x"]}}),
            ]
        );
    }

    #[test]
    fn an_unreached_call_has_no_result() {
        let failed = json!({"type":"setup_failed","value":"earlier call 1 (post) threw X"});
        assert_eq!(
            shown(failed),
            Err("earlier call 1 (post) threw X".to_owned())
        );
        let kept = json!({"type":"int","value":"2"});
        assert_eq!(shown(kept.clone()), Ok(kept));
        let unstated = json!({"type":"object","value":"demo.Thing"});
        assert!(shown(unstated).is_err());
    }
}

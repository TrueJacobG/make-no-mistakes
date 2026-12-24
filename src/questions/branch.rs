//! Questions about what a branch changed. The current version and the reference run on the same
//! inputs, built around every number in either, and what answers differently is asked about. So a
//! caller nobody edited is asked about too. A new method is asked about as a full run would.
use super::{
    Asked, Asking, EXAMPLES, Method, Row, USAGE, matching, measure, methods, outcome, seen, shown,
    threw,
};
use crate::{
    Result,
    check::{self, every_number},
    decisions, explore,
    outline::{Member, Outline},
    scenario::generate,
    snapshot::{self, Scope, git},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// What a branch report says beside its questions.
#[derive(Default)]
pub(super) struct Change {
    /// Ids of questions the branch did not raise.
    pub older: BTreeSet<String>,
    selection: String,
    reference: Option<String>,
    /// `--base` or `origin/HEAD` says what the branch is compared with.
    targeted: bool,
    raised: usize,
    /// Methods both versions answered, so they could be set side by side.
    compared: usize,
    /// Changed declarations no run observed, and their files.
    unverified_changes: Vec<String>,
    unverified_files: BTreeSet<String>,
    /// Modules that compile on only one side, or changed with no method compared.
    unverified_modules: Vec<String>,
    uncompiled_on_reference: Vec<String>,
    /// Methods the two versions could not be compared on, with why.
    not_compared: Vec<Value>,
    /// Changed instance methods and constructors. Their object state was not looked at.
    state_not_compared: BTreeSet<String>,
    removed: BTreeSet<String>,
    /// Some scenarios of calls after calls could not be set side by side.
    calls_lost: bool,
    /// Something else kept the run from seeing everything a change could reach.
    incomplete: bool,
}

impl Change {
    /// Everything that keeps a branch from looking finished. It is empty when nothing went unseen.
    fn unseen(&self) -> Vec<&'static str> {
        let reasons = [
            (
                self.reference.is_none(),
                "there is no reference to compare with",
            ),
            (!self.targeted, "no target branch is known; pass --base REF"),
            (
                self.compared == 0 && self.raised == 0,
                "no method was compared",
            ),
            (
                !self.unverified_changes.is_empty(),
                "changed code was not observed",
            ),
            (
                !self.unverified_files.is_empty(),
                "changed files were not observed",
            ),
            (
                !self.unverified_modules.is_empty(),
                "modules were not compared",
            ),
            (
                !self.not_compared.is_empty(),
                "methods could not be compared",
            ),
            (
                !self.state_not_compared.is_empty(),
                "object state was not compared",
            ),
            (!self.removed.is_empty(), "methods were removed"),
            (
                self.calls_lost,
                "some calls after earlier calls could not be compared",
            ),
            (
                self.incomplete,
                "some code did not compile or run, or numbers were left out",
            ),
        ];
        let found = reasons.into_iter().filter(|(holds, _)| *holds);
        found.map(|(_, reason)| reason).collect()
    }

    /// For a branch with no violation, no open question it raised and no unchecked decision.
    pub(super) fn status(&self) -> &'static str {
        if !self.unseen().is_empty() {
            "inconclusive"
        } else if self.raised > 0 {
            "decisions_hold"
        } else {
            "no_change_observed"
        }
    }

    pub(super) fn describe(self, report: &mut Value, older: Vec<Value>) {
        report["scope"] = json!(
            "behavior the branch changed: what calls returned or threw on sampled inputs, and after \
             sampled earlier calls also what they changed, both versions run on the same ones; \
             other object state and written arguments are not compared"
        );
        report["unseen"] = json!(self.unseen());
        report["selection"] = json!(self.selection);
        report["reference"] = json!(self.reference);
        report["counts"]["older_open"] = json!(older.len());
        report["older_questions"] = json!(older);
        report["unverified_changes"] = json!(self.unverified_changes);
        report["unverified_files"] = json!(self.unverified_files);
        report["unverified_modules"] = json!(self.unverified_modules);
        report["uncompiled_on_reference"] = json!(self.uncompiled_on_reference);
        report["not_compared"] = json!(self.not_compared);
        report["state_not_compared"] = json!(self.state_not_compared);
        report["removed"] = json!(self.removed);
    }
}

pub(super) fn asking(args: &[String], base: Option<&str>) -> Result<Asking> {
    let (root, fetching) = explore::repository(args, USAGE)?;
    let (reference, current, selection) = check::revisions(&root, base, fetching, Scope::Check)?;
    let run = |source, other, hints, folder| {
        explore::one(explore::Run {
            root: &root,
            source,
            other,
            hints,
            fetching,
            folder,
        })
    };
    // The run a full audit would make, so answers and new questions are the same in both.
    let full = run(
        &current,
        reference.as_ref(),
        every_number(&[&current]),
        "explore",
    )?;
    let (mut shared, mut before) = (None, None);
    if let Some(old) = &reference {
        let union = || every_number(&[old, &current]);
        let same = |a: &check::Hints, b: &check::Hints| {
            let bits =
                |h: &check::Hints| h.decimals.iter().map(|n| n.to_bits()).collect::<Vec<_>>();
            a.literals == b.literals && bits(a) == bits(b)
        };
        // Numbers only the old code has can be where the behavior differs.
        if !same(&union(), &full.hints) {
            shared = Some(run(&current, Some(old), union(), "explore-head")?);
        }
        before = Some(run(old, Some(&current), union(), "explore-base")?);
    }
    let after = shared.as_ref().unwrap_or(&full);

    let targeted = base.is_some()
        || git(
            &root,
            &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
        )
        .is_ok();
    let mut change = Change {
        selection,
        targeted,
        reference: reference.as_ref().map(|s| s.rev.clone()),
        incomplete: after.hints.limited
            || !after.uncompiled.is_empty()
            || before.as_ref().is_some_and(|b| !b.uncompiled.is_empty())
            || after.report["failed"] != 0
            || before.as_ref().is_some_and(|b| b.report["failed"] != 0),
        ..Change::default()
    };
    let full_methods = methods(&full.records);
    let new_methods = methods(&after.records);
    let old_methods = before
        .as_ref()
        .map(|b| methods(&b.records))
        .unwrap_or_default();
    let mut results = BTreeMap::new();
    seen(&full_methods, &mut results);
    seen(&new_methods, &mut results);

    let mut asked: BTreeMap<String, Asked> = BTreeMap::new();
    let mut raised = Vec::new();
    let mut older = Vec::new();
    let mut observed = BTreeSet::<Member>::new();
    let listed_before = |key: &str| before.as_ref().is_some_and(|b| b.members.contains_key(key));
    let differing = before
        .as_ref()
        .map(|b| Outline::differing(&b.outline, &after.outline))
        .unwrap_or_default();
    let mut alike = BTreeSet::new();
    for (key, method) in &full_methods {
        let new = new_methods.get(key);
        let old = old_methods.get(key);
        let member = after.members.get(key);
        let questions = super::questions(key, method, &full.hints);
        let comparable = match (old, new) {
            (Some(old), Some(new)) => {
                let kind = |e: &explore::Explored| e.records[key]["kind"].clone();
                decisions::type_names(&old.types) == decisions::type_names(&new.types)
                    && old.constructor_parameters == new.constructor_parameters
                    && before.as_ref().is_some_and(|b| kind(b) == kind(after))
            }
            _ => false,
        };
        if comparable {
            alike.insert(key.clone());
        }
        let mut moved = Vec::new();
        if comparable && let (Some(old), Some(new)) = (old, new) {
            let found = compare(old, new);
            moved = found.changed;
            if found.wrote_only {
                let why = "only what it writes into its arguments differs";
                change.not_compared.push(json!({"method":key,"reason":why}));
            }
            if let Some(member) = member {
                if !moved.is_empty() || returns(old) || returns(new) {
                    observed.insert(member.clone());
                    change.compared += 1;
                }
                let kind = after.records[key]["kind"].as_str();
                if differing.contains(member) && kind != Some("static") {
                    change.state_not_compared.insert(key.clone());
                }
            }
        }
        // Full run rows that the change covers.
        let covered = moved
            .iter()
            .filter_map(|(at, _)| input_of(new?, *at))
            .collect::<BTreeSet<_>>();
        // A method the reference could not call is new behavior as far as this run knows.
        let fresh = !listed_before(key);
        if !comparable && !fresh {
            let why = "it could not be run the same way on the reference";
            change.not_compared.push(json!({"method":key,"reason":why}));
        }
        if fresh && let Some(member) = member {
            observed.insert(member.clone());
        }
        for question in questions {
            let id = question.value["id"].as_str().unwrap_or_default().to_owned();
            let rows = question.rows.iter();
            let all_covered = !covered.is_empty()
                && rows
                    .filter_map(|&at| input_of(method, at))
                    .all(|input| covered.contains(&input));
            if all_covered {
                continue;
            }
            asked.insert(id.clone(), matching(key, method, &question.rows));
            if comparable {
                change.older.insert(id);
                older.push(question);
            } else {
                raised.push(question.value);
            }
        }
        if let Some(new) = new
            && !moved.is_empty()
        {
            let known = method
                .rows
                .iter()
                .filter_map(|row| decisions::input_key(&method.types, &row.input))
                .collect();
            for (id, value, rows) in changed(key, new, &moved, &known) {
                asked.insert(id, matching(key, new, &rows));
                raised.push(value);
            }
        }
    }
    for key in old_methods
        .keys()
        .filter(|k| !full_methods.contains_key(*k))
    {
        if after.members.contains_key(key) {
            let why = "it ran only on the reference";
            change.not_compared.push(json!({"method":key,"reason":why}));
        } else {
            change.removed.insert(key.clone());
        }
    }
    if let Some(before) = &before {
        // A new class has no earlier behavior for its header to differ from. Its methods are
        // listed one by one.
        let new_classes = Outline::differing(&before.outline, &after.outline)
            .into_iter()
            .filter(|key| key.2 == "declarations" && before.outline.count(key) == 0)
            .cloned()
            .collect::<Vec<_>>();
        observed.extend(new_classes);
        let found = Outline::unverified(&before.outline, &after.outline, &observed);
        if let Some(old) = &reference {
            let libraries = [before.libraries.as_ref(), after.libraries.as_ref()];
            let modules = check::unverified(
                old,
                &current,
                libraries,
                &before.uncompiled,
                &after.uncompiled,
                &found.edited,
                &observed,
            );
            change.unverified_modules = modules
                .iter()
                .map(|m| snapshot::display(m).to_owned())
                .collect();
        }
        change.unverified_changes = found.changes;
        change.unverified_files = found.files;
        change.uncompiled_on_reference = before
            .uncompiled
            .iter()
            .map(|m| snapshot::display(m).to_owned())
            .collect();
    }
    // The same scenarios on both versions, around the numbers of either.
    let (literals, decimals) = (&after.hints.literals, &after.hints.decimals);
    let made = generate::make(&full.project, &full.records, literals, decimals, true);
    let found = before
        .as_ref()
        .map(|b| generate::compare(&b.project, &made.answered, &alike))
        .unwrap_or_default();
    for question in found.questions {
        asked.insert(question.id, question.asked);
        raised.push(question.value);
    }
    let mut older_after = Vec::new();
    for question in made.questions {
        let method = &question.asked.method;
        let differs = found.differing.get(method);
        if differs.is_some_and(|d| question.asked.inputs.iter().all(|i| d.contains(i))) {
            continue;
        }
        if alike.contains(method) {
            change.older.insert(question.id.clone());
            older_after.push(question.value);
        } else {
            raised.push(question.value);
        }
        asked.insert(question.id, question.asked);
    }
    let failed = made.summary["failed"].as_array().map_or(0, Vec::len);
    change.calls_lost = found.lost > 0 || failed > 0;

    change.raised = raised.len();
    // What the branch changed comes first, then new behavior, then the rest.
    raised.sort_by_key(|q| q["class"] != "changed");
    older.sort_by_key(|q| q.rank);
    raised.extend(older.into_iter().map(|q| q.value));
    raised.extend(older_after);

    let mut report = full.report.clone();
    report["scenarios"] = made.summary;
    report["scenarios"]["not_compared"] = json!(found.lost);
    let reference_run = before.as_ref().map(|b| &b.report["snapshot"]);
    report["snapshot"] = json!([full.report["snapshot"], reference_run]);
    report["partial"] = json!(
        report["partial"] == true || before.as_ref().is_some_and(|b| b.report["partial"] == true)
    );
    Ok(Asking {
        root,
        report,
        questions: raised,
        asked,
        seen: results,
        observations: full_methods.values().map(|m| m.rows.len()).sum(),
        change: Some(change),
        project: full.project,
    })
}

/// The input of a row, in the shape two runs can be matched on.
fn input_of(method: &Method, at: usize) -> Option<String> {
    decisions::input_key(&method.types, &method.rows[at].input)
}

/// Whether the calls showed something a changed method would have to keep. A method that returns
/// nothing, or only ever throws, shows nothing.
fn returns(method: &Method) -> bool {
    let value = |row: &Row| {
        !threw(&row.result) && !matches!(row.result["type"].as_str(), Some("void" | "new"))
    };
    let refused = method.rows.iter().filter(|r| threw(&r.result)).count();
    method.rows.iter().any(value) || refused > 0 && refused < method.rows.len()
}

struct Compared {
    /// Rows of the current version that answer differently, with what the reference gave.
    changed: Vec<(usize, Option<Value>)>,
    wrote_only: bool,
}

/// Matches the two versions' calls by input.
fn compare(old: &Method, new: &Method) -> Compared {
    let mut reference: BTreeMap<String, &Row> = BTreeMap::new();
    for row in &old.rows {
        if let Some(input) = decisions::input_key(&old.types, &row.input) {
            reference.insert(input, row);
        }
    }
    let mut out = Compared {
        changed: Vec::new(),
        wrote_only: false,
    };
    for (at, row) in new.rows.iter().enumerate() {
        match input_of(new, at).and_then(|input| reference.get(&input).copied()) {
            // An input the old types did not have, such as a new enum constant.
            None => out.changed.push((at, None)),
            Some(was) if was.result != row.result => {
                out.changed.push((at, Some(was.result.clone())));
            }
            Some(was) => out.wrote_only |= was.wrote != row.wrote,
        }
    }
    out
}

/// A short name for a list of texts that stays the same between builds of MNM (FNV-1a).
fn digest(texts: &[String]) -> String {
    let bytes = texts.iter().flat_map(|t| t.bytes().chain([0]));
    let hash = bytes.fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// Rows that will share one question, each with what the reference gave.
type Moved<'a> = Vec<(usize, Option<&'a Value>)>;

/// One question for the values a method now returns differently, and one for each way it started
/// or stopped throwing or returning nothing.
fn changed(
    key: &str,
    method: &Method,
    moved: &[(usize, Option<Value>)],
    known: &BTreeSet<String>,
) -> Vec<(String, Value, Vec<usize>)> {
    let value = |result: &Value| !threw(result) && result["type"] != "null";
    let mut groups: BTreeMap<(String, String), Moved<'_>> = BTreeMap::new();
    for (at, was) in moved {
        let now = &method.rows[*at].result;
        let was = was.as_ref();
        let group = if was.is_some_and(value) && value(now) {
            (String::new(), String::new())
        } else {
            let from = was.map_or_else(|| "new input".to_owned(), outcome);
            (from, outcome(now))
        };
        groups.entry(group).or_default().push((*at, was));
    }
    let way =
        |&(at, was): &(usize, Option<&Value>)| (was.map(outcome), outcome(&method.rows[at].result));
    let size = |at: usize| {
        let values = method.types.iter().zip(&method.rows[at].input);
        values
            .filter_map(|(spec, value)| measure(spec, value))
            .fold(0u64, |sum, v| sum.saturating_add(v.unsigned_abs()))
    };
    let mut out = Vec::new();
    for mut rows in groups.into_values() {
        let mut moves = rows
            .iter()
            .map(|row| {
                let input = Value::from(method.rows[row.0].input.clone()).to_string();
                json!([input, way(row)]).to_string()
            })
            .collect::<Vec<_>>();
        moves.sort();
        let id = format!("{key}#*:changed:{}", digest(&moves));
        // Inputs a full run also makes come first, so an answer can be checked there too.
        rows.sort_by_cached_key(|&(at, _)| {
            let elsewhere = input_of(method, at).is_none_or(|input| !known.contains(&input));
            let text = Value::from(method.rows[at].input.clone()).to_string();
            (elsewhere, size(at), text)
        });
        // Different changes are shown before one repeats.
        let mut ways = BTreeSet::new();
        rows.sort_by_cached_key(|row| !ways.insert(way(row)));
        let varies = ways.len() > 1;
        let examples = rows
            .iter()
            .take(EXAMPLES)
            .map(|&(at, was)| {
                let row = &method.rows[at];
                json!({"input":row.input,"before":was.map(shown),"observed":shown(&row.result)})
            })
            .collect::<Vec<_>>();
        let mut question = json!({"id":id,"method":key,"module":method.module,
            "parameter":Value::Null,"class":"changed","ask":"Was this change intended?",
            "examples":examples,"merged":[],"observations":rows.len(),"state":"open"});
        if varies {
            question["varies"] = json!(true);
        } else {
            let (at, was) = rows[0];
            question["before"] = json!(was.map(shown));
            question["observed"] = shown(&method.rows[at].result);
        }
        if method.constructor_parameters > 0 {
            question["constructor_parameters"] = json!(method.constructor_parameters);
        }
        out.push((id, question, rows.iter().map(|r| r.0).collect()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn method(rows: &[(Value, &str, &str)]) -> Method {
        Method {
            module: json!("."),
            types: vec!["int".into()],
            constructor_parameters: 0,
            rows: rows
                .iter()
                .map(|(input, kind, value)| Row {
                    input: vec![input.clone()],
                    result: json!({"type":kind,"value":value}),
                    wrote: Value::Null,
                })
                .collect(),
        }
    }

    #[test]
    fn only_what_answers_differently_is_asked_about_once_per_way() {
        let old = method(&[
            (json!(99), "int", "500"),
            (json!(100), "int", "0"),
            (json!(101), "int", "0"),
            (json!(150), "int", "0"),
        ]);
        let new = method(&[
            (json!(99), "int", "500"),
            (json!(100), "int", "500"),
            (json!(101), "int", "500"),
            (json!(150), "int", "0"),
        ]);
        let found = compare(&old, &new);
        assert!(!found.wrote_only);
        let asked = changed("A.f(int)", &new, &found.changed, &BTreeSet::new());
        assert_eq!(asked.len(), 1);
        let (id, question, rows) = &asked[0];
        assert!(id.starts_with("A.f(int)#*:changed:"), "{id}");
        // The same moves keep the name. One more gives another, so an old answer does not cover it.
        let again = changed("A.f(int)", &new, &found.changed, &BTreeSet::new());
        assert_eq!(&again[0].0, id);
        let mut more = found.changed.clone();
        more.push((0, Some(json!({"type":"int","value":"1"}))));
        let grown = changed("A.f(int)", &new, &more, &BTreeSet::new());
        assert_ne!(&grown[0].0, id);
        assert_eq!(rows.len(), 2);
        assert_eq!(question["before"]["value"], "0");
        assert_eq!(question["observed"]["value"], "500");
        assert_eq!(question["examples"][0]["input"], json!([100]));
    }

    #[test]
    fn different_values_make_one_question_and_exceptions_stay_apart() {
        let numbers = ["1", "2", "3"];
        let mut before = Vec::new();
        let mut after = Vec::new();
        for n in 0..2 {
            before.push((json!(n), "int", numbers[n]));
            after.push((json!(n), "int", numbers[n + 1]));
        }
        before.push((json!(-1), "int", "0"));
        after.push((json!(-1), "throw", "java.lang.IllegalArgumentException"));
        let (old, new) = (method(&before), method(&after));
        let asked = changed(
            "A.f(int)",
            &new,
            &compare(&old, &new).changed,
            &BTreeSet::new(),
        );
        assert_eq!(asked.len(), 2);
        let varies = asked.iter().filter(|a| a.1["varies"] == true).count();
        assert_eq!(varies, 1, "{asked:?}");
        assert_eq!(asked.iter().map(|a| a.2.len()).sum::<usize>(), 3);
    }

    #[test]
    fn a_method_that_returns_or_refuses_nothing_in_particular_shows_nothing() {
        assert!(!returns(&method(&[(json!(1), "void", "")])));
        assert!(!returns(&method(&[(json!(1), "new", "")])));
        assert!(!returns(&method(&[(json!(1), "throw", "E")])));
        assert!(returns(&method(&[
            (json!(1), "new", ""),
            (json!(-1), "throw", "E"),
        ])));
        assert!(returns(&method(&[(json!(1), "int", "1")])));
    }

    #[test]
    fn an_answer_is_not_finished_while_something_went_unseen() {
        let with = |raised: usize, change: fn(&mut Change)| {
            let mut found = Change {
                reference: Some("0".into()),
                targeted: true,
                compared: 1,
                raised,
                ..Change::default()
            };
            change(&mut found);
            found.status()
        };
        assert_eq!(with(0, |_| {}), "no_change_observed");
        assert_eq!(with(1, |_| {}), "decisions_hold");
        let unseen: [fn(&mut Change); 6] = [
            |c| c.reference = None,
            |c| c.targeted = false,
            |c| c.incomplete = true,
            |c| c.unverified_changes.push("A.g()".into()),
            |c| c.unverified_modules.push("app".into()),
            |c| {
                c.removed.insert("A.f()".into());
            },
        ];
        for change in unseen {
            assert_eq!(with(0, change), "inconclusive");
            assert_eq!(with(1, change), "inconclusive");
        }
        assert_eq!(with(0, |c| c.compared = 0), "inconclusive");
    }
}

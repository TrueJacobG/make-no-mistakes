//! File-level source hints. Counts never establish that an assertion ran.
use crate::{Snapshot, inputs::code_only};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(crate) struct Counts {
    pub(crate) tests: usize,
    pub(crate) disabled: usize,
    pub(crate) calls: BTreeMap<String, usize>,
}

pub(crate) fn count(source: &str) -> Counts {
    let code = code_only(source);
    let mut counts = Counts::default();
    let mut qualified_annotation = false;
    let mut rest = code.as_str();
    while !rest.is_empty() {
        let n = rest
            .find(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$'))
            .unwrap_or(rest.len());
        if n == 0 {
            let ch = rest.chars().next().unwrap();
            rest = &rest[ch.len_utf8()..];
            if !ch.is_whitespace() && ch != '.' {
                qualified_annotation = ch == '@';
            }
            continue;
        }
        let name = &rest[..n];
        rest = rest[n..].trim_start();
        if qualified_annotation {
            if rest.starts_with('.') {
                continue;
            }
            match name {
                "Test" | "ParameterizedTest" | "RepeatedTest" | "TestFactory" | "TestTemplate" => {
                    counts.tests += 1;
                    // JUnit 4 can state the expected exception on the annotation itself.
                    if expects_exception(rest) {
                        *counts.calls.entry("@Test(expected)".into()).or_default() += 1;
                    }
                }
                "Disabled" | "Ignore" => counts.disabled += 1,
                _ => {}
            }
            qualified_annotation = false;
        } else if rest.starts_with('(')
            && matches!(
                name,
                "assertEquals"
                    | "assertNotEquals"
                    | "assertSame"
                    | "assertNotSame"
                    | "assertArrayEquals"
                    | "assertTrue"
                    | "assertFalse"
                    | "assertNull"
                    | "assertNotNull"
                    | "assertThrows"
                    | "assertThrowsExactly"
                    | "assertDoesNotThrow"
                    | "assertThat"
                    | "assertThatThrownBy"
                    | "assertThatCode"
                    | "assertThatExceptionOfType"
                    | "assertIterableEquals"
                    | "assertInstanceOf"
                    | "fail"
            )
        {
            *counts.calls.entry(name.to_owned()).or_default() += 1;
        }
    }
    counts
}

fn expects_exception(after_annotation: &str) -> bool {
    after_annotation
        .strip_prefix('(')
        .and_then(|args| args.split(')').next())
        .is_some_and(|args| {
            args.split(|c: char| !c.is_alphanumeric())
                .any(|word| word == "expected")
        })
}

impl Counts {
    fn report(&self) -> Value {
        json!({"test_markers":self.tests,"disable_markers":self.disabled,"calls":self.calls})
    }
}

pub fn review(old: Option<&Snapshot>, new: &Snapshot) -> Value {
    let before = old.map(|s| &s.tests);
    let paths = new
        .tests
        .keys()
        .chain(before.into_iter().flat_map(|m| m.keys()))
        .collect::<BTreeSet<_>>();
    let mut files = Vec::new();
    let mut flagged = 0;
    let mut incomplete = 0;
    let mut flagged_methods = 0;
    let mut total_methods = 0;
    for path in paths {
        let left = before.and_then(|m| m.get(path)).map(|s| count(s));
        let right = new.tests.get(path).map(|s| count(s));
        let signals = compare(left.as_ref(), right.as_ref(), old.is_some());
        let detail = crate::test_methods::review(
            before.and_then(|m| m.get(path)),
            new.tests.get(path),
            old.is_some(),
        );
        let parsed = detail.is_some();
        if !parsed {
            incomplete += 1;
        }
        let (methods, count) = detail.unwrap_or_default();
        total_methods += methods.len();
        flagged_methods += count;
        if !signals.is_empty() || count > 0 {
            flagged += 1;
        }
        files.push(json!({
            "path":path, "method_scan_complete":parsed,"methods":methods,"before":left.as_ref().map(Counts::report),
            "after":right.as_ref().map(Counts::report), "signals":signals
        }));
    }
    json!({"flagged_files":flagged,"flagged_methods":flagged_methods,"method_entries":total_methods,"incomplete_files":incomplete,"files":files,"executed":false,"has_reference":old.is_some()})
}

pub(crate) fn compare(
    old: Option<&Counts>,
    current: Option<&Counts>,
    has_reference: bool,
) -> Vec<&'static str> {
    let Some(current) = current else {
        return vec!["test_source_removed"];
    };
    let mut signals = Vec::new();
    if let Some(old) = old {
        if current.tests < old.tests {
            signals.push("test_marker_count_dropped");
        }
        if old
            .calls
            .iter()
            .any(|(name, n)| current.calls.get(name).unwrap_or(&0) < n)
        {
            signals.push("assertion_count_dropped");
        }
    }
    if current.disabled > 0 {
        signals.push(
            if has_reference && current.disabled > old.map_or(0, |a| a.disabled) {
                "disable_marker_added"
            } else {
                "disable_marker_present"
            },
        );
    }
    if current.tests > 0 && current.calls.is_empty() {
        signals.push("no_recognized_assertion");
    }
    signals
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot(source: &str) -> Snapshot {
        Snapshot {
            rev: "fixture".into(),
            main: BTreeMap::new(),
            tests: BTreeMap::from([("T.java".into(), source.into())]),
        }
    }
    #[test]
    fn compares_by_assertion_name_without_echoing_literals() {
        let a = snapshot("@Test void t(){assertEquals(1,x);}");
        let b = snapshot(
            r#"@org.junit.Test void t(){ // assertEquals(
            String s = "private @Disabled"; /* @Ignore */ Assertions.assertNotNull (x);}"#,
        );
        let report = review(Some(&a), &b);
        assert_eq!(
            report["files"][0]["signals"],
            json!(["assertion_count_dropped"])
        );
        assert!(!report.to_string().contains("private"));
        assert_eq!(review(Some(&a), &a)["flagged_files"], 0);
    }
    #[test]
    fn recognizes_junit4_expected_and_assertj_throwables() {
        let expected = snapshot("@Test(timeout = 5, expected = E.class) void t(){f();}");
        assert_eq!(review(Some(&expected), &expected)["flagged_files"], 0);
        let dropped = review(Some(&expected), &snapshot("@Test void t(){f();}"));
        assert_eq!(
            dropped["files"][0]["signals"],
            json!(["assertion_count_dropped", "no_recognized_assertion"])
        );
        for call in [
            "assertThatThrownBy",
            "assertThatCode",
            "assertThatExceptionOfType",
        ] {
            let source = snapshot(&format!("@Test void t(){{{call}(x);}}"));
            assert_eq!(review(None, &source)["flagged_files"], 0, "{call}");
        }
    }
    #[test]
    fn includes_unchanged_new_and_removed_tests() {
        let a = snapshot("@org.junit.Ignore @ParameterizedTest void t(){}");
        let empty = Snapshot {
            tests: BTreeMap::new(),
            ..snapshot("")
        };
        for old in [None, Some(&a)] {
            assert_eq!(
                review(old, &a)["files"][0]["signals"],
                json!(["disable_marker_present", "no_recognized_assertion"])
            );
        }
        assert_eq!(
            review(Some(&empty), &a)["files"][0]["signals"][0],
            "disable_marker_added"
        );
        assert_eq!(
            review(Some(&a), &empty)["files"][0]["signals"],
            json!(["test_source_removed"])
        );
        assert_eq!(
            review(Some(&a), &snapshot(""))["files"][0]["signals"],
            json!(["test_marker_count_dropped"])
        );
    }
}

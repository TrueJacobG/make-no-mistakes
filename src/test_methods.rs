//! Structural hints for individual JUnit tests. Never serialize argument tokens.
use crate::test_signals::{Counts, compare, count};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

#[derive(Default)]
struct Test<'a> {
    name: &'a str,
    line: usize,
    counts: Counts,
    assertions: Vec<&'a str>,
    conditional: bool,
}
type Tests<'a> = BTreeMap<String, Test<'a>>;

fn children(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..node.named_child_count()).filter_map(move |i| node.named_child(i as u32))
}

fn field<'a>(node: Node<'_>, src: &'a str, key: &str) -> &'a str {
    node.child_by_field_name(key)
        .map(|n| &src[n.byte_range()])
        .unwrap_or_default()
}

// Bound nesting explicitly. Keep string literals intact, including internal spaces.
fn tokens<'a>(node: Node<'_>, src: &'a str, out: &mut Vec<&'a str>, depth: usize) -> Option<()> {
    if depth > 128 {
        return None;
    }
    if node.is_extra() {
        return Some(());
    }
    if node.child_count() == 0 || matches!(node.kind(), "string_literal" | "character_literal") {
        out.push(&src[node.byte_range()]);
    } else {
        for i in 0..node.child_count() {
            tokens(node.child(i)?, src, out, depth + 1)?;
        }
    }
    Some(())
}

fn inspect<'a>(n: Node<'_>, src: &'a str, test: &mut Test<'a>, depth: usize) -> Option<()> {
    if depth > 128 {
        return None;
    }
    match n.kind() {
        "class_declaration" | "class_body" | "method_declaration" => return Some(()),
        "method_invocation" => {
            let name = field(n, src, "name");
            if matches!(
                name,
                "assumeTrue" | "assumeFalse" | "assumeThat" | "assumeNotNull"
            ) {
                test.conditional = true;
            }
            if test.counts.calls.contains_key(name) {
                // Capture the entire fluent chain once, including its terminal matcher.
                let mut expr = n;
                while let Some(p) = expr.parent().filter(|p| p.kind() == "method_invocation") {
                    expr = p;
                }
                tokens(expr, src, &mut test.assertions, 0)?;
                return Some(());
            }
        }
        "annotation" | "marker_annotation" => {
            let name = field(n, src, "name").rsplit('.').next()?;
            if name.starts_with("DisabledIf")
                || name.starts_with("EnabledIf")
                || matches!(
                    name,
                    "EnabledOnOs" | "DisabledOnOs" | "EnabledOnJre" | "DisabledOnJre"
                )
            {
                test.conditional = true;
            }
            if matches!(
                name,
                "Test"
                    | "ValueSource"
                    | "CsvSource"
                    | "EnumSource"
                    | "MethodSource"
                    | "CsvFileSource"
            ) {
                tokens(n, src, &mut test.assertions, 0)?;
            }
        }
        _ => {}
    }
    for child in children(n) {
        inspect(child, src, test, depth + 1)?;
    }
    Some(())
}

fn collect<'a>(
    n: Node<'_>,
    src: &'a str,
    owner: &str,
    inherited: (usize, bool),
    tests: &mut Tests<'a>,
    depth: usize,
) -> Option<()> {
    if depth > 64 || tests.len() >= 4096 {
        return None;
    }
    match n.kind() {
        "method_declaration" => {
            let modifiers = children(n).find(|c| c.kind() == "modifiers");
            if !modifiers.is_some_and(|m| count(&src[m.byte_range()]).tests > 0) {
                return Some(());
            }
            let name = field(n, src, "name");
            let mut test = Test {
                name,
                line: n.start_position().row + 1,
                counts: count(&src[n.byte_range()]),
                assertions: Vec::new(),
                conditional: inherited.1,
            };
            test.counts.disabled += inherited.0;
            for child in children(n) {
                inspect(child, src, &mut test, 0)?;
            }
            let key = format!("{owner}#{name}");
            if tests.insert(key, test).is_some() {
                return None;
            }
        }
        "class_declaration"
        | "interface_declaration"
        | "record_declaration"
        | "enum_declaration" => {
            let next = format!("{owner}.{}", field(n, src, "name"));
            if next.len() > 4096 {
                return None;
            }
            if let Some(body) = n.child_by_field_name("body") {
                let mut flags = inherited;
                if let Some(attrs) = children(n).find(|c| c.kind() == "modifiers") {
                    let mut class = Test::default();
                    inspect(attrs, src, &mut class, 0)?;
                    flags.0 += count(&src[attrs.byte_range()]).disabled;
                    flags.1 |= class.conditional;
                }
                collect(body, src, &next, flags, tests, depth + 1)?;
            }
        }
        "program" | "class_body" | "interface_body" | "enum_body" | "enum_body_declarations" => {
            for child in children(n) {
                collect(child, src, owner, inherited, tests, depth + 1)?;
            }
        }
        _ => {}
    }
    Some(())
}

fn parse<'a>(parser: &mut Parser, src: Option<&'a String>) -> Option<Tests<'a>> {
    let mut tests = Tests::new();
    if let Some(src) = src {
        if src.len() > 1_000_000 {
            return None;
        }
        let tree = parser.parse(src, None)?;
        if tree.root_node().has_error() {
            return None;
        }
        collect(tree.root_node(), src, "", (0, false), &mut tests, 0)?;
    }
    Some(tests)
}

pub fn review(
    old: Option<&String>,
    new: Option<&String>,
    baseline: bool,
) -> Option<(Vec<Value>, usize)> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .ok()?;
    let before = parse(&mut parser, old)?;
    let after = parse(&mut parser, new)?;
    let mut rows = Vec::new();
    let mut flagged = 0;
    for key in before.keys().chain(after.keys()).collect::<BTreeSet<_>>() {
        let a = before.get(key);
        let b = after.get(key);
        let test = b.or(a)?;
        let signals = if let Some(current) = b {
            let mut hints = compare(a.map(|t| &t.counts), Some(&current.counts), baseline);
            if current.conditional {
                hints.push("conditional_execution")
            }
            if let Some(previous) = a {
                if previous.assertions != current.assertions
                    && !hints.contains(&"assertion_count_dropped")
                {
                    hints.push("assertion_changed")
                }
            } else if baseline {
                hints.push("test_added")
            }
            hints
        } else {
            vec!["test_removed"]
        };
        if !signals.is_empty() {
            flagged += 1;
        }
        rows.push(json!({"id":key.trim_start_matches('.'),"name":test.name,
            "before_line":a.map(|t|t.line),"after_line":b.map(|t|t.line),
            "signals":signals,"expectation":"unverified"}));
    }
    Some((rows, flagged))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn signals(before: &str, after: &str) -> Value {
        let class = |body: &str| format!("class T {{ class Inner {{ {body} }} }}");
        let (rows, _) = review(Some(&class(before)), Some(&class(after)), true).unwrap();
        assert_eq!(rows[0]["id"], "T.Inner#check");
        rows[0]["signals"].clone()
    }
    #[test]
    fn compares_fluent_matchers_literals_and_data_rows() {
        for (old, new) in [
            (
                "@Test void check(){assertThat(a).isEqualTo(b);}",
                "@Test void check(){assertThat(a);}",
            ),
            (
                "@Test void check(){assertEquals(\" \",a);}",
                "@Test void check(){assertEquals(\"\",a);}",
            ),
            (
                "@ParameterizedTest @ValueSource(ints={1,2}) void check(int i){assertTrue(i>0);}",
                "@ParameterizedTest @ValueSource(ints={2}) void check(int i){assertTrue(i>0);}",
            ),
        ] {
            assert_eq!(signals(old, new), json!(["assertion_changed"]));
        }
    }
    #[test]
    fn ignores_formatting_and_reports_conditional_execution() {
        let src = "@Test void check(){assertEquals(1,a);}";
        assert_eq!(
            signals(src, "@Test void check(){assertEquals( 1, /*note*/ a );}"),
            json!([])
        );
        assert_eq!(
            signals(src, "@Test void check(){assumeTrue(ok);assertEquals(1,a);}"),
            json!(["conditional_execution"])
        );
        assert_eq!(
            signals(src, "@Test void check(){assertEquals(2,a);assertTrue(ok);}"),
            json!(["assertion_changed"])
        );
        assert_eq!(signals(src, ""), json!(["test_removed"]));
    }
}

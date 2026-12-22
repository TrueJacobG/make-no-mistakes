//! Candidate-only source experiments. All edits live in memory and disposable snapshots.
use crate::{Snapshot, test_signals};
use serde_json::{Value, json};
use tree_sitter::{Node, Parser};

type Measurement = (Value, Vec<(u64, u64)>);
type Outcome<T> = Result<T, &'static str>;

pub fn clean(summary: &Value) -> bool {
    summary["run"].as_u64().unwrap_or(0) > 0
        && summary["failed"] == 0
        && summary["ignored"] == 0
        && summary["assumptions_failed"] == 0
        && ["failed_containers", "skipped_containers"]
            .iter()
            .all(|k| summary.get(*k).is_none_or(|v| v == 0))
}

pub(crate) fn walk(
    n: Node<'_>,
    depth: usize,
    visit: &mut impl FnMut(Node<'_>) -> Outcome<bool>,
) -> Outcome<()> {
    if depth > 128 {
        return Err("source nesting limit");
    }
    if visit(n)? {
        let mut cursor = n.walk();
        for child in n.named_children(&mut cursor) {
            walk(child, depth + 1, visit)?;
        }
    }
    Ok(())
}

pub(crate) fn statement<'a>(n: Node<'_>, src: &'a str) -> Option<(&'a str, usize)> {
    if n.kind() != "expression_statement" {
        return None;
    }
    let mut expr = n.named_child(0)?;
    while expr.kind() == "method_invocation" {
        let name = &src[expr.child_by_field_name("name")?.byte_range()];
        if test_signals::recognized(name) && name != "fail" {
            return Some((name, expr.id()));
        }
        expr = expr.child_by_field_name("object")?;
    }
    None
}

fn instrument(parser: &mut Parser, tests: &mut Snapshot) -> Outcome<Vec<Value>> {
    let mut sites = Vec::new();
    for (path, src) in &mut tests.tests {
        let tree = parser
            .parse(src.as_str(), None)
            .ok_or("cannot parse tests")?;
        if tree.root_node().has_error() {
            return Err("invalid test syntax");
        }
        let mut edited = String::new();
        let mut start = 0;
        walk(tree.root_node(), 0, &mut |node| {
            let Some((name, _)) = statement(node, src) else {
                return Ok(true);
            };
            let id = sites.len();
            if id >= 4096 {
                return Err("too many assertion statements");
            }
            let pos = node.start_position();
            sites.push(json!({"id":id,"path":path,"line":pos.row+1,"byte_column":pos.column+1,"call":name}));
            edited.push_str(&src[start..node.start_byte()]);
            edited.push_str("try { ");
            edited.push_str(&src[node.byte_range()]);
            edited.push_str(&format!(" mnm.pilot.Trace.passed({id}); }} catch(java.lang.AssertionError mnmCaught{id}) {{ mnm.pilot.Trace.failed({id}); throw mnmCaught{id}; }}"));
            start = node.end_byte();
            Ok(false)
        })?;
        edited.push_str(&src[start..]);
        *src = edited;
    }
    Ok(sites)
}

/// What an operator is changed to, for the operators MNM changes.
fn flip(from: &str) -> Option<&'static str> {
    Some(match from {
        "<" => "<=",
        "<=" => "<",
        ">" => ">=",
        ">=" => ">",
        "==" => "!=",
        "!=" => "==",
        "+" => "-",
        "-" => "+",
        "*" => "/",
        "/" => "*",
        _ => return None,
    })
}

/// One operator in the source that can be changed.
pub(crate) struct Site {
    pub offset: usize,
    pub line: usize,
    pub from: String,
    pub to: &'static str,
}

/// The operators MNM can change inside one range of one production file, comparisons first.
pub(crate) fn within(
    snapshot: &Snapshot,
    path: &str,
    range: std::ops::Range<usize>,
    limit: usize,
) -> Outcome<Vec<Site>> {
    let src = snapshot.main.get(path).ok_or("missing source")?;
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .map_err(|_| "parser unavailable")?;
    let tree = parser
        .parse(src, None)
        .ok_or("cannot parse production source")?;
    if tree.root_node().has_error() {
        return Err("invalid production syntax");
    }
    let mut sites = Vec::new();
    walk(tree.root_node(), 0, &mut |node| {
        if node.kind() == "binary_expression"
            && let Some(op) = node.child_by_field_name("operator")
            && range.contains(&op.start_byte())
            && let Some(to) = flip(&src[op.byte_range()])
        {
            sites.push(Site {
                offset: op.start_byte(),
                line: op.start_position().row + 1,
                from: src[op.byte_range()].to_owned(),
                to,
            });
        }
        Ok(true)
    })?;
    let arithmetic = |site: &Site| matches!(site.from.as_str(), "+" | "-" | "*" | "/");
    sites.sort_by_key(|site| (arithmetic(site), site.offset));
    sites.truncate(limit);
    Ok(sites)
}

impl Site {
    /// The file with this operator changed, spaced as the experiments do.
    pub(crate) fn apply(&self, source: &str) -> String {
        let mut changed = source.to_owned();
        changed.replace_range(
            self.offset..self.offset + self.from.len(),
            &format!(" {} ", self.to),
        );
        changed
    }
}

struct Edit<'a> {
    path: &'a str,
    offset: usize,
    line: usize,
    column: usize,
    from: &'a str,
    to: &'static str,
}

fn plan<'a>(
    parser: &mut Parser,
    snapshot: &'a Snapshot,
    limit: usize,
) -> Outcome<(Vec<Edit<'a>>, usize)> {
    let mut comparisons = Vec::new();
    let mut arithmetic = Vec::new();
    let mut total = 0;
    for (path, src) in &snapshot.main {
        if src.len() > 1_000_000 {
            return Err("production file too large for mutation");
        }
        let tree = parser
            .parse(src, None)
            .ok_or("cannot parse production source")?;
        if tree.root_node().has_error() {
            return Err("invalid production syntax");
        }
        walk(tree.root_node(), 0, &mut |node| {
            if node.kind() == "binary_expression"
                && let Some(op) = node.child_by_field_name("operator")
            {
                let from = &src[op.byte_range()];
                let Some(to) = flip(from) else {
                    return Ok(true);
                };
                total += 1;
                let edits = if matches!(from, "+" | "-" | "*" | "/") {
                    &mut arithmetic
                } else {
                    &mut comparisons
                };
                if edits.len() < limit {
                    let pos = op.start_position();
                    edits.push(Edit {
                        path,
                        offset: op.start_byte(),
                        line: pos.row + 1,
                        column: pos.column + 1,
                        from,
                        to,
                    });
                }
            }
            Ok(true)
        })?;
    }
    comparisons.extend(arithmetic);
    comparisons.sort_by_key(|e| (matches!(e.from, "+" | "-" | "*" | "/"), e.path, e.offset));
    comparisons.truncate(limit);
    Ok((comparisons, total))
}

pub fn measure(
    candidate: &Snapshot,
    limit: usize,
    baseline: &Value,
    mut run: impl FnMut(&Snapshot, &Snapshot, usize) -> Option<Measurement>,
) -> Outcome<Value> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .map_err(|_| "parser unavailable")?;
    let mut tests = candidate.clone();
    let mut sites = instrument(&mut parser, &mut tests)?;
    let observed = run(candidate, &tests, sites.len()).ok_or("assertion instrumentation failed")?;
    if &observed.0 != baseline || run(candidate, &tests, sites.len()).as_ref() != Some(&observed) {
        return Err("instrumented controls disagree");
    }
    let recognized: usize = candidate
        .tests
        .values()
        .map(|src| {
            test_signals::count(src)
                .calls
                .into_iter()
                .filter(|(name, _)| name != "fail" && name != "@Test(expected)")
                .map(|(_, n)| n)
                .sum::<usize>()
        })
        .sum();
    let mut review = recognized != sites.len();
    for (site, (completed, failed)) in sites.iter_mut().zip(&observed.1) {
        site["completed"] = json!(completed);
        site["assertion_errors"] = json!(failed);
        review |= *completed == 0 || *failed != 0;
    }
    let (edits, total) = if limit == 0 {
        (Vec::new(), 0)
    } else {
        plan(&mut parser, candidate, limit)?
    };
    let mut rows = Vec::new();
    let mut inconclusive = sites.is_empty() || (limit > 0 && edits.is_empty());
    for edit in edits {
        let mut mutant = candidate.clone();
        let source = mutant.main.get_mut(edit.path).ok_or("missing source")?;
        source.replace_range(
            edit.offset..edit.offset + edit.from.len(),
            &format!(" {} ", edit.to),
        );
        let mut row = json!({"path":edit.path,"line":edit.line,"byte_column":edit.column,"from":edit.from,"to":edit.to});
        let first = run(&mutant, &tests, sites.len());
        let outcome = match first {
            Some(result) if run(&mutant, &tests, sites.len()).as_ref() == Some(&result) => {
                let (summary, trace) = result;
                let errors: Vec<_> = trace
                    .iter()
                    .enumerate()
                    .filter(|(i, (_, n))| *n > observed.1[*i].1)
                    .map(|(i, _)| i)
                    .collect();
                row["failed_assertions"] = json!(errors);
                row["failed_tests"] = summary["failed"].clone();
                let mut comparable = summary.clone();
                comparable["failed"] = json!(0);
                if &comparable != baseline {
                    "inconclusive"
                } else if summary["failed"] != 0 {
                    "killed"
                } else {
                    "survived"
                }
            }
            _ => "inconclusive",
        };
        row["outcome"] = json!(outcome);
        review |= outcome == "survived";
        inconclusive |= outcome == "inconclusive";
        rows.push(row);
    }
    Ok(
        json!({"scope":"candidate","assertions":sites,"recognized_calls":recognized,"mutants":rows,
        "eligible_operators":total,"truncated":rows.len()<total,"review_required":review,
        "inconclusive":inconclusive,"controls":2}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Snapshot {
        Snapshot {
            rev: "fixture".into(),
            main: [(
                "A.java".into(),
                "class A {int f(int x,int y){return x-++y;} }".into(),
            )]
            .into(),
            tests: [(
                "T.java".into(),
                "class T { @Test void test(){ assertEquals(1,x); } }".into(),
            )]
            .into(),
        }
    }
    #[test]
    fn keeps_unary_tokens_and_rejects_disagreement() {
        let src = fixture();
        let baseline = json!({"run":1,"failed":0});
        let mut attempts = 0;
        let r = measure(&src, 1, &baseline, |production, _, _| {
            let mut summary = baseline.clone();
            if production.main != src.main {
                assert!(production.main["A.java"].contains("x + ++y"));
                attempts += 1;
                if attempts == 1 {
                    summary["failed"] = json!(1)
                }
            }
            Some((summary, vec![(1, 0)]))
        })
        .unwrap();
        assert_eq!(r["mutants"][0]["outcome"], "inconclusive");
        assert_eq!(r["inconclusive"], true);
    }
    #[test]
    fn trace_only_never_mutates_and_detects_untraced_calls() {
        let mut src = fixture();
        src.tests.insert(
            "Other.java".into(),
            "class Other { void check(){ var e=assertThrows(E.class, this::go); } }".into(),
        );
        let baseline = json!({"run":1,"failed":0});
        let r = measure(&src, 0, &baseline, |production, _, _| {
            assert_eq!(production.main, src.main);
            Some((baseline.clone(), vec![(1, 0)]))
        })
        .unwrap();
        assert_eq!(r["recognized_calls"], 2);
        assert_eq!(r["review_required"], true);
        assert_eq!(r["mutants"], json!([]));
    }
}

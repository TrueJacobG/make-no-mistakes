//! Checks that the test a decision names protects it. The test has to pass on the code as it is,
//! has to fail when the decided method's operators are changed, and has to fail when the result
//! changes at each expected input alone. The working copy and its tests are never edited.
use crate::{
    Result, Snapshot, decisions, experiment, fetch, junit,
    junit::Engine,
    questions, sandbox,
    snapshot::{self, Scope},
};
use serde_json::{Value, json};
use std::{fs, ops::Range, path::PathBuf};
use tree_sitter::{Node, Parser};

/// Operators changed per decision. Each change explores the whole project again.
const MUTANTS: usize = 8;
const COPY_LIMIT: u64 = 64_000_000;

/// What the report says about one decision's test. A failure to check is never a pass.
pub fn check(root: &str, record: &Value) -> Value {
    let mut examples = record["expected"].as_array().into_iter().flatten();
    if examples.any(|example| example.get("before").is_some()) {
        let reason = "a protecting test cannot be judged for a decision with earlier calls";
        return json!({"state":"not_checked","reason":reason});
    }
    match run(root, record) {
        Ok(found) => found,
        Err(error) => {
            let reason: String = error.to_string().chars().take(300).collect();
            json!({"state":"not_checked","reason":reason})
        }
    }
}

/// The type as the source writes it: no package, no type arguments, and `...` as `[]`.
fn written(text: &str) -> String {
    let mut plain = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            c if depth == 0 && !c.is_whitespace() => plain.push(c),
            _ => {}
        }
    }
    simple(&plain.replace("...", "[]"))
}

/// A type name without its package, or the constants an enum was listed with.
fn simple(name: &str) -> String {
    let name = name.split('=').next().unwrap_or_default();
    let (base, dimensions) = name.split_at(name.find('[').unwrap_or(name.len()));
    let base = base.rsplit(['.', '$']).next().unwrap_or_default();
    format!("{base}{dimensions}")
}

/// The one method a decision is about.
struct Found {
    path: String,
    /// The bytes of its body, braces included.
    body: Range<usize>,
    /// The names of its parameters.
    names: Vec<String>,
    /// Its return type as the source writes it.
    returns: String,
}

/// A parameter's type, compared as written, and its name.
fn parameter(node: Node<'_>, text: &str) -> Option<(String, String)> {
    let source = |n: Node<'_>| text[n.byte_range()].to_owned();
    match node.kind() {
        "formal_parameter" => Some((
            written(&source(node.child_by_field_name("type")?)),
            source(node.child_by_field_name("name")?),
        )),
        "spread_parameter" => {
            let mut cursor = node.walk();
            let parts = node.named_children(&mut cursor).collect::<Vec<_>>();
            let kind = parts.iter().find(|p| p.kind() != "modifiers")?;
            let named = parts.iter().find(|p| p.kind() == "variable_declarator")?;
            let name = source(named.child_by_field_name("name")?);
            Some((format!("{}[]", written(&source(*kind))), name))
        }
        _ => None,
    }
}

fn find_method(source: &Snapshot, record: &Value) -> Result<Found> {
    let key = record["method"].as_str().unwrap_or_default();
    let member = key.split('(').next().unwrap_or_default();
    let (class, name) = member.rsplit_once('.').ok_or("the method has no class")?;
    if name == "<init>" || class.contains('$') {
        return Err("constructors and nested classes are not changed yet".into());
    }
    let path = format!("src/main/java/{}.java", class.replace('.', "/"));
    let text = source
        .main
        .get(&path)
        .ok_or("the method's class is not in src/main/java")?;
    let given = record["parameters"].as_array().into_iter().flatten();
    let skip = record["constructor_parameters"].as_u64().unwrap_or(0) as usize;
    let types = given
        .skip(skip)
        .map(|t| simple(t.as_str().unwrap_or_default()))
        .collect::<Vec<_>>();

    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .map_err(|_| "parser unavailable")?;
    let tree = parser.parse(text, None).ok_or("cannot parse the source")?;
    let mut found: Vec<Option<Found>> = Vec::new();
    let mut visit = |node: Node<'_>| {
        if node.kind() == "method_declaration"
            && node
                .child_by_field_name("name")
                .is_some_and(|n| &text[n.byte_range()] == name)
            && let Some(parameters) = node.child_by_field_name("parameters")
        {
            let mut cursor = parameters.walk();
            let declared = parameters
                .named_children(&mut cursor)
                .filter_map(|p| parameter(p, text))
                .collect::<Vec<_>>();
            if declared.iter().map(|d| &d.0).eq(types.iter()) {
                let returns = node.child_by_field_name("type");
                found.push(node.child_by_field_name("body").map(|body| Found {
                    path: path.clone(),
                    body: body.byte_range(),
                    names: declared.into_iter().map(|d| d.1).collect(),
                    returns: returns.map_or_else(String::new, |t| text[t.byte_range()].to_owned()),
                }));
            }
        }
        Ok(true)
    };
    experiment::walk(tree.root_node(), 0, &mut visit)?;
    let count = found.len();
    match found.pop() {
        Some(Some(method)) if count == 1 => Ok(method),
        Some(None) if count == 1 => Err("the method has no body".into()),
        None => Err("the method was not found in its class".into()),
        _ => Err("several methods of that name take these types".into()),
    }
}

/// A Java string literal for the text.
fn literal(text: &str) -> String {
    let mut out = String::from("\"");
    for unit in text.encode_utf16() {
        match unit {
            0x22 => out.push_str("\\\""),
            0x5c => out.push_str("\\\\"),
            0x20..=0x7e => out.push(char::from(unit as u8)),
            0..=0xff => out.push_str(&format!("\\{unit:03o}")),
            _ => out.push_str(&format!("\\u{unit:04x}")),
        }
    }
    out.push('"');
    out
}

/// Java that is true when the parameter has this value. Nothing for a value MNM cannot write.
fn equals(name: &str, spec: &str, value: &Value) -> Option<String> {
    if value.is_null() {
        return Some(format!("{name} == null"));
    }
    let code = || value.as_str()?.encode_utf16().next();
    let decimal = || match value.as_str() {
        Some(text) => Some(literal(text)),
        None => value.as_f64().map(|n| format!("\"{n:?}\"")),
    };
    let boxed = |test: String| format!("{name} != null && {test}");
    // A float is compared as a float, however many digits the decision was written with.
    let same = |of: &str, number: String| {
        let parsed = format!("java.lang.Double.parseDouble({number})");
        if spec.to_ascii_lowercase().ends_with("float") {
            format!("java.lang.Float.compare({of}, (float) {parsed}) == 0")
        } else {
            format!("java.lang.Double.compare({of}, {parsed}) == 0")
        }
    };
    Some(match spec {
        "byte" | "short" | "int" | "long" => format!("{name} == {}L", value.as_i64()?),
        "java.lang.Byte" | "java.lang.Short" | "java.lang.Integer" | "java.lang.Long" => {
            boxed(format!("{name}.longValue() == {}L", value.as_i64()?))
        }
        "boolean" => format!("{name} == {}", value.as_bool()?),
        "java.lang.Boolean" => boxed(format!("{name}.booleanValue() == {}", value.as_bool()?)),
        "char" => format!("{name} == (char) {}", code()?),
        "java.lang.Character" => boxed(format!("{name}.charValue() == (char) {}", code()?)),
        "float" | "double" => same(name, decimal()?),
        "java.lang.Float" | "java.lang.Double" => {
            let method = if spec.ends_with("Float") {
                "floatValue"
            } else {
                "doubleValue"
            };
            boxed(same(&format!("{name}.{method}()"), decimal()?))
        }
        "java.lang.String" => format!("{}.equals({name})", literal(value.as_str()?)),
        // A test may write the same amount with another number of places.
        "java.math.BigDecimal" => boxed(format!(
            "{name}.compareTo(new java.math.BigDecimal({})) == 0",
            literal(value.as_str()?)
        )),
        "java.time.LocalDate"
        | "java.time.LocalDateTime"
        | "java.time.Instant"
        | "java.time.YearMonth" => {
            format!("{spec}.parse({}).equals({name})", literal(value.as_str()?))
        }
        "byte[]" => {
            let bytes = value.as_array()?.iter().map(Value::as_i64);
            let bytes = bytes.collect::<Option<Vec<_>>>()?;
            let bytes = bytes.iter().map(i64::to_string).collect::<Vec<_>>();
            let bytes = bytes.join(", ");
            format!("java.util.Arrays.equals({name}, new byte[] {{{bytes}}})")
        }
        _ if spec.contains('=') => boxed(format!(
            "{name}.name().equals({})",
            literal(value.as_str()?)
        )),
        _ => return None,
    })
}

/// A statement that returns something other than what the example expects.
fn instead(declared: &str, example: &Value) -> Option<String> {
    // MNM cannot write another object that differs only in what the example says.
    if example["returns"]["type"] == "object" {
        return None;
    }
    let thrown = example.get("throws").is_some();
    let expected = example["returns"]["value"].as_str().unwrap_or_default();
    let number = i32::from(expected.parse::<f64>() == Ok(0.0));
    let value = match written(declared).as_str() {
        // Nothing to assert on but the exception.
        "void" => return thrown.then(|| "return;".to_owned()),
        "byte" | "Byte" => format!("(byte) {number}"),
        "short" | "Short" => format!("(short) {number}"),
        "int" | "Integer" => number.to_string(),
        "long" | "Long" => format!("{number}L"),
        "float" | "Float" => format!("{number}f"),
        "double" | "Double" => format!("{number}d"),
        "boolean" | "Boolean" => (expected != "true").to_string(),
        "char" | "Character" => if expected == "a" { "'b'" } else { "'a'" }.to_owned(),
        "String" => if expected == "mnm" {
            "\"other\""
        } else {
            "\"mnm\""
        }
        .to_owned(),
        _ if thrown => "null".to_owned(),
        // Amounts no program means to return.
        "BigDecimal" => "new java.math.BigDecimal(\"-987654321.5\")".to_owned(),
        time @ ("LocalDate" | "LocalDateTime" | "Instant") => format!("java.time.{time}.MIN"),
        "YearMonth" => "java.time.YearMonth.of(-999_999_999, 1)".to_owned(),
        // Otherwise an enum, the only other type a decision can expect.
        _ => {
            let constant = literal(expected.rsplit('.').next().unwrap_or_default());
            format!(
                "java.util.Arrays.stream({declared}.values())\
                 .filter(c -> !c.name().equals({constant})).findFirst().orElse(null)"
            )
        }
    };
    Some(format!("return {value};"))
}

/// The file changed so that the method gives another result for this expected input, and only
/// for it. Nothing when MNM cannot write that change.
fn only_at(source: &str, method: &Found, record: &Value, example: &Value) -> Option<String> {
    // A constructor argument is not visible here, so the change could reach other objects.
    if record["constructor_parameters"].as_u64().unwrap_or(0) != 0 {
        return None;
    }
    let types = record["parameters"].as_array()?;
    let input = example["input"].as_array()?;
    if types.len() != method.names.len() || input.len() != method.names.len() {
        return None;
    }
    let mut matching = vec!["true".to_owned()];
    for ((name, spec), value) in method.names.iter().zip(types).zip(input) {
        matching.push(format!("({})", equals(name, spec.as_str()?, value)?));
    }
    let guard = format!(
        " if ({}) {{ {} }} ",
        matching.join(" && "),
        instead(&method.returns, example)?
    );
    let mut changed = source.to_owned();
    changed.insert_str(method.body.start + 1, &guard);
    Some(changed)
}

/// Where a file of the project is, unless it or a folder on the way is a link.
fn inside(root: &str, entry: &str) -> Result<PathBuf> {
    let mut from = PathBuf::from(root);
    for part in entry.split('/') {
        from.push(part);
        if from.is_symlink() {
            return Err("refusing to copy a symlink".into());
        }
    }
    Ok(from)
}

/// A copy of the project that Git sees as a repository, with one production file changed. It is
/// outside the project, and nothing is added to its index, so no filter of the project runs.
fn disposable(root: &str, path: &str, text: &str) -> Result<tempfile::TempDir> {
    let dir = tempfile::tempdir()?;
    let listing = snapshot::git_bytes(
        root,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
        snapshot::LISTING_LIMIT,
    )?;
    let mut size = 0;
    for entry in listing.split(|b| *b == 0).filter(|e| !e.is_empty()) {
        let entry = std::str::from_utf8(entry)?;
        let mut parts = entry.split('/');
        if fetch::secret(entry) || parts.any(|p| matches!(p, "" | "." | ".." | ".git" | ".mnm")) {
            continue;
        }
        let from = inside(root, entry)?;
        if !from.is_file() {
            continue;
        }
        size += from.metadata()?.len();
        if size > COPY_LIMIT {
            return Err("the project is too large to copy".into());
        }
        let to = dir.path().join(entry);
        fs::create_dir_all(to.parent().ok_or("missing parent")?)?;
        fs::copy(&from, &to)?;
    }
    fs::write(dir.path().join(path), text)?;
    let here = dir.path().to_str().ok_or("the copy has no name")?;
    let git = |args: &[&str]| -> Result<()> {
        let done = snapshot::git_command(here).args(args).status()?;
        done.success()
            .then_some(())
            .ok_or_else(|| "git failed in the copy".into())
    };
    git(&["init", "--quiet"])?;
    git(&[
        "-c",
        "user.name=mnm",
        "-c",
        "user.email=mnm@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "--quiet",
        "--allow-empty",
        "--message",
        "copy",
    ])?;
    Ok(dir)
}

fn passes(summary: &Value) -> bool {
    summary["run"] == 1 && experiment::clean(summary)
}

fn fails(summary: &Value) -> bool {
    summary["run"] == 1 && summary["failed"] != 0
}

/// The named test and what it takes to run it.
struct Test {
    engine: Engine,
    jar: Vec<u8>,
    image: String,
    only: String,
}

impl Test {
    /// Runs it twice. A test that answers differently on the same code proves nothing.
    fn run(&self, production: &Snapshot, tests: &Snapshot) -> Result<Value> {
        let once = || -> Result<Value> {
            let only = Some(self.only.as_str());
            let ran = junit::run(
                self.engine,
                &self.jar,
                production,
                tests,
                &self.image,
                0,
                only,
            )?;
            Ok(ran.0)
        };
        let first = once()?;
        if once()? != first {
            return Err("the test gives different results on the same code".into());
        }
        Ok(first)
    }
}

fn run(root: &str, record: &Value) -> Result<Value> {
    let Some((path, method)) = decisions::linked(record)? else {
        return Ok(json!({"state":"no_test"}));
    };
    let head = snapshot::git(root, &["rev-parse", "--verify", "HEAD"])?;
    let source = Snapshot::working(root, head.trim(), Scope::Check)?;
    let text = source
        .tests
        .get(&path)
        .ok_or("the test file is not among the project's test sources")?;
    let engine = if text.contains("org.junit.jupiter") {
        Engine::Five
    } else if text.contains("org.junit.") {
        Engine::Four
    } else {
        return Err("the test uses neither JUnit 4 nor JUnit 5".into());
    };
    let jar = match engine {
        Engine::Five => junit::platform()?,
        Engine::Four => Vec::new(),
    };
    let class = path
        .strip_prefix("src/test/java/")
        .and_then(|p| p.strip_suffix(".java"))
        .ok_or("the test is not under src/test/java")?
        .replace('/', ".");
    let test = Test {
        engine,
        jar,
        image: sandbox::image()?,
        only: format!("{class}#{method}"),
    };

    let baseline = test.run(&source, &source)?;
    if baseline["run"] == 0 {
        return Err("the named test did not run: it is missing or ignored".into());
    }
    if !experiment::clean(&baseline) {
        return Ok(
            json!({"state":"failing","reason":"the test does not pass on the code as it is"}),
        );
    }
    if !passes(&baseline) {
        return Err("the name runs several tests, so it does not name one".into());
    }

    let decided = find_method(&source, record)?;
    let mut sites = experiment::within(&source, &decided.path, decided.body.clone(), MUTANTS + 1)?;
    let limited = sites.len() > MUTANTS;
    sites.truncate(MUTANTS);
    if sites.is_empty() {
        let reason = "the decided method has no operator MNM can change";
        return Ok(json!({"state":"unconfirmed","reason":reason}));
    }
    let original = &source.main[&decided.path];
    let changed_to = |text: String| {
        let mut mutant = source.clone();
        mutant.main.insert(decided.path.clone(), text);
        mutant
    };
    let mut tried = Tried {
        limited,
        ..Tried::default()
    };
    let mut rows = Vec::new();
    for site in &sites {
        let changed = site.apply(original);
        let mut row = json!({"path":decided.path,"line":site.line,"from":site.from,"to":site.to});
        // Does the change alter what the decision decided? The project is run again to see.
        let altered = disposable(root, &decided.path, &changed).and_then(|copy| {
            let here = copy.path().to_str().ok_or("the copy has no name")?;
            let (seen, why) = questions::observed(here)?;
            Ok(decisions::holds(record, &seen, &why))
        });
        match altered {
            Ok("violated") => {
                tried.altering += 1;
                row["alters_decision"] = json!(true);
                row["test"] = match test.run(&changed_to(changed), &source) {
                    Ok(summary) if fails(&summary) => json!("fails"),
                    Ok(summary) if passes(&summary) => {
                        tried.survived += 1;
                        json!("passes")
                    }
                    _ => {
                        tried.unknown += 1;
                        json!("not_run")
                    }
                };
            }
            Ok("satisfied") => row["alters_decision"] = json!(false),
            Ok(_) => {
                tried.unknown += 1;
                row["alters_decision"] = json!(null);
                row["reason"] = json!("the decision could not be run on the changed code");
            }
            Err(error) => {
                tried.unknown += 1;
                row["alters_decision"] = json!(null);
                let reason: String = error.to_string().chars().take(200).collect();
                row["reason"] = json!(reason);
            }
        }
        rows.push(row);
    }

    // An operator can change many results at once. Each expected input also has to be changed
    // alone, or the test may never have looked at it.
    let mut inputs = Vec::new();
    if verdict(&tried).0 == "protecting" {
        for example in record["expected"].as_array().into_iter().flatten() {
            let outcome = match only_at(original, &decided, record, example) {
                None => {
                    tried.unreachable += 1;
                    "not_possible"
                }
                Some(changed) => match test.run(&changed_to(changed), &source) {
                    Ok(summary) if fails(&summary) => "fails",
                    Ok(summary) if passes(&summary) => {
                        tried.survived += 1;
                        "passes"
                    }
                    _ => {
                        tried.unknown += 1;
                        "not_run"
                    }
                },
            };
            inputs.push(json!({"input":example["input"],"test":outcome}));
        }
    }
    let (state, reason) = verdict(&tried);
    Ok(
        json!({"state":state,"reason":reason,"test":test.only,"mutants":rows,
        "at_each_input":inputs}),
    )
}

/// What the changes showed.
#[derive(Default)]
struct Tried {
    /// Operator changes that altered the decided behavior.
    altering: usize,
    /// Changes of the decided behavior that the test still passed on.
    survived: usize,
    /// Changes that could not be judged or tested.
    unknown: usize,
    /// The method has more operators than were tried.
    limited: bool,
    /// Expected inputs whose result MNM cannot change alone.
    unreachable: usize,
}

/// `protecting` only when every change was tested and each one that mattered was caught.
fn verdict(tried: &Tried) -> (&'static str, &'static str) {
    if tried.survived > 0 {
        (
            "not_protecting",
            "a change to the decided result left the test passing",
        )
    } else if tried.altering == 0 {
        let reason = if tried.unknown > 0 || tried.limited {
            "no change was shown to alter the decided result, and some were not run"
        } else {
            "no available change alters the decided result"
        };
        ("unconfirmed", reason)
    } else if tried.unknown > 0 {
        (
            "not_checked",
            "some changes to the decided result could not be tested",
        )
    } else if tried.limited {
        (
            "not_checked",
            "the method has more operators than MNM tries",
        )
    } else if tried.unreachable > 0 {
        (
            "unconfirmed",
            "MNM cannot change the result for some expected input alone",
        )
    } else {
        (
            "protecting",
            "the test fails when the decided result changes",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(text: &str) -> Snapshot {
        Snapshot {
            rev: "fixture".into(),
            main: [("src/main/java/demo/A.java".to_owned(), text.to_owned())].into(),
            tests: Default::default(),
        }
    }

    fn decision(method: &str, parameters: Value) -> Value {
        json!({"method":method,"parameters":parameters,"constructor_parameters":0})
    }

    #[test]
    fn protection_needs_every_change_tested_and_every_input_reached() {
        let with = |change: fn(&mut Tried)| {
            let mut tried = Tried {
                altering: 1,
                ..Tried::default()
            };
            change(&mut tried);
            verdict(&tried).0
        };
        assert_eq!(with(|_| {}), "protecting");
        assert_eq!(with(|t| t.survived = 1), "not_protecting");
        assert_eq!(with(|t| t.unreachable = 1), "unconfirmed");
        assert_eq!(with(|t| t.limited = true), "not_checked");
        assert_eq!(with(|t| t.unknown = 1), "not_checked");
        assert_eq!(with(|t| t.altering = 0), "unconfirmed");
    }

    #[test]
    fn types_are_compared_as_the_source_writes_them() {
        assert_eq!(written("java.util.List<String>"), "List");
        assert_eq!(written("Map<String, List<Integer>>[]"), "Map[]");
        assert_eq!(written("int..."), "int[]");
        assert_eq!(simple("demo.Color=RED|GREEN"), "Color");
        assert_eq!(simple("java.lang.String[]"), "String[]");
        assert_eq!(simple("demo.Outer$Inner"), "Inner");
    }

    #[test]
    fn the_decided_method_is_found_by_name_and_types() {
        let source = snapshot(
            "package demo; class A { int f(int x) { return x > 1 ? 1 : 2; } \
             int f(String s, final int... rest) { return 0; } \
             int g(java.util.List<String> l) { return 3; } }",
        );
        let text = &source.main["src/main/java/demo/A.java"];
        let body = |method: &str, parameters: Value| {
            let found = find_method(&source, &decision(method, parameters));
            found.map(|found| (text[found.body].to_owned(), found.names, found.returns))
        };
        let first = body("demo.A.f(int)", json!(["int"])).unwrap();
        assert!(first.0.contains("x > 1"));
        assert_eq!((first.1, first.2), (vec!["x".to_owned()], "int".to_owned()));
        let spread = body(
            "demo.A.f(java.lang.String,int[])",
            json!(["java.lang.String", "int[]"]),
        )
        .unwrap();
        assert_eq!(spread.1, ["s", "rest"]);
        assert!(body("demo.A.g(java.util.List)", json!(["java.util.List"])).is_ok());
        assert!(body("demo.A.f(long)", json!(["long"])).is_err());
        assert!(body("demo.A.<init>()", json!([])).is_err());
        assert!(body("demo.B.f(int)", json!(["int"])).is_err());
    }

    #[test]
    fn one_input_can_be_changed_alone() {
        let code = "package demo; class A { static String f(int n, boolean b) { return \"x\"; } }";
        let source = snapshot(code);
        let record = decision("demo.A.f(int,boolean)", json!(["int", "boolean"]));
        let found = find_method(&source, &record).unwrap();
        let example =
            json!({"input":[-1,true],"returns":{"type":"java.lang.String","value":"mnm"}});
        let changed = only_at(code, &found, &record, &example).unwrap();
        assert!(
            changed
                .contains("{ if (true && (n == -1L) && (b == true)) { return \"other\"; }  return"),
            "{changed}"
        );
        // With constructor arguments the change could not be kept to one input.
        let mut built = record.clone();
        built["constructor_parameters"] = json!(1);
        assert!(only_at(code, &found, &built, &example).is_none());
    }

    #[test]
    fn values_are_written_as_java() {
        assert_eq!(
            literal("a\"\\\n\u{e9}\u{1F600}"),
            r#""a\"\\\012\351\ud83d\ude00""#
        );
        let written = |spec: &str, value: Value| equals("p", spec, &value);
        assert_eq!(
            written("java.lang.String", Value::Null).unwrap(),
            "p == null"
        );
        assert_eq!(
            written("java.lang.Long", json!(2)).unwrap(),
            "p != null && p.longValue() == 2L"
        );
        assert_eq!(written("char", json!("a")).unwrap(), "p == (char) 97");
        assert_eq!(
            written("demo.C=RED|BLUE", json!("RED")).unwrap(),
            "p != null && p.name().equals(\"RED\")"
        );
        assert!(
            written("double", json!(1e300))
                .unwrap()
                .contains("\"1e300\"")
        );
        assert!(written("java.nio.ByteBuffer", json!([1])).is_none());
        assert!(
            written("float", json!(1.1))
                .unwrap()
                .starts_with("java.lang.Float.compare(p, (float) ")
        );
        assert!(
            written("java.lang.Float", json!(1.1))
                .unwrap()
                .contains("Float.compare(p.floatValue(), (float) ")
        );

        let returns = |value: &str| json!({"returns":{"value":value}});
        assert_eq!(instead("int", &returns("0")).unwrap(), "return 1;");
        assert_eq!(instead("Long", &returns("5")).unwrap(), "return 0L;");
        assert_eq!(
            instead("boolean", &returns("true")).unwrap(),
            "return false;"
        );
        assert_eq!(instead("int", &json!({"throws":"E"})).unwrap(), "return 0;");
        assert!(instead("void", &returns("")).is_none());
        assert!(
            instead("Color", &returns("demo.Color.RED"))
                .unwrap()
                .contains("Color.values()).filter(c -> !c.name().equals(\"RED\"))")
        );
    }
}

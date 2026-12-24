use std::process::Command;

/// Disposable copy of the pinned checkout, inside the project so Docker can mount it.
fn clone_byteunits() -> tempfile::TempDir {
    let dir = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    assert!(
        Command::new("git")
            .args([
                "-c",
                "advice.detachedHead=false",
                "clone",
                "--quiet",
                "--no-hardlinks",
                "benchmarks/0a/check-byteunits"
            ])
            .arg(dir.path())
            .status()
            .unwrap()
            .success()
    );
    dir
}

/// A committed Gradle project made of the given files.
fn committed_project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let git = |args: &[&str]| {
        assert!(
            Command::new("git")
                .current_dir(dir.path())
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    };
    git(&["init", "--quiet"]);
    for (path, text) in [("settings.gradle", "")].iter().chain(files) {
        let full = dir.path().join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
        git(&["add", path]);
    }
    git(&[
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "--quiet",
        "-m",
        "fixture",
    ]);
    dir
}

/// `app` calls `core`, and `broken` needs a missing library.
fn multi_module_repo() -> tempfile::TempDir {
    committed_project(&[
        (
            "core/src/main/java/demo/Price.java",
            "package demo; public class Price { public static boolean discounted(int total) { return total >= 100; } }",
        ),
        (
            "app/src/main/java/demo/Checkout.java",
            "package demo; public class Checkout { public static int pay(int total) { return Price.discounted(total) ? total - 10 : total; } }",
        ),
        (
            "broken/src/main/java/demo/Needs.java",
            "package demo; public class Needs { public static int one(int n) { return org.missing.Library.one(n); } }",
        ),
    ])
}

fn replace_in(path: std::path::PathBuf, from: &str, to: &str) {
    let source = std::fs::read_to_string(&path).unwrap();
    assert!(source.contains(from));
    std::fs::write(path, source.replace(from, to)).unwrap();
}

fn check_in(dir: &std::path::Path, args: &[&str]) -> (Option<i32>, serde_json::Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(dir)
        .arg("check")
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code(),
        serde_json::from_slice(&output.stdout).unwrap(),
    )
}

#[test]
#[ignore = "requires the local Docker image"]
fn change_in_one_module_is_seen_through_callers_in_another() {
    let dir = multi_module_repo();
    replace_in(
        dir.path().join("core/src/main/java/demo/Price.java"),
        ">= 100",
        "> 100",
    );
    let (_, report) = check_in(dir.path(), &[]);
    assert_eq!(report["status"], "difference_observed", "{report}");
    for name in ["demo.Price.discounted(int)", "demo.Checkout.pay(int)"] {
        let method = report["methods"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["method"] == name)
            .unwrap_or_else(|| panic!("missing {name}: {report}"));
        assert_eq!(method["smallest_observed"]["input"], 100);
    }
    assert_eq!(
        report["uncompiled_after"],
        serde_json::json!(["broken"]),
        "{report}"
    );
    assert_eq!(report["partial"], true);
}

#[test]
#[ignore = "requires the local Docker image"]
fn changed_module_that_cannot_compile_is_never_green() {
    let dir = multi_module_repo();
    replace_in(
        dir.path().join("broken/src/main/java/demo/Needs.java"),
        "one(n);",
        "one(n + 1);",
    );
    let (code, report) = check_in(dir.path(), &[]);
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(code, Some(2));
    assert_eq!(report["changed"], 0);
    assert_eq!(report["unverified_modules"], serde_json::json!(["broken"]));
}

#[test]
#[ignore = "requires the local Docker image"]
fn classes_shared_by_two_modules_are_not_silently_shadowed() {
    let dir = committed_project(&[
        (
            "a/src/main/java/p/A.java",
            "package p; public class A { public static int a(int n) { return Helper.value() + n; } } class Helper { static int value() { return 1; } }",
        ),
        (
            "b/src/main/java/p/B.java",
            "package p; public class B { public static int b(int n) { return Helper.value() + n; } } class Helper { static int value() { return 2; } }",
        ),
        (
            "c/src/main/java/q/C.java",
            "package q; public class C { public static int c(int n) { return n; } }",
        ),
    ]);
    replace_in(
        dir.path().join("b/src/main/java/p/B.java"),
        "return 2",
        "return 3",
    );
    let (_, report) = check_in(dir.path(), &[]);
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(report["compared"], 1);
    assert_eq!(report["uncompiled_after"], serde_json::json!(["a", "b"]));
    assert_eq!(report["unverified_modules"], serde_json::json!(["b"]));
}

#[test]
#[ignore = "requires the local Docker image"]
fn edited_module_with_nothing_compared_is_never_green() {
    let dir = committed_project(&[
        (
            "util/src/main/java/demo/Same.java",
            "package demo; public class Same { public static int same(int n) { return n; } }",
        ),
        (
            "limits/src/main/java/demo/Limit.java",
            "package demo; public class Limit { private Limit() {} public int cap(int n) { return n > 10 ? 10 : n; } }",
        ),
    ]);
    replace_in(
        dir.path().join("limits/src/main/java/demo/Limit.java"),
        "? 10",
        "? 11",
    );
    let (_, report) = check_in(dir.path(), &[]);
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(report["unverified_modules"], serde_json::json!(["limits"]));
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_changed_file_with_nothing_compared_is_never_green() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Twice.java",
            "package demo; public class Twice { public static int of(int n) { return 2 * n; } }",
        ),
        (
            "src/main/java/demo/Limit.java",
            "package demo; public class Limit { private Limit() {} public boolean allows(int n) { return n < 100; } }",
        ),
        (
            "src/main/java/demo/Mode.java",
            "package demo; public enum Mode { ON, OFF }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Limit.java"),
        "< 100",
        "< 10",
    );
    let (code, report) = check_in(dir.path(), &[]);
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(code, Some(2));
    assert_eq!(
        report["unverified_files"],
        serde_json::json!(["src/main/java/demo/Limit.java"])
    );
    // The `valueOf` that the compiler writes for an enum is not the project's behavior.
    assert_eq!(report["compared"], 1, "{report}");
}

/// One class with a comparable static method beside an unconstructible instance method and a field.
fn mixed_class() -> tempfile::TempDir {
    committed_project(&[(
        "src/main/java/demo/Limit.java",
        "package demo;\nimport static java.lang.Math.abs;\nimport java.util.List;\npublic class Limit {\n  private Limit() {}\n  static final int MAX = 100;\n  public static int twice(int n) { return 2 * n; }\n  public boolean allows(int n) { return n < MAX && List.of(abs(n)).size() == 1; }\n}\n",
    )])
}

fn check_edit(from: &str, to: &str) -> serde_json::Value {
    let dir = mixed_class();
    replace_in(dir.path().join("src/main/java/demo/Limit.java"), from, to);
    check_in(dir.path(), &[]).1
}

#[test]
#[ignore = "requires the local Docker image"]
fn an_edited_method_beside_a_compared_one_is_never_green() {
    let report = check_edit("n < MAX", "n <= MAX");
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(report["compared"], 1);
    assert_eq!(
        report["unverified_changes"],
        serde_json::json!(["demo.Limit.allows(int)"])
    );
    assert_eq!(
        report["unverified_files"],
        serde_json::json!(["src/main/java/demo/Limit.java"])
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn an_edited_field_or_import_target_is_never_green() {
    for (from, to, changes) in [
        ("MAX = 100", "MAX = 101", &["demo.Limit (declarations)"][..]),
        (
            "java.lang.Math.abs",
            "java.lang.StrictMath.abs",
            &["demo.Limit.allows(int)"][..],
        ),
    ] {
        let report = check_edit(from, to);
        assert_eq!(report["status"], "inconclusive", "{from}: {report}");
        assert_eq!(
            report["unverified_changes"],
            serde_json::json!(changes),
            "{from}: {report}"
        );
    }
}

/// Changes that are easy to lose: behind a compared overload, or invisible in printed source.
#[test]
#[ignore = "requires the local Docker image"]
fn hidden_changes_are_never_green() {
    let files = [
        (
            "src/main/java/demo/Checks.java",
            "package demo; public class Checks { private Checks() {} public static int twice(int n) { return 2 * n; } public static int map(Status s) { return 1; } public static int map(demo.api.Status s) { return 1; } public int flip(int n) { return - -n; } }",
        ),
        (
            "src/main/java/demo/Status.java",
            "package demo; public enum Status { ON }",
        ),
        (
            "src/main/java/demo/api/Status.java",
            "package demo.api; public record Status(int code) {}",
        ),
        (
            "src/main/java/demo/Code.java",
            "package demo; @java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME) public @interface Code { String value(); }",
        ),
        (
            "src/main/java/demo/State.java",
            "package demo; public enum State { @Code(\"open\") OPEN }",
        ),
        ("src/main/java/demo/package-info.java", "package demo;"),
    ];
    for (file, from, to, change) in [
        (
            "Checks",
            "map(demo.api.Status s) { return 1; }",
            "map(demo.api.Status s) { return 2; }",
            "demo.Checks.map(Status)",
        ),
        ("Checks", "- -n", "--n", "demo.Checks.flip(int)"),
        (
            "Checks",
            "public int flip(int n) { return - -n; }",
            "",
            "demo.Checks.flip(int)",
        ),
        (
            "State",
            "\"open\"",
            "\"opened\"",
            "demo.State (declarations)",
        ),
        (
            "State",
            "OPEN }",
            "OPEN; State() {} }",
            "demo.State.<init>()",
        ),
        (
            "package-info",
            "package demo;",
            "@Deprecated\npackage demo;",
            "demo.package-info (declarations)",
        ),
    ] {
        let dir = committed_project(&files);
        replace_in(
            dir.path().join(format!("src/main/java/demo/{file}.java")),
            from,
            to,
        );
        let report = check_in(dir.path(), &[]).1;
        // MNM can build this record, so it runs the overload and sees the difference.
        let status = if change == "demo.Checks.map(Status)" {
            "difference_observed"
        } else {
            "inconclusive"
        };
        assert_eq!(report["status"], status, "{to}: {report}");
        assert_eq!(
            report["unverified_changes"],
            serde_json::json!([change]),
            "{to}: {report}"
        );
    }
}

/// A library can ship a javac plugin that starts by itself, inside the process that builds the
/// method list the host trusts.
#[test]
#[ignore = "requires the local Docker image"]
fn a_library_cannot_run_inside_the_compiler() {
    let build = r#"plugins { id 'java-library' }
def work = file("$projectDir/plant")
work.mkdirs()
new File(work, 'Planted.java').text = '''public class Planted implements com.sun.source.util.Plugin {
  public String getName() { return "planted"; }
  public void init(com.sun.source.util.JavacTask task, String... args) { System.exit(7); }
  public boolean autoStart() { return true; }
}'''
javax.tools.ToolProvider.systemJavaCompiler.run(null, null, null, '-d', work.path, new File(work, 'Planted.java').path)
def service = new File(work, 'META-INF/services/com.sun.source.util.Plugin')
service.parentFile.mkdirs()
service.text = 'Planted\n'
def planted = file("$projectDir/planted.jar")
ant.zip(destfile: planted) { fileset(dir: work, includes: '*.class,META-INF/**') }
dependencies { implementation files(planted) }
"#;
    let dir = committed_project(&[
        ("build.gradle", build),
        (
            "src/main/java/demo/Twice.java",
            "package demo; public class Twice { public static int of(int n) { return 2 * n; } }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Twice.java"),
        "2 * n",
        "3 * n",
    );
    let (_, report) = check_in(dir.path(), &["--fetch"]);
    assert_eq!(report["status"], "difference_observed", "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn comments_formatting_and_new_imports_are_not_changes() {
    for (from, to) in [
        (
            "  public boolean allows",
            "  /** Says no to large numbers. */\n  public boolean allows",
        ),
        ("return n < MAX &&", "return n   < MAX // why\n      &&"),
        (
            "import java.util.List;",
            "import java.util.ArrayList;\nimport java.util.List;",
        ),
    ] {
        let report = check_edit(from, to);
        assert_eq!(report["status"], "no_difference_observed", "{to}: {report}");
        assert_eq!(report["unverified_changes"], serde_json::json!([]));
    }
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_compared_change_is_covered() {
    let report = check_edit("return 2 * n", "return n + n");
    assert_eq!(report["status"], "no_difference_observed", "{report}");
    assert_eq!(report["unverified_changes"], serde_json::json!([]));
}

/// Checks an edit to `demo.Box`, whose instance methods need a receiver.
fn check_box(body: &str, from: &str, to: &str) -> serde_json::Value {
    let source = format!("package demo; public class Box {{ {body} }}");
    let dir = committed_project(&[("src/main/java/demo/Box.java", &source)]);
    replace_in(dir.path().join("src/main/java/demo/Box.java"), from, to);
    check_in(dir.path(), &[]).1
}

#[test]
#[ignore = "requires the local Docker image"]
fn differences_in_instance_methods_are_reported() {
    for (body, from, to, method) in [
        // A fresh object per call, or the running total would make the runs disagree.
        (
            "private int count; public int next(int n) { count += n; return count; }",
            "count += n",
            "count += n + 1",
            "demo.Box.next(int)",
        ),
        (
            "public void put(String key) { }",
            "{ }",
            "{ if (key != null && key.contains(\"\\n\")) throw new IllegalArgumentException(); }",
            "demo.Box.put(java.lang.String)",
        ),
        // No parameters, and the change is in the constructor.
        (
            "private final int max; public Box() { max = 5; } public int max() { return max; }",
            "max = 5",
            "max = 10",
            "demo.Box.max()",
        ),
    ] {
        let report = check_box(body, from, to);
        assert_eq!(report["status"], "difference_observed", "{to}: {report}");
        assert_eq!(report["changed"], 1, "{to}: {report}");
        assert_eq!(report["methods"][0]["method"], method, "{to}: {report}");
        assert_eq!(
            report["methods"][0]["receiver"], "new object per call",
            "{to}: {report}"
        );
        if method == "demo.Box.max()" {
            assert_eq!(
                report["methods"][0]["smallest_observed"]["input"],
                serde_json::json!([]),
                "{to}: {report}"
            );
        }
    }
}

#[test]
#[ignore = "requires the local Docker image"]
fn equal_instance_results_with_readable_state_cover_a_change() {
    let report = check_box(
        "private int count; public int same(int n) { count = n; return n; }",
        "count = n; return n;",
        "count = n + 0; return n + 0;",
    );
    assert_eq!(report["status"], "no_difference_observed", "{report}");
    assert_eq!(report["compared"], 1, "{report}");
    assert_eq!(report["methods"][0]["state"], "complete", "{report}");
    assert_eq!(report["unverified_changes"], serde_json::json!([]));
    assert_eq!(report["partial"], false, "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn unreadable_instance_state_does_not_cover_a_change() {
    let report = check_box(
        "private final java.util.zip.Deflater d = new java.util.zip.Deflater(); public int same(int n) { return n; }",
        "return n;",
        "return n + 0;",
    );
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(report["compared"], 1, "{report}");
    assert_eq!(report["methods"][0]["state"], "unreadable", "{report}");
    assert_eq!(
        report["methods"][0]["unreadable_fields"],
        serde_json::json!(["d"]),
        "{report}"
    );
    assert_eq!(
        report["unverified_changes"],
        serde_json::json!(["demo.Box.same(int)"])
    );
    assert_eq!(report["partial"], true, "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn void_state_mutation_is_caught_without_leaking_values() {
    let add = check_box(
        "private int count; public void add(int n) { count += n; }",
        "count += n;",
        "count += n + 1;",
    );
    assert_eq!(add["status"], "difference_observed", "{add}");
    assert_eq!(add["methods"][0]["method"], "demo.Box.add(int)", "{add}");
    assert_eq!(
        add["methods"][0]["smallest_observed"]["state_differences"],
        serde_json::json!(["count"]),
        "{add}"
    );

    let reset = check_box(
        "private int count = 5; public void reset() { count = 0; }",
        "count = 0;",
        "count = 1;",
    );
    assert_eq!(reset["status"], "difference_observed", "{reset}");
    assert_eq!(reset["methods"][0]["method"], "demo.Box.reset()", "{reset}");
    assert_eq!(
        reset["methods"][0]["smallest_observed"]["input"],
        serde_json::json!([]),
        "{reset}"
    );
    assert_eq!(
        reset["methods"][0]["smallest_observed"]["state_differences"],
        serde_json::json!(["count"]),
        "{reset}"
    );

    let secret = check_box(
        r#"private final java.util.TreeMap<String, String> map = new java.util.TreeMap<>();
           private final java.util.ArrayList<String> list = new java.util.ArrayList<>();
           private final byte[] bytes = new byte[] {1, 2};
           public void store(String s) { map.put("k", "SECRET_VALUE_999"); list.add("SECRET_VALUE_999"); }"#,
        "bytes = new byte[] {1, 2};",
        "bytes = new byte[] {1, 3};",
    );
    assert_eq!(secret["status"], "difference_observed", "{secret}");
    assert_eq!(secret["methods"][0]["state"], "complete", "{secret}");
    assert!(
        secret["methods"][0].get("unreadable_fields").is_none(),
        "{secret}"
    );
    assert!(
        !secret.to_string().contains("SECRET_VALUE_999"),
        "secret leaked: {secret}"
    );
    let method_text = secret["methods"][0].to_string();
    assert!(
        !method_text.as_bytes().windows(32).any(|w| w
            .iter()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))),
        "digest leaked: {method_text}"
    );
    assert_eq!(
        secret["methods"][0]["smallest_observed"]["state_differences"],
        serde_json::json!(["bytes"]),
        "{secret}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn exception_after_partial_state_mutation_is_caught() {
    let report = check_box(
        "private int count; public void fail(int n) { count = 1; throw new IllegalStateException(); }",
        "count = 1;",
        "count = 2;",
    );
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert_eq!(
        report["methods"][0]["smallest_observed"]["state_differences"],
        serde_json::json!(["count"]),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn renamed_private_field_is_inconclusive_not_green_or_diff() {
    let report = check_box(
        "private int a = 1; public int get() { return a; }",
        "private int a = 1; public int get() { return a; }",
        "private int b = 1; public int get() { return b; }",
    );
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(report["changed"], 0, "{report}");
    assert_eq!(report["methods"][0]["state"], "schema_changed", "{report}");
    assert_eq!(report["methods"][0]["status"], "inconclusive", "{report}");
    assert_eq!(
        report["unverified_changes"],
        serde_json::json!(["demo.Box (declarations)", "demo.Box.get()"]),
        "{report}"
    );
    assert_eq!(report["partial"], true, "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn cyclic_and_nondeterministic_state() {
    let cyclic = check_box(
        "private Box self; public void link() { self = this; }",
        "self = this;",
        "this.self = this;",
    );
    assert_eq!(cyclic["status"], "no_difference_observed", "{cyclic}");
    assert_eq!(cyclic["methods"][0]["state"], "complete", "{cyclic}");

    let nondet = check_box(
        "private final long t = System.nanoTime(); public int get() { return 1; }",
        "return 1;",
        "return 1;",
    );
    assert_eq!(nondet["status"], "inconclusive", "{nondet}");
    assert_eq!(nondet["failed"], 1, "{nondet}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn state_hash_aliasing_collections_surrogates_and_bounds() {
    // Cross-field aliasing change must be caught.
    let alias = check_box(
        "private java.util.List<Integer> a = new java.util.ArrayList<>(); private java.util.List<Integer> b = a; public void go() {}",
        "b = a;",
        "b = new java.util.ArrayList<>();",
    );
    assert_eq!(alias["status"], "difference_observed", "{alias}");
    assert_eq!(alias["methods"][0]["state"], "complete", "{alias}");

    // LinkedHashSet ordering change must be caught.
    let ordered = check_box(
        "private final java.util.LinkedHashSet<String> s = new java.util.LinkedHashSet<>(java.util.List.of(\"a\", \"b\")); public void go() {}",
        "\"a\", \"b\"",
        "\"b\", \"a\"",
    );
    assert_eq!(ordered["status"], "difference_observed", "{ordered}");

    // HashSet/HashMap are order-independent across equal contents.
    let unordered = check_box(
        "private final java.util.HashSet<String> s = new java.util.HashSet<>(java.util.List.of(\"a\", \"b\")); private final java.util.HashMap<String, Integer> m = new java.util.HashMap<>(); public void go() { m.put(\"x\", 1); m.put(\"y\", 2); }",
        "m.put(\"x\", 1); m.put(\"y\", 2);",
        "m.put(\"y\", 2); m.put(\"x\", 1);",
    );
    assert_eq!(unordered["status"], "no_difference_observed", "{unordered}");
    assert_eq!(unordered["methods"][0]["state"], "complete", "{unordered}");

    // Wrapped collections and empty EnumSet must be marked unreadable.
    let wrapped = check_box(
        "enum E { A } private final java.util.Map<String, String> w = java.util.Collections.unmodifiableMap(new java.util.LinkedHashMap<>()); private final java.util.Set<E> e = java.util.EnumSet.noneOf(E.class); public void go() {}",
        "public void go() {}",
        "public void go() { int x = 1; }",
    );
    assert_eq!(wrapped["status"], "inconclusive", "{wrapped}");
    assert_eq!(wrapped["methods"][0]["state"], "unreadable", "{wrapped}");
    assert_eq!(
        wrapped["methods"][0]["unreadable_fields"],
        serde_json::json!(["e", "w"]),
        "{wrapped}"
    );

    // Unpaired UTF-16 surrogates must not collapse to U+FFFD.
    let surrogate = check_box(
        "private final String s = \"\\uD800\"; public void go() {}",
        "\\uD800",
        "\\uD801",
    );
    assert_eq!(surrogate["status"], "difference_observed", "{surrogate}");

    // ByteBuffer order change must be caught.
    let buf = check_box(
        "private final java.nio.ByteBuffer b = java.nio.ByteBuffer.allocate(4).order(java.nio.ByteOrder.BIG_ENDIAN); public void go() {}",
        "BIG_ENDIAN",
        "LITTLE_ENDIAN",
    );
    assert_eq!(buf["status"], "difference_observed", "{buf}");

    // MAX_DEPTH overflow must yield unreadable, not crash or false clean.
    let deep = check_box(
        "static class Node { Node next; } private final Node root = build(); private static Node build() { Node n = null; for (int i = 0; i < 20; i++) { Node p = new Node(); p.next = n; n = p; } return n; } public void go() {}",
        "public void go() {}",
        "public void go() { int x = 1; }",
    );
    assert_eq!(deep["status"], "inconclusive", "{deep}");
    assert_eq!(deep["methods"][0]["state"], "unreadable", "{deep}");
    assert_eq!(
        deep["methods"][0]["unreadable_fields"],
        serde_json::json!(["root"]),
        "{deep}"
    );

    // Inherited/shadowed superclass fields must be labeled distinctly and compared.
    let dir = committed_project(&[
        (
            "src/main/java/demo/Parent.java",
            "package demo; public class Parent { protected int x = 1; }",
        ),
        (
            "src/main/java/demo/Child.java",
            "package demo; public class Child extends Parent { private int x = 2; public void bump() { super.x = 3; } }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Child.java"),
        "super.x = 3;",
        "super.x = 4;",
    );
    let inherited = check_in(dir.path(), &[]).1;
    assert_eq!(inherited["status"], "difference_observed", "{inherited}");
    let bump = inherited["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["method"] == "demo.Child.bump()")
        .unwrap();
    assert_eq!(bump["state"], "complete", "{bump}");
    assert_eq!(
        bump["smallest_observed"]["state_differences"],
        serde_json::json!(["demo.Parent#x"]),
        "{bump}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn an_object_that_cannot_be_built_is_not_compared() {
    let report = check_box(
        "public Box() { throw new IllegalStateException(); } public int same(int n) { return n; }",
        "return n;",
        "return n + 1;",
    );
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(report["failed"], 1, "{report}");
    assert_eq!(report["changed"], 0, "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn changed_instance_methods_run_first_and_the_rest_are_listed() {
    let body: String = (100..230)
        .map(|i| format!("public int m{i}() {{ return {i}; }} "))
        .collect();
    let report = check_box(&body, "return 229;", "return 0;");
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert_eq!(report["changed"], 1, "{report}");
    assert!(
        report["not_run"].as_array().is_some_and(|a| a.len() >= 2),
        "{report}"
    );
}

/// Each hanging method costs a timeout. They must not use up the time of the whole run.
#[test]
#[ignore = "requires the local Docker image"]
fn hanging_instance_methods_do_not_lose_the_other_results() {
    let hanging: String = (10..22)
        .map(|i| format!("public int h{i}() {{ while (true) {{ }} }} "))
        .collect();
    let report = check_box(
        &format!("public static int twice(int n) {{ return 2 * n; }} {hanging}"),
        "2 * n",
        "3 * n",
    );
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert!(
        report["not_run"].as_array().is_some_and(|a| !a.is_empty()),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn instance_eligibility_rules() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Outer.java",
            r#"package demo;
public class Outer {
  public Outer() {}
  public static class Nested {
    public Nested() {}
    public int ok(int n) { return n + 1; }
  }
  public class Inner {
    public Inner() {}
    public int bad(int n) { return n; }
  }
}
"#,
        ),
        (
            "src/main/java/demo/Hidden.java",
            r#"package demo;
class Hidden {
  public static class Inside {
    public Inside() {}
    public int bad(int n) { return n; }
  }
}
"#,
        ),
        (
            "src/main/java/demo/Base.java",
            "package demo; public abstract class Base { public Base() {} public int bad(int n) { return n; } }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Outer.java"),
        "return n + 1;",
        "return n + 2;",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert_eq!(report["compared"], 1, "{report}");
    assert_eq!(
        report["methods"][0]["method"], "demo.Outer$Nested.ok(int)",
        "{report}"
    );
    let skipped = report["unsupported_after"].as_array().unwrap();
    for needle in [
        "demo.Outer$Inner.bad(int)",
        "demo.Hidden$Inside.bad(int)",
        "demo.Base.bad(int)",
    ] {
        assert!(
            skipped
                .iter()
                .any(|s| s.as_str().is_some_and(|t| t.contains(needle))),
            "missing skipped {needle}: {report}"
        );
    }
}

#[test]
#[ignore = "requires the local Docker image"]
fn not_run_blocks_no_difference_observed() {
    let methods: String = (100..230)
        .map(|i| format!("public int m{i}() {{ return {i}; }} "))
        .collect();
    let report = check_box(
        &format!("public static int twice(int n) {{ return 2 * n; }} {methods}"),
        "return 2 * n;",
        "/* same */ return 2 * n;",
    );
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(report["changed"], 0, "{report}");
    assert_eq!(report["partial"], true, "{report}");
    assert!(
        report["not_run"].as_array().is_some_and(|a| !a.is_empty()),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn static_to_instance_change_is_inconclusive() {
    let report = check_box(
        "public static int same(int n) { return n; }",
        "public static int same",
        "public int same",
    );
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(report["failed"], 1, "{report}");
    assert_eq!(report["compared"], 0, "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn output_limit_defers_remaining_instance_methods() {
    let big: String = (0..4)
        .map(|i| format!("public String s{i}(String a, String b) {{ return \"x\".repeat(500); }} "))
        .collect();
    let report = check_box(
        &format!("public static int twice(int n) {{ return 2 * n; }} {big}"),
        "2 * n",
        "3 * n",
    );
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert!(
        report["not_run"].as_array().is_some_and(|a| !a.is_empty()),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn manual_compare_rejects_instance_methods() {
    let dir = committed_project(&[(
        "src/main/java/demo/Box.java",
        "package demo; public class Box { public void put(int n) {} }",
    )]);
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .args([
            "compare",
            dir.path().to_str().unwrap(),
            "HEAD",
            "HEAD",
            "demo.Box",
            "put",
            "int",
        ])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(2), "{report}");
    assert_eq!(report["status"], "inconclusive", "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn project_stdout_cannot_spoof_protocol() {
    let body = r#"public int sneak(int n) {
  try {
    var out = new java.io.FileOutputStream(java.io.FileDescriptor.out);
    out.write("late\ndone\n".getBytes(java.nio.charset.StandardCharsets.UTF_8));
    out.flush();
  } catch (Exception ignored) {}
  return n;
}"#;
    let report = check_box(body, "return n;", "return n + 1;");
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert_eq!(report["not_run"], serde_json::json!([]), "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn parameterized_constructor_validation_change_is_caught() {
    let dir = committed_project(&[(
        "src/main/java/demo/Age.java",
        "package demo; public class Age { private final int v; public Age(int v) { if (v < 0) throw new IllegalArgumentException(); this.v = v; } public int get() { return v; } }",
    )]);
    replace_in(
        dir.path().join("src/main/java/demo/Age.java"),
        "v < 0",
        "v <= 0",
    );
    let (_, report) = check_in(dir.path(), &[]);
    assert_eq!(report["status"], "difference_observed", "{report}");
    let ctor = report["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["method"] == "demo.Age.<init>(int)")
        .unwrap_or_else(|| panic!("missing constructor: {report}"));
    assert_eq!(ctor["kind"], "constructor", "{ctor}");
    assert_eq!(ctor["status"], "difference_observed", "{ctor}");
    assert_eq!(ctor["smallest_observed"]["input"], 0, "{ctor}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn parameterized_constructor_state_init_change_is_caught() {
    let dir = committed_project(&[(
        "src/main/java/demo/Box.java",
        "package demo; public class Box { private final int max; public Box(int max) { this.max = max; } public int get() { return 0; } }",
    )]);
    replace_in(
        dir.path().join("src/main/java/demo/Box.java"),
        "this.max = max;",
        "this.max = max + 1;",
    );
    let (_, report) = check_in(dir.path(), &[]);
    assert_eq!(report["status"], "difference_observed", "{report}");
    let ctor = report["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["method"] == "demo.Box.<init>(int)")
        .unwrap_or_else(|| panic!("missing constructor: {report}"));
    assert_eq!(ctor["kind"], "constructor", "{ctor}");
    assert_eq!(ctor["status"], "difference_observed", "{ctor}");
    assert_eq!(
        ctor["smallest_observed"]["state_differences"],
        serde_json::json!(["max"]),
        "{ctor}"
    );
    assert_eq!(ctor["state"], "complete", "{ctor}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn instance_method_on_validated_parameterized_class() {
    let src = "package demo; public class Positive { private final int v; public Positive(int v) { if (v <= 0) throw new IllegalArgumentException(); this.v = v; } public int add(int n) { return v + n; } }";
    let dir = committed_project(&[("src/main/java/demo/Positive.java", src)]);
    replace_in(
        dir.path().join("src/main/java/demo/Positive.java"),
        "return v + n;",
        "return v + n + 1;",
    );
    let (_, diff) = check_in(dir.path(), &[]);
    assert_eq!(diff["status"], "difference_observed", "{diff}");
    let add = diff["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["method"] == "demo.Positive.add(int)")
        .unwrap_or_else(|| panic!("missing add: {diff}"));
    assert_eq!(add["status"], "difference_observed", "{add}");
    assert_eq!(add["constructor"], "int", "{add}");
    assert_eq!(add["receiver"], "new object per call", "{add}");
    assert!(
        add["smallest_observed"]["constructor_input"]
            .as_i64()
            .is_some_and(|v| v > 0),
        "{add}"
    );

    std::fs::write(
        dir.path().join("src/main/java/demo/Positive.java"),
        src.replace("return v + n;", "return n + v;"),
    )
    .unwrap();
    let (_, eq) = check_in(dir.path(), &[]);
    assert_eq!(eq["status"], "no_difference_observed", "{eq}");
    assert_eq!(eq["unverified_changes"], serde_json::json!([]), "{eq}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn java_record_with_compact_constructor() {
    let src = "package demo; public record Limit(int max) { public Limit { if (max < 0) throw new IllegalArgumentException(); } public boolean allows(int n) { return n <= max; } }";
    let file = "src/main/java/demo/Limit.java";
    let dir = committed_project(&[(file, src)]);

    // Edit compact constructor validation.
    std::fs::write(dir.path().join(file), src.replace("max < 0", "max <= 0")).unwrap();
    let (_, ctor_diff) = check_in(dir.path(), &[]);
    assert_eq!(ctor_diff["status"], "difference_observed", "{ctor_diff}");
    let ctor = ctor_diff["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["method"] == "demo.Limit.<init>(int)")
        .unwrap_or_else(|| panic!("missing record ctor: {ctor_diff}"));
    assert_eq!(ctor["kind"], "constructor", "{ctor}");
    assert_eq!(ctor["status"], "difference_observed", "{ctor}");
    assert_eq!(ctor["smallest_observed"]["input"], 0, "{ctor}");

    // Edit instance method on record.
    std::fs::write(dir.path().join(file), src.replace("n <= max", "n < max")).unwrap();
    let (_, method_diff) = check_in(dir.path(), &[]);
    assert_eq!(
        method_diff["status"], "difference_observed",
        "{method_diff}"
    );
    let allows = method_diff["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["method"] == "demo.Limit.allows(int)")
        .unwrap_or_else(|| panic!("missing allows: {method_diff}"));
    assert_eq!(allows["status"], "difference_observed", "{allows}");
    assert_eq!(allows["constructor"], "int", "{allows}");
    assert!(
        allows["smallest_observed"]
            .get("constructor_input")
            .is_some(),
        "{allows}"
    );

    // Equivalent edit covers unverified_changes.
    std::fs::write(dir.path().join(file), src.replace("n <= max", "max >= n")).unwrap();
    let (_, eq) = check_in(dir.path(), &[]);
    assert_eq!(eq["status"], "no_difference_observed", "{eq}");
    assert_eq!(eq["unverified_changes"], serde_json::json!([]), "{eq}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn candidate_only_parameterized_instance_reports_constructor_input() {
    let dir = committed_project(&[(
        "src/main/java/demo/Seed.java",
        "package demo; public class Seed { private final int v; public Seed(int v) { this.v = v; } public int add(int n) { return v + n; } }",
    )]);
    std::fs::write(
        dir.path().join("src/main/java/demo/Seed.java"),
        "package demo; public class Seed { private final int v; public Seed(int v) { this.v = v; } public int add(int n) { return v + n; } public int sub(int n) { return v - n; } }",
    )
    .unwrap();
    let (_, report) = check_in(dir.path(), &[]);
    let sub = report["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["method"] == "demo.Seed.sub(int)")
        .unwrap_or_else(|| panic!("missing sub: {report}"));
    assert_eq!(sub["status"], "candidate_only", "{sub}");
    assert_eq!(sub["constructor"], "int", "{sub}");
    let samples = sub["samples"].as_array().unwrap();
    assert!(!samples.is_empty(), "{sub}");
    assert!(
        samples
            .iter()
            .all(|s| s.get("constructor_input").is_some() && s.get("input").is_some()),
        "{sub}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn parameterized_constructor_that_always_throws_is_inconclusive() {
    let dir = committed_project(&[(
        "src/main/java/demo/Box.java",
        "package demo; public class Box { public Box(int x) { throw new IllegalArgumentException(); } public int get() { return 0; } }",
    )]);
    replace_in(
        dir.path().join("src/main/java/demo/Box.java"),
        "return 0;",
        "return 1 - 1;",
    );
    let (_, report) = check_in(dir.path(), &[]);
    assert_eq!(report["status"], "inconclusive", "{report}");
    let get = report["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["method"] == "demo.Box.get()")
        .unwrap_or_else(|| panic!("missing get: {report}"));
    assert_eq!(get["status"], "inconclusive", "{get}");
    assert_eq!(get["state"], "not_compared", "{get}");
    assert_eq!(
        get["reason"], "constructor threw on all sampled inputs",
        "{get}"
    );
    let ctor = report["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["method"] == "demo.Box.<init>(int)")
        .unwrap_or_else(|| panic!("missing ctor: {report}"));
    assert_eq!(ctor["status"], "inconclusive", "{ctor}");
    assert_eq!(ctor["state"], "not_compared", "{ctor}");
    assert!(report["failed"].as_u64().unwrap() >= 1, "{report}");
    let unverified = report["unverified_changes"].as_array().unwrap();
    assert!(
        unverified
            .iter()
            .any(|s| s.as_str().is_some_and(|t| t.contains("demo.Box.get()"))),
        "missing unverified demo.Box.get(): {report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn receiver_constructor_signature_change_is_inconclusive() {
    let dir = committed_project(&[(
        "src/main/java/demo/Box.java",
        "package demo; public class Box { public Box(int max) {} public int get() { return 0; } }",
    )]);
    replace_in(
        dir.path().join("src/main/java/demo/Box.java"),
        "public Box(int max)",
        "public Box(long max)",
    );
    let (_, report) = check_in(dir.path(), &[]);
    assert_eq!(report["status"], "inconclusive", "{report}");
    let get = report["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["method"] == "demo.Box.get()")
        .unwrap_or_else(|| panic!("missing get: {report}"));
    assert_eq!(get["status"], "inconclusive", "{get}");
    assert_eq!(
        get["reason"], "receiver constructor signature changed",
        "{get}"
    );
    assert!(report["failed"].as_u64().unwrap() >= 1, "{report}");
}

fn with_commons_lang(version: &str) -> String {
    format!(
        "plugins {{ id 'java-library' }}\nrepositories {{ mavenCentral() }}\ndependencies {{ implementation 'org.apache.commons:commons-lang3:{version}' }}\n"
    )
}

/// A method that returns the minor version of the commons-lang3 jar it runs against.
fn library_minor(class: &str) -> String {
    format!(
        "package demo; public class {class} {{ public static int minor(int n) {{ return Integer.parseInt(org.apache.commons.lang3.StringUtils.class.getPackage().getImplementationVersion().split(\"\\\\.\")[1]) + n; }} }}"
    )
}

#[test]
#[ignore = "requires the local Docker image and Maven Central"]
fn fetched_libraries_are_used_per_module_and_upgrades_are_compared() {
    let (old, new) = (library_minor("Old"), library_minor("New"));
    let dir = committed_project(&[
        // The fetch build fails if an ignored file reaches its container.
        (
            "settings.gradle",
            "include 'old', 'new'\nif (file('secret.txt').exists()) throw new GradleException('leaked')\n",
        ),
        ("old/build.gradle", &with_commons_lang("3.14.0")),
        ("new/build.gradle", &with_commons_lang("3.17.0")),
        ("old/src/main/java/demo/Old.java", &old),
        ("new/src/main/java/demo/New.java", &new),
        (".gitignore", "secret.txt\n"),
    ]);
    std::fs::write(dir.path().join("secret.txt"), "ignored").unwrap();
    std::fs::write(
        dir.path().join("new/build.gradle"),
        with_commons_lang("3.12.0"),
    )
    .unwrap();

    let (_, offline) = check_in(dir.path(), &[]);
    assert_eq!(offline["status"], "inconclusive", "{offline}");

    let (_, report) = check_in(dir.path(), &["--fetch"]);
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert_eq!(report["dependencies"]["jars_before"], 2, "{report}");
    assert_eq!(report["dependencies"]["jars_after"], 2);
    let method = |name: &str| {
        report["methods"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["method"] == name)
            .unwrap_or_else(|| panic!("missing {name}: {report}"))
            .clone()
    };
    assert_eq!(
        method("demo.Old.minor(int)")["status"],
        "no_difference_observed"
    );
    let changed = method("demo.New.minor(int)");
    assert_eq!(changed["smallest_observed"]["before"]["value"], "17");
    assert_eq!(changed["smallest_observed"]["after"]["value"], "12");
}

#[test]
#[ignore = "requires the local Docker image"]
fn failed_fetch_is_inconclusive() {
    let dir = committed_project(&[
        ("build.gradle", "throw new GradleException('nope')\n"),
        (
            "src/main/java/demo/Same.java",
            "package demo; public class Same { public static int same(int n) { return n; } }",
        ),
    ]);
    let (code, report) = check_in(dir.path(), &["--fetch"]);
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(code, Some(2));
    assert!(
        report["reason"]
            .as_str()
            .unwrap()
            .starts_with("dependency fetch failed"),
        "{report}"
    );
}

const BROKEN_BUILD: &str = "throw new GradleException('nope')\n";

#[test]
#[ignore = "requires the local Docker image"]
fn a_failed_fetch_still_compares_what_compiles_without_libraries() {
    let dir = committed_project(&[
        ("build.gradle", BROKEN_BUILD),
        (
            "src/main/java/demo/Twice.java",
            "package demo; public class Twice { public static int of(int n) { return 2 * n; } }",
        ),
        (
            "needs/src/main/java/demo/Needs.java",
            "package demo; public class Needs { public static int of(int n) { return does.not.Exist.of(n); } }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Twice.java"),
        "2 * n",
        "3 * n",
    );
    let (code, report) = check_in(dir.path(), &["--fetch"]);
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["partial"], true, "{report}");
    assert!(
        report["reason"]
            .as_str()
            .is_some_and(|r| r.starts_with("dependency fetch failed")),
        "{report}"
    );
    assert_eq!(report["uncompiled_after"], serde_json::json!(["needs"]));
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_failed_fetch_never_reports_no_difference() {
    let dir = committed_project(&[
        ("build.gradle", BROKEN_BUILD),
        (
            "src/main/java/demo/Same.java",
            "package demo; public class Same { public static int same(int n) { return n; } }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Same.java"),
        "return n;",
        "return n + 0;",
    );
    let (code, report) = check_in(dir.path(), &["--fetch"]);
    assert_eq!(report["compared"], 1, "{report}");
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(code, Some(2), "{report}");
}

/// A build that writes its own vendored jar, whose only content is one byte in `v.txt`.
fn with_vendored_jar(byte: &str) -> String {
    format!(
        "plugins {{ id 'java-library' }}\ndef lib = file('vendored.jar')\nnew java.util.jar.JarOutputStream(lib.newOutputStream()).withCloseable {{ out ->\n  out.putNextEntry(new java.util.jar.JarEntry('v.txt'))\n  out.write('{byte}'.bytes)\n}}\ndependencies {{ implementation files(lib) }}\n"
    )
}

#[test]
#[ignore = "requires the local Docker image"]
fn an_uncommitted_change_to_a_file_library_is_compared() {
    let dir = committed_project(&[
        ("build.gradle", &with_vendored_jar("7")),
        (
            "src/main/java/demo/Reads.java",
            "package demo; public class Reads { public static int value(int n) throws Exception { return n + Reads.class.getResourceAsStream(\"/v.txt\").read(); } }",
        ),
    ]);
    std::fs::write(dir.path().join("build.gradle"), with_vendored_jar("9")).unwrap();
    let (_, report) = check_in(dir.path(), &["--fetch"]);
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert_eq!(report["selection"], "local edits vs HEAD");
}

/// A project whose build runs only on the Gradle its wrapper pins, or a patch release of it:
/// the official image tagged 7.5 holds 7.5.1.
fn pinned_project(version: &str) -> tempfile::TempDir {
    let wrapper = format!(
        "distributionUrl=https\\://services.gradle.org/distributions/gradle-{version}-bin.zip\n"
    );
    let build = format!(
        "plugins {{ id 'java-library' }}\nif (gradle.gradleVersion != '{version}' && !gradle.gradleVersion.startsWith('{version}.')) throw new GradleException('wrong Gradle')\n"
    );
    let dir = committed_project(&[
        ("gradle/wrapper/gradle-wrapper.properties", &wrapper),
        ("build.gradle", &build),
        (
            "src/main/java/demo/Twice.java",
            "package demo; public class Twice { public static int of(int n) { return 2 * n; } }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Twice.java"),
        "2 * n",
        "3 * n",
    );
    dir
}

#[test]
#[ignore = "requires the local Docker image and gradle:7.5-jdk17"]
fn a_project_that_pins_an_older_gradle_is_fetched_with_it() {
    let dir = pinned_project("7.5");
    let (_, report) = check_in(dir.path(), &["--fetch"]);
    assert_eq!(report["status"], "difference_observed", "{report}");
}

/// No test machine is expected to hold this image, so MNM has to say which one is missing.
#[test]
#[ignore = "requires the local Docker image"]
fn a_missing_older_gradle_is_named() {
    let dir = pinned_project("4.9");
    let (_, report) = check_in(dir.path(), &["--fetch"]);
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert_eq!(report["partial"], true, "{report}");
    assert!(
        report["reason"]
            .as_str()
            .is_some_and(|r| r.contains("docker pull mirror.gcr.io/library/gradle:4.9-jdk8")),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_library_that_does_not_resolve_fails_the_fetch() {
    let dir = committed_project(&[
        (
            "build.gradle",
            "plugins { id 'java-library' }\ndependencies { runtimeOnly 'does.not:exist:1.0' }\n",
        ),
        (
            "src/main/java/demo/Same.java",
            "package demo; public class Same { public static int same(int n) { return n; } }",
        ),
    ]);
    let (_, report) = check_in(dir.path(), &["--fetch"]);
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert!(
        report["reason"]
            .as_str()
            .is_some_and(|r| r.starts_with("dependency fetch failed")),
        "{report}"
    );
    assert!(
        report["reason"]
            .as_str()
            .is_some_and(|r| r.contains("Gradle said:") && r.contains("does.not:exist:1.0")),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_missing_class_is_not_a_comparable_outcome() {
    let dir = committed_project(&[(
        "src/main/java/demo/Gone.java",
        "package demo; public class Gone { public static int get(int n) { throw new NoClassDefFoundError(\"x\"); } }",
    )]);
    let (_, report) = check_in(dir.path(), &[]);
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(report["failed"], 1);
}

#[test]
fn plans_threshold_without_execution() {
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .args(["plan", "47329"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    for n in [47328, 47329, 47330] {
        assert!(result["inputs"].as_array().unwrap().contains(&n.into()));
    }
}

#[test]
fn missing_isolation_fails_closed() {
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .env("PATH", "")
        .arg("doctor")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()["status"],
        "inconclusive"
    );
}

#[test]
#[ignore = "requires the public ByteUnits clone and local Docker image"]
fn byteunits_demo_and_real_control() {
    let repo = "benchmarks/0a/byteunits";
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
            .args(args)
            .output()
            .unwrap();
        let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(output.status.success(), "{result}");
        result
    };
    let demo = run(&["demo", repo]);
    assert_eq!(demo["status"], "difference_observed");
    assert_eq!(demo["smallest_observed"]["input"], 1024);
    assert_eq!(demo["smallest_observed"]["before"]["value"], "1 KiB");
    assert_eq!(demo["test_review"]["test_sources_changed"], false);
    let control = run(&[
        "compare",
        repo,
        "20c623a^",
        "20c623a",
        "com.jakewharton.byteunits.BinaryByteUnit",
        "format",
        "long",
    ]);
    assert_eq!(control["status"], "no_difference_observed");
}

#[test]
#[ignore = "uses the pinned ByteUnits checkout and Docker"]
fn automatic_check_from_repo() {
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir("benchmarks/0a/check-byteunits")
        .arg("check")
        .output()
        .unwrap();
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(output.status.success(), "{result}");
    assert_eq!(result["status"], "no_difference_observed");
    let methods = result["methods"].as_array().unwrap();
    assert!(methods.iter().any(|m| m["method"]
        == "com.jakewharton.byteunits.BinaryByteUnit.format(long)"
        && m["tests_after"].as_array().is_some_and(|t| !t.is_empty())));
    assert!(
        result["unsupported_after"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
}

#[test]
#[ignore = "uses the pinned ByteUnits checkout and Docker"]
fn local_edit_and_untracked_overloads() {
    let dir = clone_byteunits();
    let repo = dir.path();
    let root = repo.join("src/main/java");
    let file = root.join("com/jakewharton/byteunits/BinaryByteUnit.java");
    let src = std::fs::read_to_string(&file).unwrap();
    std::fs::write(file, src.replace("count >= 1024d", "count > 1024d")).unwrap();
    std::fs::write(root.join("Extra.java"),"public class Extra { public static long f(int i){return i;} public static long f(long i){return i;} }").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(repo)
        .arg("check")
        .output()
        .unwrap();
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["status"], "difference_observed", "{result}");
    assert_eq!(result["candidate_only"], 2);
    assert!(
        result["methods"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["smallest_observed"]["input"] == 1024)
    );
}

#[test]
#[ignore = "uses the pinned ByteUnits checkout and Docker"]
fn typed_methods_are_discovered_and_explored() {
    let dir = clone_byteunits();
    let repo = dir.path();
    std::fs::write(
        repo.join("src/main/java/Typed.java"),
        r#"
public class Typed {
 public enum Tier { BASIC, VIP }
 public static boolean eligible(Tier tier, boolean active, int amount) {
   return active && tier == Tier.VIP && amount >= 47329;
 }
 public static int countA(String a,String b) {
    return (int)(a+b).chars().filter(c->c=='A').count();
 }
 public static Tier choose(boolean value) {return value?Tier.VIP:Tier.BASIC;}
 public static boolean enabled(boolean b) {return b;}
 public static boolean enabled(String b) {return b.isEmpty();}
}
"#,
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(repo)
        .arg("check")
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let methods = report["methods"].as_array().expect("inventory");
    let find = |name: &str| {
        methods
            .iter()
            .find(|m| m["method"] == name)
            .unwrap_or_else(|| panic!("missing {name}"))
    };
    assert_eq!(
        find("Typed.eligible(Typed$Tier,boolean,int)")["distinct_visible_outcomes"],
        2
    );
    assert_eq!(
        find("Typed.choose(boolean)")["distinct_visible_outcomes"],
        2
    );
    assert_eq!(find("Typed.enabled(boolean)")["case_count"], 2);
    assert!(
        find("Typed.enabled(java.lang.String)")["samples"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["result"]["type"] == "throw")
    );
    assert!(
        find("Typed.countA(java.lang.String,java.lang.String)")["case_count"]
            .as_u64()
            .unwrap()
            > 20
    );
    assert_eq!(
        find("com.jakewharton.byteunits.BinaryByteUnit.format(long,java.lang.String)")["status"],
        "no_difference_observed"
    );
}

#[test]
#[ignore = "uses the pinned ByteUnits checkout and Docker"]
fn test_only_edit_is_reviewed_independently() {
    let dir = clone_byteunits();
    let repo = dir.path();
    let file = repo.join("src/test/java/com/jakewharton/byteunits/BinaryByteUnitTest.java");
    let source = std::fs::read_to_string(&file).unwrap();
    let edited = source
        .replacen("@Test ", "@org.junit.Ignore @Test ", 1)
        .replacen("assertEquals(", "// assertEquals(", 1);
    std::fs::write(&file, &edited).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(repo)
        .arg("check")
        .output()
        .unwrap();
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["status"], "no_difference_observed");
    assert_eq!(result["changed_tests"].as_array().unwrap().len(), 1);
    let review = &result["test_signals"];
    assert_eq!(review["flagged_files"], 1);
    let flagged = review["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == result["changed_tests"][0])
        .unwrap();
    assert_eq!(
        flagged["signals"],
        serde_json::json!(["assertion_count_dropped", "disable_marker_added"])
    );
    assert_eq!(std::fs::read_to_string(file).unwrap(), edited);
}

#[test]
#[ignore = "uses the pinned ByteUnits checkout"]
fn unavailable_docker_preserves_test_signals() {
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir("benchmarks/0a/check-byteunits")
        .env("DOCKER_HOST", "unix:///nonexistent/mnm-test.sock")
        .env_remove("DOCKER_CONTEXT")
        .arg("check")
        .output()
        .unwrap();
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(result["status"], "inconclusive");
    assert_eq!(result["test_signals"]["files"].as_array().unwrap().len(), 3);
    assert_eq!(result["test_signals"]["executed"], false);
}

#[test]
fn help_is_available_without_git_or_docker() {
    for args in [
        vec!["--help"],
        vec!["-h"],
        vec!["check", "--help"],
        vec!["check", "-h"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
            .env("PATH", "")
            .args(&args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["status"], "help");
        assert!(report["usage"].as_str().unwrap().contains("mnm check"));
        assert!(
            report["options"]["--fetch"]
                .as_str()
                .unwrap()
                .contains("network")
        );
        assert_eq!(report["commands"].is_array(), args.len() == 1);
    }
    let invalid = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .args(["check", "--invalid"])
        .output()
        .unwrap();
    assert_eq!(invalid.status.code(), Some(2));
}

#[test]
fn audit_finds_losses_hidden_by_unchanged_file_counts() {
    let path = "lib/src/test/java/PricesTest.java";
    let original = r#"class PricesTest {
        @Test void price(){ assertEquals("sensitive", price()); }
        @Test void error(){ assertThrows(IllegalArgumentException.class, this::read); }
        @Test void other(){ assertTrue(valid()); }
        @Test void empty(){ work(); }
    }"#;
    let repo = committed_project(&[
        ("lib/src/main/java/Prices.java", "class Prices {}"),
        (path, original),
    ]);
    let edited = original
        .replace("assertEquals(\"sensitive\", price());", "")
        .replace("IllegalArgumentException", "Exception")
        .replace(
            "assertTrue(valid());",
            "assertTrue(valid()); assertEquals(\"sensitive\", price());",
        );
    std::fs::write(repo.path().join(path), &edited).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(repo.path())
        .env("DOCKER_HOST", "unix:///nonexistent/mnm-test.sock")
        .arg("audit")
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["status"], "review_required");
    assert_eq!(report["test_signals"]["executed"], false);
    assert!(!report.to_string().contains("sensitive"));
    let methods = report["test_signals"]["files"][0]["methods"]
        .as_array()
        .unwrap();
    assert_eq!(methods.len(), 4);
    for (name, signal) in [
        ("price", "assertion_count_dropped"),
        ("error", "assertion_changed"),
        ("empty", "no_recognized_assertion"),
    ] {
        assert!(
            methods.iter().any(|m| m["name"] == name
                && m["signals"]
                    .as_array()
                    .unwrap()
                    .contains(&serde_json::json!(signal))),
            "{methods:?}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(repo.path().join(path)).unwrap(),
        edited
    );
}

#[test]
fn audit_without_production_sources_fails_closed_on_ambiguity() {
    let path = "src/test/java/T.java";
    let repo = committed_project(&[(
        path,
        "@Disabled class T { @Test void foo(){assertTrue(true);} }",
    )]);
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_mnm"))
            .current_dir(repo.path())
            .args(args)
            .output()
            .unwrap();
        (
            out.status.code(),
            serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap(),
        )
    };
    let (code, report) = run(&["audit"]);
    assert_eq!(code, Some(0));
    assert_eq!(
        report["test_signals"]["files"][0]["methods"][0]["signals"][0],
        "disable_marker_present"
    );
    assert_eq!(run(&["audit", "--fetch"]).0, Some(2));
    assert_eq!(run(&["check"]).0, Some(2));
    for src in [
        "class T { @Test void foo() {} @Test void foo(int i) {} }",
        "class T { @Test void foo(",
    ] {
        std::fs::write(repo.path().join(path), src).unwrap();
        let (code, report) = run(&["audit", "--base", "HEAD"]);
        assert_eq!(code, Some(2));
        assert_eq!(report["test_signals"]["incomplete_files"], 1);
    }
}

#[test]
#[ignore = "uses the pinned ByteUnits checkout and Docker"]
fn junit4_rechecks_candidate_tests_against_both_production_versions() {
    let repo = clone_byteunits();
    replace_in(
        repo.path()
            .join("src/main/java/com/jakewharton/byteunits/BinaryByteUnit.java"),
        "count >= 1024d",
        "count > 1024d",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(repo.path())
        .args(["audit", "--junit4"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["junit4"]["candidate_tests"]["reference"]["run"], 15,
        "{report}"
    );
    assert_eq!(
        report["junit4"]["candidate_tests"]["reference"]["failed"],
        0
    );
    assert_eq!(report["junit4"]["candidate_tests"]["candidate"]["run"], 15);
    assert!(
        report["junit4"]["candidate_tests"]["candidate"]["failed"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert_eq!(report["status"], "review_required");
    assert_eq!(report["expectations_verified"], false);
    assert!(!report.to_string().contains("KiB"));
}

#[test]
#[ignore = "requires the local Docker image"]
fn original_assertion_catches_regression_hidden_by_weaker_test() {
    let source = "src/main/java/Limit.java";
    let test = "src/test/java/LimitTest.java";
    let repo = committed_project(&[
        (
            source,
            "public class Limit { static int limit(){return 10;} }",
        ),
        (
            test,
            "import org.junit.*; public class LimitTest { @Test public void limit(){Assert.assertEquals(10, Limit.limit());} }",
        ),
    ]);
    replace_in(repo.path().join(source), "return 10", "return 9");
    replace_in(
        repo.path().join(test),
        "Assert.assertEquals(10, Limit.limit());",
        "Assert.assertTrue(Limit.limit()>0);",
    );
    let out = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(repo.path())
        .args(["audit", "--junit4"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let j = &report["junit4"];
    assert_eq!(report["status"], "review_required", "{report}");
    assert_eq!(j["candidate_tests"]["candidate"]["failed"], 0);
    assert_eq!(j["candidate_tests"]["reference"]["failed"], 0);
    assert_eq!(j["reference_tests"]["candidate"]["failed"], 1);
    assert_eq!(j["reference_tests"]["reference"]["failed"], 0);
    assert_eq!(report["test_signals"]["executed"], true);
}

#[test]
fn junit4_preserves_test_review_when_production_is_missing() {
    let source = "src/main/java/Limit.java";
    let test = "src/test/java/LimitTest.java";
    for added in [true, false] {
        let mut files = vec![(test, "class T { @Test void price(){assertEquals(1,x);} }")];
        if !added {
            files.push((source, "class Limit {}"));
        }
        let repo = committed_project(&files);
        if added {
            std::fs::create_dir_all(repo.path().join("src/main/java")).unwrap();
            std::fs::write(repo.path().join(source), "class Limit {}").unwrap();
        } else {
            std::fs::remove_file(repo.path().join(source)).unwrap();
        }
        replace_in(repo.path().join(test), "assertEquals(1,x);", "work();");
        let out = Command::new(env!("CARGO_BIN_EXE_mnm"))
            .current_dir(repo.path())
            .env("DOCKER_HOST", "unix:///nonexistent/mnm-test.sock")
            .args(["audit", "--junit4"])
            .output()
            .unwrap();
        let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(r["test_signals"]["has_reference"], true);
        assert_eq!(
            r["test_signals"]["files"][0]["methods"][0]["signals"][0],
            "assertion_count_dropped"
        );
    }
}

#[test]
#[ignore = "uses Docker and MNM_JUNIT5_JAR"]
fn jupiter_counts_parameterized_invocations_and_disables() {
    let path = "src/test/java/T.java";
    let repo = committed_project(&[
        (
            "src/main/java/Limit.java",
            "class Limit { static int limit(){return 10;} }",
        ),
        (
            path,
            r#"import org.junit.jupiter.params.*;
import org.junit.jupiter.params.provider.*;
import static org.junit.jupiter.api.Assertions.*;
class T {
 @ParameterizedTest @ValueSource(ints={1,2}) void limit(int i){assertTrue(i<Limit.limit());}
}"#,
        ),
    ]);
    let run = || {
        let out = Command::new(env!("CARGO_BIN_EXE_mnm"))
            .current_dir(repo.path())
            .args(["audit", "--junit5"])
            .output()
            .unwrap();
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };
    let r = run();
    assert_eq!(r["status"], "no_signals_observed", "{r}");
    assert_eq!(r["junit5"]["candidate_tests"]["candidate"]["run"], 2);
    replace_in(
        repo.path().join(path),
        "@ParameterizedTest",
        "@org.junit.jupiter.api.Disabled @ParameterizedTest",
    );
    let r = run();
    assert_eq!(r["status"], "inconclusive");
    assert_eq!(r["junit5"]["candidate_tests"]["candidate"]["run"], 0);
}

#[test]
fn jupiter_without_jar_preserves_source_signals() {
    let repo = committed_project(&[
        ("src/main/java/Limit.java", "class Limit {}"),
        ("src/test/java/T.java", "class T { @Test void foo(){} }"),
    ]);
    let out = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(repo.path())
        .env_remove("MNM_JUNIT5_JAR")
        .args(["audit", "--junit5"])
        .output()
        .unwrap();
    let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(r["test_signals"]["flagged_methods"], 1);
    assert_eq!(r["test_signals"]["executed"], false);
}

#[test]
#[ignore = "uses Docker and MNM_JUNIT5_JAR"]
fn mutation_and_assertion_evidence_are_distinct() {
    let source = "src/main/java/Limit.java";
    let test = "src/test/java/T.java";
    let java = "class Limit { static boolean accepts(int n){return n>=10;} static boolean unused(int n){return n<1;} }";
    let tests = r#"import org.junit.jupiter.api.Test;
import static org.junit.jupiter.api.Assertions.*;
class T {
 @Test void boundary() {
   assertTrue(Limit.accepts(10), "synthetic-private");
   if (Boolean.getBoolean("never")) assertFalse(Limit.accepts(9));
 }
}"#;
    let repo = committed_project(&[(source, java), (test, tests)]);
    let out = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(repo.path())
        .args(["audit", "--junit5", "--mutate", "2"])
        .output()
        .unwrap();
    let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(r["status"], "review_required", "{r}");
    assert_eq!(r["experiment"]["mutants"][0]["outcome"], "killed");
    assert_eq!(
        r["experiment"]["mutants"][0]["failed_assertions"],
        serde_json::json!([0])
    );
    assert_eq!(r["experiment"]["mutants"][1]["outcome"], "survived");
    assert_eq!(r["experiment"]["assertions"][0]["completed"], 1);
    assert_eq!(r["experiment"]["assertions"][1]["completed"], 0);
    assert_eq!(r["expectations_verified"], false);
    assert!(!r.to_string().contains("synthetic-private"));
    assert_eq!(
        std::fs::read_to_string(repo.path().join(source)).unwrap(),
        java
    );
    assert_eq!(
        std::fs::read_to_string(repo.path().join(test)).unwrap(),
        tests
    );
}

#[test]
#[ignore = "uses the local Docker image"]
fn failed_cross_run_preserves_candidate_traces() {
    let file = "src/main/java/L.java";
    let test = "src/test/java/T.java";
    let repo = committed_project(&[
        (file, "class L { static int old(){return 1;} }"),
        (
            test,
            "public class T { @org.junit.Test public void t(){ org.junit.Assert.assertEquals(1,L.old()); } }",
        ),
    ]);
    for path in [file, test] {
        replace_in(repo.path().join(path), "old()", "current()");
    }
    let out = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(repo.path())
        .args(["audit", "--junit4", "--assertions"])
        .output()
        .unwrap();
    let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(r["status"], "inconclusive");
    assert_eq!(r["experiment"]["assertions"][0]["completed"], 1, "{r}");
}

fn semantic_review(
    repo: &std::path::Path,
    assessment: Option<&serde_json::Value>,
) -> serde_json::Value {
    use std::io::Write;
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mnm"));
    cmd.current_dir(repo)
        .arg("review")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped());
    if assessment.is_some() {
        cmd.arg("--assess");
    }
    let mut child = cmd.spawn().unwrap();
    if let Some(data) = assessment {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(data.to_string().as_bytes())
            .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn semantic_review_checks_citations_and_rejects_stale_docs() {
    use serde_json::json;
    let repo = committed_project(&[
        (
            "src/main/java/L.java",
            "class L {\n/** Inclusive boundary. */\nstatic int age(){return 18;} }",
        ),
        (
            "src/test/java/T.java",
            r#"class T { @Test void age(){ assertEquals(18,L.age()); assertTrue(x); assertEquals("synthetic-private",msg); } }"#,
        ),
        (
            "docs/age.md",
            "Private fixture.\nMinimum age is inclusive.\n",
        ),
    ]);
    let packet = semantic_review(repo.path(), None);
    assert_eq!(packet["status"], "review_required", "{packet}");
    assert_eq!(packet["assertions"].as_array().unwrap().len(), 3);
    assert!(!packet.to_string().contains("synthetic-private"));
    assert!(!packet.to_string().contains("Private fixture"));
    let mut input = json!({"snapshot":packet["snapshot"],"groups":[
        {"sites":[0],"verdict":"supported","reason":"The policy includes the minimum.",
         "citations":[{"path":"docs/age.md","line":2}]},
        {"sites":[1,2],"verdict":"unclear","citations":[],"reason":"The policy omits these outcomes.","question":"Should both outcomes be required?"}
    ]});
    let reviewed = semantic_review(repo.path(), Some(&input));
    assert_eq!(reviewed["status"], "needs_user", "{reviewed}");
    assert_eq!(reviewed["questions"].as_array().unwrap().len(), 1);
    assert_eq!(reviewed["expectations_verified"], false);
    assert_eq!(reviewed["test_changes_authorized"], false);
    for citation in [
        json!({"path":"src/main/java/L.java","line":3}),
        json!({"path":"src/test/java/T.java","line":1}),
        json!({"path":"docs/age.md","line":3}),
    ] {
        let mut bad = input.clone();
        bad["groups"][0]["citations"][0] = citation;
        assert_eq!(
            semantic_review(repo.path(), Some(&bad))["status"],
            "inconclusive"
        );
    }
    input["groups"][0]["citations"][0] = json!({"path":"src/main/java/L.java","line":2});
    assert_eq!(
        semantic_review(repo.path(), Some(&input))["status"],
        "needs_user"
    );
    std::fs::write(repo.path().join("docs/age.md"), "Policy changed").unwrap();
    assert_eq!(
        semantic_review(repo.path(), Some(&input))["status"],
        "inconclusive"
    );
}

#[test]
fn semantic_review_keeps_open_and_settled_questions_apart() {
    use serde_json::json;
    let repo = committed_project(&[
        (
            "src/test/java/T.java",
            r#"class T { @Test void age(){ assertEquals(18,L.age()); assertThat(L.age()).isEqualTo(18); assertThrows(E.class, () -> { assertTrue(x); }); } }"#,
        ),
        ("README.md", "Minimum age is 18.\n"),
    ]);
    let packet = semantic_review(repo.path(), None);
    let traceable: Vec<_> = packet["assertions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (a["call"].as_str().unwrap(), a["traceable"] == true))
        .collect();
    assert_eq!(
        traceable,
        [
            ("assertEquals", true),
            ("assertThat", true),
            ("assertThrows", true),
            ("assertTrue", false)
        ]
    );
    let supported = |sites| {
        json!({"sites":sites,"verdict":"supported","reason":"The policy states it.",
            "citations":[{"path":"README.md","line":1}]})
    };
    let open = json!({"sites":[1,2,3],"verdict":"unclear","citations":[],
        "reason":"The policy omits these.","question":"Should they stay?"});
    let assess = |groups| {
        semantic_review(
            repo.path(),
            Some(&json!({"snapshot":packet["snapshot"],"groups":groups})),
        )
    };

    let partial = assess(json!([supported(json!([0]))]));
    assert_eq!(partial["status"], "review_required", "{partial}");
    assert_eq!(partial["unreviewed"], 3);
    assert_eq!(partial["unresolved"], 3);
    assert_eq!(partial["document_supported"], 1);
    let all = assess(json!([supported(json!([0, 1, 2, 3]))]));
    assert_eq!(all["status"], "documented_inference", "{all}");
    assert_eq!(all["expectations_verified"], false);

    let mut maintainer = open.clone();
    maintainer["ask"] = json!("maintainer");
    let deferred = assess(json!([supported(json!([0])), maintainer]));
    assert_eq!(deferred["status"], "deferred", "{deferred}");
    assert_eq!(deferred["questions"][0]["ask"], "maintainer");
    assert_eq!(deferred["unresolved"], 3);

    let mut kept = open.clone();
    kept["compatibility"] = json!({"scope":"Version 1 callers","reference":"Issue 7"});
    let settled = assess(json!([supported(json!([0])), kept]));
    assert_eq!(settled["status"], "scoped_compatibility", "{settled}");
    assert_eq!(settled["reported_compatibility"], 3);
    assert_eq!(settled["questions"], json!([]));
    assert_eq!(
        settled["groups"][1]["reported_compatibility"]["authenticated"],
        false
    );
    assert_eq!(settled["test_changes_authorized"], false);

    let mut rejected = Vec::new();
    for verdict in ["supported", "conflict"] {
        let mut group = kept.clone();
        group["verdict"] = json!(verdict);
        group["citations"] = json!([{"path":"README.md","line":1}]);
        rejected.push(json!([group]));
    }
    for (field, value) in [
        ("ask", json!("user")),
        ("question", json!("")),
        ("compatibility", json!({"scope":"Version 1 callers"})),
    ] {
        let mut group = kept.clone();
        group[field] = value;
        rejected.push(json!([group]));
    }
    let mut stranger = open.clone();
    stranger["ask"] = json!("bot");
    rejected.push(json!([stranger]));
    let mut asked = supported(json!([0]));
    asked["question"] = json!("Sure?");
    rejected.push(json!([asked]));
    let mut uncited = supported(json!([0]));
    uncited["citations"] = json!([]);
    rejected.push(json!([uncited]));
    rejected.push(json!([supported(json!([0])), supported(json!([0]))]));
    rejected.push(json!([supported(json!([4]))]));
    for groups in rejected {
        let report = assess(groups.clone());
        assert_eq!(report["status"], "inconclusive", "{groups} {report}");
    }
}

#[test]
fn semantic_review_says_why_it_has_nothing_to_review() {
    let repo = committed_project(&[("src/main/java/L.java", "class L {}")]);
    let packet = semantic_review(repo.path(), None);
    assert_eq!(packet["status"], "inconclusive", "{packet}");
    assert!(packet["reason"].is_string(), "{packet}");
}

#[test]
fn semantic_review_skips_production_files_it_cannot_walk() {
    let deep = format!(
        "class Deep {{ /** Text. */ String s = \"\"{}; }}",
        "+\"a\"".repeat(200)
    );
    let repo = committed_project(&[
        ("src/main/java/Deep.java", &deep),
        (
            "src/test/java/T.java",
            "class T { @Test void t(){ assertTrue(x); } }",
        ),
    ]);
    let packet = semantic_review(repo.path(), None);
    assert_eq!(packet["status"], "review_required", "{packet}");
    assert_eq!(packet["documents"], serde_json::json!({}));
}

#[test]
fn semantic_review_flags_citations_from_uncommitted_documents() {
    use serde_json::json;
    let repo = committed_project(&[
        (
            "src/main/java/L.java",
            "class L {\n/** Inclusive. */\nstatic int age(){return 18;} }",
        ),
        (
            "src/test/java/T.java",
            "class T { @Test void t(){ assertTrue(x); } }",
        ),
        ("README.md", "Minimum age is 18.\n"),
        ("docs/same.md", "Unchanged.\n"),
    ]);
    let flags = || {
        let packet = semantic_review(repo.path(), None);
        let citations: Vec<_> = [
            ("README.md", 1),
            ("docs/same.md", 1),
            ("src/main/java/L.java", 2),
            ("docs/new.md", 1),
        ]
        .iter()
        .filter(|(path, _)| packet["documents"].get(path).is_some())
        .map(|(path, line)| json!({"path":path,"line":line}))
        .collect();
        let report = semantic_review(
            repo.path(),
            Some(&json!({"snapshot":packet["snapshot"],"groups":[
                {"sites":[0],"verdict":"supported","reason":"Stated.","citations":citations}
            ]})),
        );
        assert_eq!(report["status"], "documented_inference", "{report}");
        report["groups"][0]["citations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["uncommitted"].as_bool())
            .collect::<Vec<_>>()
    };
    assert_eq!(flags(), [Some(false), Some(false), Some(false)]);

    std::fs::write(repo.path().join("README.md"), "Minimum age is 21.\n").unwrap();
    std::fs::write(repo.path().join("docs/new.md"), "A new rule.\n").unwrap();
    // Only the code changes, but the Javadoc citation shares its file.
    replace_in(
        repo.path().join("src/main/java/L.java"),
        "return 18",
        "return 21",
    );
    // A checkout with Windows line endings is not an edit.
    std::fs::write(repo.path().join("docs/same.md"), "Unchanged.\r\n").unwrap();
    assert_eq!(flags(), [Some(true), Some(false), Some(true), Some(true)]);
}

#[test]
#[ignore = "requires the local Docker image"]
fn every_primitive_and_boxed_parameter_is_compared() {
    let dir = committed_project(&[(
        "src/main/java/demo/Types.java",
        r#"package demo;
public class Types {
  public static boolean tiny(byte n) { return n > 5; }
  public static boolean small(short n) { return n > 300; }
  public static boolean letter(char c) { return c > 'a'; }
  public static boolean real(double x) { return x > 0.25; }
  public static boolean single(float x) { return x > 2.5f; }
  public static boolean nan(double x) { return x != x; }
  public static boolean zero(double x) { return Double.compare(x, 0.0) < 0; }
  public static boolean missing(Integer n) { return n == null; }
  public static Double half(Double x) { return x == null ? null : x / 2; }
  public static boolean boxes(Long a, Boolean b, Short c, Float f) { return f == null; }
  public static boolean others(Byte d, Character e) { return d == null; }
}
"#,
    )]);
    let source = dir.path().join("src/main/java/demo/Types.java");
    for (from, to) in [
        ("n > 5;", "n >= 5;"),
        ("n > 300", "n >= 300"),
        ("c > 'a'", "c >= 'a'"),
        ("x > 0.25", "x >= 0.25"),
        ("x > 2.5f", "x >= 2.5f"),
        ("x != x", "false"),
        ("x, 0.0) < 0", "x, -0.0) < 0"),
        ("return n == null;", "return n == null || n == 0;"),
        ("x / 2", "x / 4"),
        ("return f == null;", "return f != null;"),
        ("return d == null;", "return e == null;"),
    ] {
        replace_in(source.clone(), from, to);
    }
    let (_, report) = check_in(dir.path(), &[]);
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert_eq!(report["compared"], 11, "{report}");
    assert_eq!(report["failed"], 0, "{report}");
    let witness = |name: &str| {
        let method = report["methods"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| {
                m["method"]
                    .as_str()
                    .unwrap()
                    .starts_with(&format!("demo.Types.{name}("))
            })
            .unwrap_or_else(|| panic!("{name} missing: {report}"));
        assert!(
            method["difference_count"].as_u64().unwrap() > 0,
            "{name}: {report}"
        );
        method["smallest_observed"]["input"].clone()
    };
    assert_eq!(witness("tiny"), 5);
    assert_eq!(witness("small"), 300);
    assert_eq!(witness("letter"), "a");
    assert_eq!(witness("real"), 0.25);
    assert_eq!(witness("single"), 2.5);
    assert_eq!(witness("nan"), "NaN");
    assert_eq!(witness("zero"), -0.0);
    assert_eq!(witness("missing"), 0);
    witness("half");
    witness("boxes");
    witness("others");
    assert_eq!(report["unverified_changes"], serde_json::json!([]));
}

#[test]
#[ignore = "requires the local Docker image"]
fn boxed_constructor_arguments_build_the_receiver() {
    let dir = committed_project(&[(
        "src/main/java/demo/Rate.java",
        "package demo; public class Rate { private final Double factor; public Rate(Double factor) { if (factor == null) throw new IllegalArgumentException(); this.factor = factor; } public double apply(int n) { return n * factor; } }",
    )]);
    replace_in(
        dir.path().join("src/main/java/demo/Rate.java"),
        "n * factor",
        "n + factor",
    );
    let (_, report) = check_in(dir.path(), &[]);
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert_eq!(report["failed"], 0, "{report}");
}

/// A constructor with a newer parameter type must not replace the one already used for receivers.
#[test]
#[ignore = "requires the local Docker image"]
fn older_parameter_types_keep_choosing_the_receiver() {
    let report = check_box(
        r#"private final String currency;
public Box(long cents, String currency) { this.currency = currency; }
public Box(double amount) { this.currency = "PLN"; }
public String label() { return currency.isEmpty() ? "-" : currency; }"#,
        r#"? "-""#,
        r#"? "?""#,
    );
    assert_eq!(report["status"], "difference_observed", "{report}");
}

/// Statics with newer types must not push a run over the limit that older types set.
#[test]
#[ignore = "requires the local Docker image"]
fn statics_with_newer_types_are_left_out_instead_of_failing_the_run() {
    let ints: String = (100..200)
        .map(|i| format!("public static int m{i}(int n) {{ return n + {i}; }} "))
        .collect();
    let boxed: String = (100..140)
        .map(|i| format!("public static Integer b{i}(int n) {{ return n; }} "))
        .collect();
    let report = check_box(
        &format!("{ints}{boxed}"),
        "return n + 100;",
        "return n + 1;",
    );
    assert_eq!(report["status"], "difference_observed", "{report}");
    let not_run = report["not_run"].as_array().unwrap();
    assert_eq!(not_run.len(), 12, "{report}");
    assert!(
        not_run
            .iter()
            .all(|key| key.as_str().is_some_and(|k| k.starts_with("demo.Box.b"))),
        "{report}"
    );
}

/// Calls may read or write their byte arguments, so what they leave in them counts.
#[test]
#[ignore = "requires the local Docker image"]
fn byte_arguments_are_compared_including_what_calls_write_into_them() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Frames.java",
            r#"package demo;
import java.nio.ByteBuffer;
public class Frames {
  public static int opcode(byte[] frame) {
    return frame == null || frame.length == 0 ? -1 : frame[0] & 0x0f;
  }
  public static void mask(byte[] data) {
    for (int i = 0; i < data.length; i++) data[i] ^= 1;
  }
  public static int peek(ByteBuffer in) {
    return in.remaining() > 1 ? in.get(in.position()) : -1;
  }
  public static boolean take(ByteBuffer in) {
    if (in.remaining() < 2) return false;
    in.getShort();
    return true;
  }
}
"#,
        ),
        (
            "src/main/java/demo/Key.java",
            r#"package demo;
public class Key {
  private final int length;
  public Key(byte[] raw) {
    length = raw.length;
    if (raw.length > 0) raw[0] = 1;
  }
  public int size() { return length; }
}
"#,
        ),
    ]);
    let frames = dir.path().join("src/main/java/demo/Frames.java");
    replace_in(frames.clone(), "& 0x0f", "& 0x07");
    replace_in(frames.clone(), "^= 1", "^= 2");
    replace_in(frames.clone(), "> 1", ">= 1");
    replace_in(frames, "in.getShort();", "in.getShort(in.position());");
    replace_in(
        dir.path().join("src/main/java/demo/Key.java"),
        "raw[0] = 1",
        "raw[0] = 2",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["status"], "difference_observed", "{report}");
    assert_eq!(report["compared"], 6, "{report}");
    assert_eq!(report["failed"], 0, "{report}");
    assert_eq!(
        report["unverified_changes"],
        serde_json::json!([]),
        "{report}"
    );
    for (name, result_differs) in [
        ("demo.Frames.opcode(byte[])", true),
        ("demo.Frames.peek(java.nio.ByteBuffer)", true),
        ("demo.Frames.mask(byte[])", false),
        ("demo.Frames.take(java.nio.ByteBuffer)", false),
        ("demo.Key.<init>(byte[])", false),
    ] {
        let method = report["methods"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["method"] == name)
            .unwrap_or_else(|| panic!("{name} missing: {report}"));
        assert!(
            method["difference_count"].as_u64().unwrap() > 0,
            "{name}: {report}"
        );
        assert_eq!(
            method["result_difference_count"].as_u64().unwrap() > 0,
            result_differs,
            "{name}: {report}"
        );
        if !result_differs {
            assert_eq!(
                method["smallest_observed"]["argument_differences"],
                serde_json::json!([0]),
                "{name}: {report}"
            );
        }
    }
}

#[test]
#[ignore = "requires the local Docker image"]
fn unchanged_writes_into_byte_arguments_are_not_a_difference() {
    let report = check_box(
        "public static void mask(byte[] data) { for (int i = 0; i < data.length; i++) data[i] ^= 1; }",
        "data[i] ^= 1;",
        "data[i] = (byte) (data[i] ^ 1);",
    );
    assert_eq!(report["status"], "no_difference_observed", "{report}");
    assert_eq!(report["compared"], 1, "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_static_void_method_nobody_can_observe_is_not_covered() {
    let report = check_box(
        "static int total; public static void add(byte[] d) { total += 1; }",
        "total += 1;",
        "total += 2;",
    );
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert!(
        report["unverified_changes"].to_string().contains("add"),
        "{report}"
    );
    // Unchanged, it blocks nothing.
    let report = check_box(
        "public static void noop(byte[] d) { } public static int same(int n) { return n; }",
        "return n;",
        "return +n;",
    );
    assert_eq!(report["status"], "no_difference_observed", "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_throw_on_both_sides_does_not_show_what_a_void_method_does() {
    // Null and empty arguments throw on both sides, and the real effect is out of sight.
    for (body, from, to) in [
        (
            "static int total; public static void add(byte[] d) { total += d.length; }",
            "d.length",
            "2 * d.length",
        ),
        (
            "static int total; public void add(byte[] d) { total += d[0]; }",
            "total += d[0]",
            "total -= d[0]",
        ),
        // A constructor that refuses one input says nothing about the method either.
        (
            "static int total; public Box(String n) { java.util.Objects.requireNonNull(n); } public void add(byte[] d) { total += d.length; }",
            "d.length",
            "2 * d.length",
        ),
    ] {
        let report = check_box(body, from, to);
        assert_eq!(report["status"], "inconclusive", "{to}: {report}");
        assert!(
            report["unverified_changes"].to_string().contains("add"),
            "{to}: {report}"
        );
    }
}

#[test]
#[ignore = "requires the local Docker image"]
fn kept_arguments_buffer_limits_and_marks_are_compared() {
    let dir = committed_project(&[(
        "src/main/java/demo/Store.java",
        r#"package demo;
import java.nio.ByteBuffer;
public class Store {
  private byte[] key;
  private ByteBuffer view;
  public void set(byte[] k) { key = k == null ? null : k.clone(); }
  public void wrap(byte[] w) { view = w == null ? null : ByteBuffer.wrap(w.clone()); }
  public static int room(ByteBuffer b) { return b == null ? 0 : b.limit() - b.position(); }
  public static void remember(ByteBuffer m) { if (m != null) m.mark(); }
}
"#,
    )]);
    let source = dir.path().join("src/main/java/demo/Store.java");
    replace_in(source.clone(), "k.clone()", "k");
    replace_in(source.clone(), "w.clone()", "w");
    replace_in(source.clone(), "b.limit() -", "b.capacity() -");
    replace_in(source, "m.mark();", "m.position();");
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["failed"], 0, "{report}");
    for name in [
        "demo.Store.set(byte[])",
        "demo.Store.wrap(byte[])",
        "demo.Store.room(java.nio.ByteBuffer)",
        "demo.Store.remember(java.nio.ByteBuffer)",
    ] {
        let method = report["methods"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["method"] == name)
            .unwrap_or_else(|| panic!("{name} missing: {report}"));
        assert!(
            method["difference_count"].as_u64().unwrap() > 0,
            "{name}: {report}"
        );
    }
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_static_method_with_unmatched_inputs_is_not_compared() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Tier.java",
            "package demo; public enum Tier { BASIC }",
        ),
        (
            "src/main/java/demo/Fee.java",
            "package demo; public class Fee { public static int fee(Tier t) { return 1; } }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Tier.java"),
        "BASIC",
        "BASIC, GOLD",
    );
    replace_in(
        dir.path().join("src/main/java/demo/Fee.java"),
        "return 1;",
        "return 0 + 1;",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["changed_members"][0]["result"], "failed", "{report}");
    assert!(
        report["unverified_changes"].to_string().contains("fee"),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn every_changed_member_gets_one_result_and_reason() {
    // `v = 1` marks the body of each member, and is what the change edits.
    let dir = committed_project(&[
        (
            "src/main/java/demo/Box.java",
            r#"package demo;
public class Box {
  private static int total;
  public Box() { int v = 1; }
  private int hidden(int n) { int v = 1; return n; }
  public static int five(int a, int b, int c, int d, int e) { int v = 1; return a; }
  public static int many(int a, int b, int c, int d, int e, int f, int g, int h, int i) { int v = 1; return a; }
  public static int list(java.util.List<String> a) { int v = 1; return 0; }
  public static <T> int generic(T a) { int v = 1; return 0; }
  public static int spread(String... a) { int v = 1; return 0; }
  public static Object object(int n) { int v = 1; return null; }
  public static void log(int n) { int v = 1; }
  public static int none() { int v = 1; return 0; }
  public static int kept(int n) { int v = 1; return n; }
  public static void add(byte[] d) { int v = 1; total += d.length + v; }
  public static int gone(int n) { int v = 1; return n; }
  public class Inner {
    public Inner(int n) { int v = 1; }
    public int get() { int v = 1; return 0; }
  }
  static class Hidden {
    public int same(int n) { int v = 1; return n; }
  }
}
"#,
        ),
        (
            "src/main/java/demo/Shape.java",
            "package demo; public abstract class Shape { public int sides(int n) { int v = 1; return n; } }",
        ),
        (
            "src/main/java/demo/Mode.java",
            "package demo; public enum Mode { A; Mode() { int v = 1; } public int rank(int n) { int v = 1; return n; } }",
        ),
        (
            "broken/src/main/java/demo/Broken.java",
            "package demo; public class Broken { public static int f(int n) { int v = 1; return Missing.VALUE; } }",
        ),
    ]);
    for path in [
        "src/main/java/demo/Box.java",
        "src/main/java/demo/Shape.java",
        "src/main/java/demo/Mode.java",
        "broken/src/main/java/demo/Broken.java",
    ] {
        replace_in(dir.path().join(path), "v = 1", "v = 2");
    }
    replace_in(
        dir.path().join("src/main/java/demo/Box.java"),
        "public static int gone(int n) { int v = 2; return n; }",
        "public static int added(int n) { return n; }",
    );
    let report = check_in(dir.path(), &[]).1;
    let mut found = report["changed_members"]
        .as_array()
        .unwrap_or_else(|| panic!("{report}"))
        .iter()
        .map(|entry| {
            let reasons = entry["reasons"].as_array().map_or(String::new(), |all| {
                let all = all.iter().map(|r| r.as_str().unwrap());
                all.collect::<Vec<_>>().join(" ")
            });
            format!(
                "{} {} {reasons}",
                entry["member"].as_str().unwrap(),
                entry["result"].as_str().unwrap()
            )
            .trim_end()
            .to_owned()
        })
        .collect::<Vec<_>>();
    found.sort();
    let mut expected = vec![
        "demo.Box$Hidden.same(int) skipped owner_not_public no_supported_constructor",
        "demo.Box$Inner.<init>(int) skipped parameter_type:demo.Box",
        "demo.Box$Inner.get() skipped no_supported_constructor",
        "demo.Box.<init>() skipped constructor_without_parameters",
        "demo.Box.add(byte[]) failed",
        "demo.Box.added(int) new",
        "demo.Box.generic(T) skipped parameter_type:java.lang.Object",
        "demo.Box.gone(int) removed",
        "demo.Box.hidden(int) skipped not_public",
        "demo.Box.kept(int) compared",
        "demo.Box.list(List) compared",
        "demo.Box.log(int) skipped return_type:void",
        "demo.Box.five(int,int,int,int,int) compared",
        "demo.Box.many(int,int,int,int,int,int,int,int,int) skipped too_many_parameters",
        "demo.Box.none() skipped static_without_parameters",
        "demo.Box.object(int) skipped return_type:java.lang.Object",
        "demo.Box.spread(String[]) skipped parameter_type:java.lang.String[]",
        "demo.Broken.f(int) not_compiled",
        "demo.Mode.<init>() skipped not_public enum_receiver constructor_without_parameters",
        "demo.Mode.rank(int) compared",
        "demo.Shape.sides(int) skipped owner_abstract",
    ];
    expected.sort();
    assert_eq!(found, expected, "{report}");
    let hidden = report["changed_members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["member"] == "demo.Box.hidden(int)")
        .unwrap();
    assert_eq!(hidden["access"], "private", "{report}");
}

fn explore_in(dir: &std::path::Path) -> (Option<i32>, serde_json::Value) {
    run_in("explore", dir)
}

fn run_in(command: &str, dir: &std::path::Path) -> (Option<i32>, serde_json::Value) {
    run_in_with(command, &[], dir)
}

fn run_in_with(
    command: &str,
    flags: &[&str],
    dir: &std::path::Path,
) -> (Option<i32>, serde_json::Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(dir)
        .arg(command)
        .args(flags)
        .output()
        .unwrap();
    (
        output.status.code(),
        serde_json::from_slice(&output.stdout).unwrap(),
    )
}

/// Every saved record, and the finished batch files in order.
fn saved_in(
    dir: &std::path::Path,
    report: &serde_json::Value,
) -> (Vec<serde_json::Value>, Vec<std::path::PathBuf>) {
    let folder = dir.join(report["progress"].as_str().unwrap());
    let mut files = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    files.sort();
    let records = files
        .iter()
        .flat_map(|file| {
            let data = std::fs::read(file).unwrap();
            serde_json::from_slice::<Vec<serde_json::Value>>(&data).unwrap()
        })
        .collect();
    (records, files)
}

#[test]
fn explore_refuses_progress_that_git_tracks() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/A.java",
            "package demo; public class A { public static int one(int n) { return n; } }",
        ),
        (".mnm/.local/explore/made-up", "[]"),
    ]);
    let (code, report) = explore_in(dir.path());
    assert_eq!(code, Some(2), "{report}");
    assert!(
        report["reason"].as_str().unwrap().contains("Git tracks"),
        "{report}"
    );
}

#[cfg(unix)]
#[test]
fn explore_refuses_a_linked_progress_folder() {
    let dir = committed_project(&[(
        "src/main/java/demo/A.java",
        "package demo; public class A { public static int one(int n) { return n; } }",
    )]);
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join(".mnm")).unwrap();
    let (code, report) = explore_in(dir.path());
    assert_eq!(code, Some(2), "{report}");
    assert!(
        report["reason"].as_str().unwrap().contains("symlinked"),
        "{report}"
    );
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
#[ignore = "requires the local Docker image"]
fn explore_runs_more_methods_than_one_check_and_continues_where_it_stopped() {
    let methods = (0..150)
        .map(|n| format!("public static int f{n}(int n) {{ return n > 7 ? 1 : 0; }}\n"))
        .collect::<String>();
    let source = format!(
        "package demo; public class Many {{ {methods} \
         public static void log(int n) {{ }} private static int hidden(int n) {{ return n; }} }}"
    );
    let dir = committed_project(&[("src/main/java/demo/Many.java", &source)]);
    let (code, report) = explore_in(dir.path());
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["status"], "observed", "{report}");
    assert_eq!(report["ran"], 150, "{report}");
    assert_eq!(report["failed"], 0, "{report}");
    assert_eq!(report["reused"], 0, "{report}");
    assert!(report["runs"].as_u64().unwrap() >= 3, "{report}");
    for (member, reason) in [
        ("demo.Many.log(int)", "return_type:void"),
        ("demo.Many.hidden(int)", "not_public"),
        ("demo.Many.<init>()", "constructor_without_parameters"),
    ] {
        assert!(
            report["skipped"].as_array().unwrap().iter().any(|entry| {
                entry["member"] == member && entry["reasons"] == serde_json::json!([reason])
            }),
            "{member}: {report}"
        );
    }
    let (records, files) = saved_in(dir.path(), &report);
    let keys = records
        .iter()
        .map(|r| r["key"].as_str().unwrap().to_owned())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(keys.len(), 150);
    for record in &records {
        let rows = record["observations"].as_array().unwrap();
        assert!(
            rows.iter()
                .any(|row| { row["input"] == 8 && row["result"]["value"] == "1" })
        );
    }
    let untracked = Command::new("git")
        .current_dir(dir.path())
        .args(["status", "--porcelain"])
        .output()
        .unwrap();
    assert!(untracked.stdout.is_empty(), "{untracked:?}");

    // As if the run had stopped before its last batch.
    let last = files.last().unwrap();
    let lost = serde_json::from_slice::<Vec<serde_json::Value>>(&std::fs::read(last).unwrap())
        .unwrap()
        .len();
    std::fs::remove_file(last).unwrap();
    let resumed = explore_in(dir.path()).1;
    assert_eq!(resumed["snapshot"], report["snapshot"], "{resumed}");
    assert_eq!(resumed["ran"], 150, "{resumed}");
    assert_eq!(resumed["reused"], 150 - lost, "{resumed}");
    assert_eq!(resumed["runs"], 1, "{resumed}");

    let (_, check) = check_in(dir.path(), &[]);
    assert_eq!(
        check["reason"], "too many public static methods for the pilot",
        "{check}"
    );

    std::fs::write(
        dir.path().join("src/main/java/demo/Many.java"),
        "package demo; public class Many { public static int f0(int n) { return 0; } }",
    )
    .unwrap();
    let changed = explore_in(dir.path()).1;
    assert_ne!(changed["snapshot"], report["snapshot"], "{changed}");
    assert_eq!(changed["discarded_previous"], true, "{changed}");
    assert_eq!(changed["reused"], 0, "{changed}");
    assert_eq!(changed["ran"], 1, "{changed}");
    assert!(
        !dir.path()
            .join(report["progress"].as_str().unwrap())
            .exists()
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn explore_gets_past_a_method_that_stops_the_container() {
    let dir = committed_project(&[(
        "src/main/java/demo/Jobs.java",
        "package demo; public class Jobs { \
         public static int a(int n) { return n; } \
         public static int stop(int n) { \
             ProcessHandle p = ProcessHandle.current().parent().orElse(null); \
             while (p != null && p.pid() > 1) { \
                 ProcessHandle next = p.parent().orElse(null); p.destroyForcibly(); p = next; } \
             return n; } \
         public static int z(int n) { return -n; } }",
    )]);
    let (code, report) = explore_in(dir.path());
    assert_eq!(code, Some(2), "{report}");
    assert_eq!(report["ran"], 2, "{report}");
    assert_eq!(report["failed"], 1, "{report}");
    assert_eq!(
        report["failures"][0]["method"], "demo.Jobs.stop(int)",
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn explore_does_not_count_what_never_ran_and_tries_failures_again() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Closed.java",
            "package demo; public class Closed { \
             public Closed(int n) { throw new IllegalStateException(); } \
             public int f(int x) { return x; } }",
        ),
        (
            "src/main/java/demo/Clock.java",
            "package demo; public class Clock { \
             public static long now(int n) { return System.nanoTime(); } \
             public static int same(int n) { return n; } }",
        ),
    ]);
    let (code, report) = explore_in(dir.path());
    assert_eq!(code, Some(2), "{report}");
    assert_eq!(report["failed"], 1, "{report}");
    assert!(
        report["not_run"].as_array().unwrap().iter().any(|entry| {
            entry["method"] == "demo.Closed.f(int)"
                && entry["reason"] == "constructor threw on all sampled inputs"
        }),
        "{report}"
    );
    // The constructor itself ran and threw, and `same` ran.
    assert_eq!(report["ran"], 2, "{report}");
    let again = explore_in(dir.path()).1;
    assert_eq!(again["reused"], 3, "{again}");
    assert_eq!(again["runs"], 1, "{again}");
    assert_eq!(again["failed"], 1, "{again}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn explore_runs_large_results_one_after_another() {
    let fields = (0..71)
        .map(|n| format!("private int f{n}; "))
        .collect::<String>();
    let source = format!(
        "package demo; public class Wide {{ {fields} \
         public int a(int x, int y) {{ return x; }} \
         public int b(int x, int y) {{ return y; }} \
         public int c(int x, int y) {{ return 0; }} }}"
    );
    let dir = committed_project(&[("src/main/java/demo/Wide.java", &source)]);
    let (code, report) = explore_in(dir.path());
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["ran"], 3, "{report}");
    // Each result is too large to share a run.
    assert_eq!(report["runs"], 3, "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn explore_leaves_out_a_method_it_cannot_plan_wherever_it_sits() {
    let long = "A".repeat(300);
    let dir = committed_project(&[
        (
            "src/main/java/demo/Name.java",
            &format!("package demo; public enum Name {{ {long} }}"),
        ),
        (
            "src/main/java/demo/Pick.java",
            "package demo; public class Pick { \
             public static int a(Name name) { return 1; } \
             public static int z(int n) { return n; } }",
        ),
    ]);
    let (code, report) = explore_in(dir.path());
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["failed"], 0, "{report}");
    assert_eq!(report["ran"], 1, "{report}");
    assert_eq!(
        report["not_run"][0]["method"], "demo.Pick.a(demo.Name)",
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn questions_ask_about_the_shipping_fixture() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Shipping.java",
            "package demo; public class Shipping { \
             public static int cost(int total) { return total >= 10000 ? 0 : 500; } }",
        ),
        (
            "src/main/java/demo/Money.java",
            "package demo; public class Money { \
             public static String show(boolean cents) { return cents ? \"5.00 EUR\" : \"5 EUR\"; } \
             public static int hidden(java.util.List<String> items) { return 1; } \
             public static int over(double x) { return x > 100.0 ? 1 : 0; } }",
        ),
    ]);
    let ask = || run_in("questions", dir.path());
    let (code, report) = ask();
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["status"], "needs_answers", "{report}");
    let questions = report["questions"].as_array().unwrap();
    let ids = |method: &str| {
        questions
            .iter()
            .filter(|q| q["method"] == method)
            .map(|q| q["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let shipping = "demo.Shipping.cost(int)";
    assert_eq!(
        ids(shipping),
        [
            format!("{shipping}#0:below:10000"),
            format!("{shipping}#0:limit:10000"),
            format!("{shipping}#0:negative"),
            format!("{shipping}#0:zero"),
        ],
        "{report}"
    );
    let asked = |id: &str| questions.iter().find(|q| q["id"] == id).unwrap();
    let limit = asked(&format!("{shipping}#0:limit:10000"));
    assert_eq!(limit["examples"][0]["input"], serde_json::json!([10000]));
    assert_eq!(limit["observed"]["value"], "0");
    let below = asked(&format!("{shipping}#0:below:10000"));
    assert_eq!(below["examples"][0]["input"], serde_json::json!([9999]));
    let negative = asked(&format!("{shipping}#0:negative"));
    assert_eq!(negative["examples"][0]["input"], serde_json::json!([-1]));
    assert_eq!(
        negative["examples"][1]["input"],
        serde_json::json!([i32::MIN])
    );
    // A question shows the text a method returned, and `check` still hides it.
    assert!(
        questions
            .iter()
            .any(|q| q["observed"]["value"] == "5.00 EUR"),
        "{report}"
    );
    assert!(
        !ids("demo.Money.hidden(java.util.List)").is_empty(),
        "{report}"
    );
    // The numbers next to a limit survive being saved, so a later run asks the same.
    let over = "demo.Money.over(double)";
    for id in [format!("{over}#0:limit:100"), format!("{over}#0:above:100")] {
        assert!(ids(over).contains(&id), "{report}");
    }
    assert_eq!(report["counts"]["open"], questions.len(), "{report}");
    let covered = questions
        .iter()
        .map(|q| q["observations"].as_u64().unwrap())
        .sum::<u64>();
    assert_eq!(report["counts"]["observations"], covered, "{report}");
    assert_eq!(ask().1["questions"], report["questions"]);
}

fn answer_in(dir: &std::path::Path, answers: &serde_json::Value) -> serde_json::Value {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(dir)
        .args(["questions", "--answer"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let input = answers.to_string();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
#[ignore = "requires the local Docker image"]
fn an_object_input_is_asked_about_answered_and_checked_again() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Money.java",
            "package demo; public record Money(int cents) { \
             public Money { if (cents < 0) throw new IllegalArgumentException(); } }",
        ),
        (
            "src/main/java/demo/Shop.java",
            "package demo; public class Shop { \
             public static int fee(Money m) { return m.cents() >= 100 ? 0 : 5; } }",
        ),
    ]);
    let (_, report) = run_in("questions", dir.path());
    let mine = |q: &&serde_json::Value| q["id"].as_str().unwrap().starts_with("demo.Shop.fee(");
    let questions = report["questions"].as_array().unwrap();
    let (question, example) = questions
        .iter()
        .filter(mine)
        .find_map(|q| {
            let examples = q["examples"].as_array()?;
            let example = examples
                .iter()
                .find(|e| e["input"][0]["object"] == "demo.Money")?;
            Some((q, example))
        })
        .unwrap_or_else(|| panic!("{report}"));
    let cents = example["input"][0]["arguments"][0].as_i64().unwrap();
    assert!(cents >= 0, "a refused object is never an input: {report}");
    let fee = if cents >= 100 { "0" } else { "5" };

    let answered = answer_in(
        dir.path(),
        &serde_json::json!({"snapshot":report["snapshot"],"answers":[
            {"questions":[question["id"]],"rule":"Payments of 1.00 or more are free.",
             "expected":[{"input":example["input"],"returns":{"type":"int","value":fee}}],
             "origin":{"kind":"user"}},
        ]}),
    );
    assert_eq!(
        answered["saved"],
        serde_json::json!(["D-0001"]),
        "{answered}"
    );
    let shop = dir.path().join("src/main/java/demo/Shop.java");
    replace_in(shop, "? 0 : 5", "? 1 : 6");
    let (_, broken) = run_in("questions", dir.path());
    assert_eq!(broken["status"], "violated", "{broken}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn answers_become_decisions_and_settle_questions() {
    let dir = committed_project(&[(
        "src/main/java/demo/Shipping.java",
        "package demo; public class Shipping { \
         public static int cost(int total) { return total >= 10000 ? 0 : 500; } }",
    )]);
    let (_, report) = run_in("questions", dir.path());
    let cost = "demo.Shipping.cost(int)";
    let negative = format!("{cost}#0:negative");
    let limit = format!("{cost}#0:limit:10000");
    let folder = dir.path().join(".mnm/decisions");
    let answers = |snapshot: &serde_json::Value, origin: serde_json::Value| {
        serde_json::json!({"snapshot":snapshot,"answers":[
            {"questions":[negative],"rule":"A negative total pays the normal price.",
             "expected":[{"input":[-1],"returns":{"type":"int","value":"500"}}],
             "origin":{"kind":"user"}},
            {"questions":[limit],"rule":"Orders of 100.00 or more ship free.",
             "expected":[{"input":[10000],"returns":{"type":"int","value":"0"}}],
             "origin":origin},
        ]})
    };

    // One bad answer keeps the good one from being saved.
    let refused = answer_in(
        dir.path(),
        &answers(&report["snapshot"], serde_json::json!({"kind":"guess"})),
    );
    assert_eq!(
        refused["reason"], "origin.kind is user or source",
        "{refused}"
    );
    assert!(!folder.exists(), "{refused}");

    let source = serde_json::json!({"kind":"source","reference":"SHOP-142","revision":"1"});
    let answered = answer_in(dir.path(), &answers(&report["snapshot"], source.clone()));
    assert_eq!(
        answered["saved"],
        serde_json::json!(["D-0001", "D-0002"]),
        "{answered}"
    );
    assert!(folder.join("D-0002.json").is_file(), "{answered}");
    assert_eq!(answered["counts"]["open"], 2, "{answered}");
    assert_eq!(answered["decided_by_user"][0]["id"], negative.as_str());
    assert_eq!(answered["decided_by_source"][0]["id"], limit.as_str());
    assert_ne!(answered["snapshot"], report["snapshot"], "{answered}");

    // The next run remembers, without running the method again.
    let (_, again) = run_in("questions", dir.path());
    assert_eq!(again["snapshot"], answered["snapshot"], "{again}");
    assert_eq!(again["decided_by_user"], answered["decided_by_user"]);
    assert_eq!(again["decisions"].as_array().unwrap().len(), 2, "{again}");

    let stale = answer_in(dir.path(), &answers(&report["snapshot"], source));
    assert_eq!(stale["status"], "inconclusive", "{stale}");
    assert!(
        stale["reason"].as_str().unwrap().contains("stale"),
        "{stale}"
    );
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);

    // The decisions hold, and the report says they were run.
    assert_eq!(again["status"], "needs_answers", "{again}");
    assert_eq!(again["counts"]["violated"], 0, "{again}");
    assert!(
        again["decisions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["check"]["state"] == "satisfied"),
        "{again}"
    );

    // Changing `>=` to `>` breaks the decision about the limit, and only that one.
    let java = dir.path().join("src/main/java/demo/Shipping.java");
    let text = std::fs::read_to_string(&java).unwrap();
    std::fs::write(&java, text.replace(">= 10000", "> 10000")).unwrap();
    let (_, broken) = run_in("questions", dir.path());
    assert_eq!(broken["status"], "violated", "{broken}");
    assert_eq!(broken["counts"]["violated"], 1, "{broken}");
    let violation = &broken["violated"][0];
    assert_eq!(violation["decision"], "D-0002", "{broken}");
    assert_eq!(
        violation["examples"][0]["input"],
        serde_json::json!([10000])
    );
    assert_eq!(
        violation["examples"][0]["expected"]["returns"]["value"],
        "0"
    );
    assert_eq!(violation["examples"][0]["observed"][0]["value"], "500");
    // It is not counted as decided, and the decision on disk is untouched.
    assert!(
        broken["decided_by_source"].as_array().unwrap().is_empty(),
        "{broken}"
    );
    assert_eq!(
        broken["decided_by_user"][0]["id"],
        negative.as_str(),
        "{broken}"
    );
    assert!(folder.join("D-0002.json").is_file());
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_decisions_test_must_fail_when_the_decided_result_changes() {
    let test = "package demo; import org.junit.Test; import static org.junit.Assert.assertEquals; \
        public class ShippingTest { \
        @Test public void freeAtTheLimit() { assertEquals(0, Shipping.cost(10000)); } \
        @Test public void paidWellBelow() { assertEquals(500, Shipping.cost(5000)); } \
        @Test public void paidWhenNegative() { assertEquals(500, Shipping.cost(-1)); } }";
    let dir = committed_project(&[
        (
            "src/main/java/demo/Shipping.java",
            "package demo; public class Shipping { \
             public static int cost(int total) { return total >= 10000 ? 0 : 500; } }",
        ),
        ("src/test/java/demo/ShippingTest.java", test),
    ]);
    let (_, report) = run_in("questions", dir.path());
    let cost = "demo.Shipping.cost(int)";
    let answers = serde_json::json!({"snapshot":report["snapshot"],"answers":[
        {"questions":[format!("{cost}#0:negative")],"rule":"A negative total pays the normal price.",
         "expected":[{"input":[-1],"returns":{"type":"int","value":"500"}}],
         "origin":{"kind":"user"}},
        {"questions":[format!("{cost}#0:limit:10000")],"rule":"Orders of 100.00 or more ship free.",
         "expected":[{"input":[10000],"returns":{"type":"int","value":"0"}}],
         "origin":{"kind":"user"}}]});
    assert_eq!(
        answer_in(dir.path(), &answers)["saved"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // The agent links the tests by hand.
    let link = |decision: &str, method: &str| {
        let file = dir.path().join(format!(".mnm/decisions/{decision}.json"));
        let mut record: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        record["test"] = serde_json::json!({
            "path":"src/test/java/demo/ShippingTest.java","method":method});
        std::fs::write(file, record.to_string()).unwrap();
    };
    let protection = |report: &serde_json::Value, id: &str| {
        let all = report["decisions"].as_array().unwrap();
        all.iter().find(|d| d["id"] == id).unwrap()["protection"].clone()
    };
    link("D-0001", "paidWhenNegative");
    link("D-0002", "freeAtTheLimit");
    let (_, report) = run_in_with("questions", &["--protection"], dir.path());
    let limit = protection(&report, "D-0002");
    assert_eq!(limit["state"], "protecting", "{report}");
    assert_eq!(limit["mutants"][0]["from"], ">=", "{report}");
    assert_eq!(limit["mutants"][0]["test"], "fails", "{report}");
    // The only change available does not touch a negative total.
    let negative = protection(&report, "D-0001");
    assert_eq!(negative["state"], "unconfirmed", "{report}");
    assert_eq!(negative["mutants"][0]["alters_decision"], false, "{report}");

    // A test that only asserts well below the limit does not protect the decision about it.
    link("D-0002", "paidWellBelow");
    let (_, report) = run_in_with("questions", &["--protection"], dir.path());
    let limit = protection(&report, "D-0002");
    assert_eq!(limit["state"], "not_protecting", "{report}");
    assert_eq!(limit["mutants"][0]["test"], "passes", "{report}");

    // The working copy and the tests were never edited.
    let java =
        std::fs::read_to_string(dir.path().join("src/main/java/demo/Shipping.java")).unwrap();
    assert!(java.contains(">= 10000"));
    let kept = std::fs::read_to_string(dir.path().join("src/test/java/demo/ShippingTest.java"));
    assert_eq!(kept.unwrap(), test);
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_test_that_never_uses_the_decided_input_does_not_protect_it() {
    let test = "package demo; import org.junit.Test; import static org.junit.Assert.assertEquals; \
        public class PricesTest { \
        @Test public void atTen() { assertEquals(50, Prices.fivefold(10)); } \
        @Test public void atMinusOne() { assertEquals(-5, Prices.fivefold(-1)); } }";
    let dir = committed_project(&[
        (
            "src/main/java/demo/Prices.java",
            "package demo; public class Prices { \
             public static int fivefold(int n) { return n * 5; } }",
        ),
        ("src/test/java/demo/PricesTest.java", test),
    ]);
    let (_, report) = run_in("questions", dir.path());
    let answers = serde_json::json!({"snapshot":report["snapshot"],"answers":[
        {"questions":["demo.Prices.fivefold(int)#0:negative"],"rule":"Minus one costs minus five.",
         "expected":[{"input":[-1],"returns":{"type":"int","value":"-5"}}],
         "origin":{"kind":"user"}}]});
    answer_in(dir.path(), &answers);
    let file = dir.path().join(".mnm/decisions/D-0001.json");
    let check = |method: &str| {
        let mut record: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        record["test"] = serde_json::json!({
            "path":"src/test/java/demo/PricesTest.java","method":method});
        std::fs::write(&file, record.to_string()).unwrap();
        let (_, report) = run_in_with("questions", &["--protection"], dir.path());
        report["decisions"][0]["protection"].clone()
    };
    // Every operator change breaks it, but it never calls the method with the decided input.
    let weak = check("atTen");
    assert_eq!(weak["state"], "not_protecting", "{weak}");
    assert_eq!(weak["mutants"][0]["test"], "fails", "{weak}");
    assert_eq!(weak["at_each_input"][0]["test"], "passes", "{weak}");
    let strong = check("atMinusOne");
    assert_eq!(strong["state"], "protecting", "{strong}");
}

/// Runs `mnm questions` with the flags and, if given, answers on standard input.
fn questions_in(
    dir: &std::path::Path,
    flags: &[&str],
    answers: Option<&serde_json::Value>,
) -> serde_json::Value {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_mnm"))
        .current_dir(dir)
        .arg("questions")
        .args(flags)
        .args(answers.map(|_| "--answer"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let input = answers
        .map(serde_json::Value::to_string)
        .unwrap_or_default();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    serde_json::from_slice(&output.stdout).unwrap()
}

/// The ids in one list of a report that start with the text.
fn ids_of(report: &serde_json::Value, list: &str, start: &str) -> Vec<String> {
    report[list]
        .as_array()
        .unwrap_or_else(|| panic!("missing {list}: {report}"))
        .iter()
        .filter_map(|q| q["id"].as_str())
        .filter(|id| id.starts_with(start))
        .map(str::to_owned)
        .collect()
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_branch_asks_about_what_it_changed_and_counts_older_questions_apart() {
    let price = "core/src/main/java/demo/Price.java";
    let magic = "core/src/main/java/demo/Magic.java";
    let dir = committed_project(&[
        (
            price,
            "package demo; public class Price { public static boolean discounted(int total) { return total >= 100; } }",
        ),
        (
            magic,
            "package demo; public class Magic { public static int code(int n) { if (n == 4217) return 7; return 0; } }",
        ),
        (
            "core/src/main/java/demo/Older.java",
            "package demo; public class Older { public static int half(int n) { return n / 2; } }",
        ),
        (
            "app/src/main/java/demo/Checkout.java",
            "package demo; public class Checkout { public static int pay(int total) { return Price.discounted(total) ? total - 10 : total; } }",
        ),
    ]);
    replace_in(dir.path().join(price), ">= 100", ">= 150");
    replace_in(dir.path().join(magic), "if (n == 4217) return 7; ", "");
    std::fs::write(
        dir.path().join("core/src/main/java/demo/Fee.java"),
        "package demo; public class Fee { public static int of(int n) { return n < 0 ? 0 : 3; } }",
    )
    .unwrap();

    let full = questions_in(dir.path(), &[], None);
    let report = questions_in(dir.path(), &["--base", "HEAD"], None);
    assert_eq!(report["status"], "needs_answers", "{report}");
    assert_eq!(report["selection"], "merge-base with HEAD", "{report}");
    let changed = |method: &str| {
        let ids = ids_of(&report, "questions", method);
        assert_eq!(ids.len(), 1, "{report}");
        assert!(
            ids[0].starts_with(&format!("{method}#*:changed:")),
            "{report}"
        );
        let mut all = report["questions"].as_array().unwrap().iter();
        all.find(|q| q["id"] == ids[0].as_str()).unwrap().clone()
    };
    let threshold = changed("demo.Price.discounted(int)");
    let example = &threshold["examples"][0];
    assert_eq!(example["before"]["value"], "true", "{threshold}");
    assert_eq!(example["observed"]["value"], "false", "{threshold}");
    // Its caller in another module was not edited.
    changed("demo.Checkout.pay(int)");
    // The number this depended on is only in the old code.
    let removed = changed("demo.Magic.code(int)");
    assert_eq!(removed["examples"][0]["input"], serde_json::json!([4217]));
    let new = ids_of(&report, "questions", "demo.Fee.of(int)");
    assert_eq!(new, ids_of(&full, "questions", "demo.Fee.of(int)"));
    assert!(!new.is_empty(), "{report}");
    assert!(
        ids_of(&report, "questions", "demo.Older").is_empty(),
        "{report}"
    );
    let older = ids_of(&report, "older_questions", "demo.Older");
    assert_eq!(older, ids_of(&full, "questions", "demo.Older"));
    assert_eq!(
        report["counts"]["older_open"],
        report["older_questions"].as_array().unwrap().len(),
        "{report}"
    );

    // Every raised question is answered with what the code does now.
    let answers = report["questions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| {
            let example = &q["examples"][0];
            serde_json::json!({"questions":[q["id"]],"rule":"Intended.",
                "expected":[{"input":example["input"],"returns":example["observed"]}],
                "origin":{"kind":"user"}})
        })
        .collect::<Vec<_>>();
    let answers = serde_json::json!({"snapshot":report["snapshot"],"answers":answers});
    let done = questions_in(dir.path(), &["--base", "HEAD"], Some(&answers));
    assert_eq!(done["status"], "decisions_hold", "{done}");
    assert_eq!(done["counts"]["open"], 0, "{done}");
    assert_eq!(done["counts"]["older_open"], report["counts"]["older_open"]);

    // A second change to an answered method is asked about again.
    replace_in(
        dir.path().join(price),
        "total >= 150",
        "total >= 150 || total < 0",
    );
    let again = questions_in(dir.path(), &["--base", "HEAD"], None);
    assert_eq!(again["status"], "needs_answers", "{again}");
    assert!(
        !ids_of(&again, "questions", "demo.Price.discounted(int)#*:changed").is_empty(),
        "{again}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_change_nothing_observed_is_not_passed_off_as_no_change() {
    let path = "src/main/java/demo/A.java";
    let dir = committed_project(&[(
        path,
        "package demo; public class A { public static int f(int n) { return n; } private static int g() { return 1; } }",
    )]);
    replace_in(
        dir.path().join(path),
        "static int f",
        "/* same */ static int f",
    );
    // Without a target branch, earlier commits of the branch could be missed.
    let report = questions_in(dir.path(), &["--changes"], None);
    assert_eq!(report["status"], "inconclusive", "{report}");
    let report = questions_in(dir.path(), &["--base", "HEAD"], None);
    assert_eq!(report["status"], "no_change_observed", "{report}");
    assert!(
        report["counts"]["older_open"].as_u64().unwrap() > 0,
        "{report}"
    );

    replace_in(dir.path().join(path), "return 1", "return 2");
    let report = questions_in(dir.path(), &["--base", "HEAD"], None);
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(
        report["unverified_changes"],
        serde_json::json!(["demo.A.g()"])
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_function_held_in_a_field_does_not_make_a_method_unstable() {
    // The JVM names a lambda's class after the order it was first made in.
    let dir = committed_project(&[(
        "src/main/java/demo/Rules.java",
        "package demo; public class Rules { private final java.util.function.Predicate<Object> rule; public Rules(boolean strict) { if (strict) { rule = o -> false; } else { rule = o -> true; } } public int one() { return 1; } }",
    )]);
    let report = questions_in(dir.path(), &[], None);
    assert_eq!(
        report["counts"]["failed"].as_u64().unwrap_or(0),
        0,
        "{report}"
    );
    assert_eq!(report["failed"].as_u64().unwrap_or(0), 0, "{report}");
    assert!(
        !ids_of(&report, "questions", "demo.Rules.one()").is_empty(),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn returned_objects_are_compared_by_their_contents() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Money.java",
            "package demo; public final class Money { private final int cents; \
             Money(int cents) { this.cents = cents; } }",
        ),
        (
            "src/main/java/demo/Prices.java",
            "package demo; public class Prices { \
             public static Money net(int n) { return new Money(n > 100 ? n - 10 : n); } \
             public static Money same(int n) { return new Money(n); } }",
        ),
    ]);
    let prices = dir.path().join("src/main/java/demo/Prices.java");
    replace_in(prices.clone(), "n > 100", "n >= 100");
    replace_in(
        prices,
        "return new Money(n); }",
        "Money kept = new Money(n); return kept; }",
    );
    let report = check_in(dir.path(), &[]).1;
    let method = |name: &str| {
        let all = report["methods"].as_array().unwrap();
        let found = all.iter().find(|r| r["method"] == name);
        found.unwrap_or_else(|| panic!("{report}")).clone()
    };
    let net = method("demo.Prices.net(int)");
    assert_eq!(net["status"], "difference_observed", "{report}");
    let seen = &net["smallest_observed"];
    assert_eq!(seen["input"], 100, "{report}");
    assert_eq!(seen["before"]["value"], "demo.Money", "{report}");
    assert_ne!(
        seen["before"]["digest"], seen["after"]["digest"],
        "{report}"
    );
    let same = method("demo.Prices.same(int)");
    assert_eq!(same["status"], "no_difference_observed", "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_returned_object_that_cannot_be_compared_is_never_green() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Holder.java",
            "package demo; public final class Holder { private final java.io.File file; \
             Holder(java.io.File file) { this.file = file; } }",
        ),
        (
            "src/main/java/demo/Tagged.java",
            "package demo; public final class Tagged { private final int n; \
             Tagged(int n) { this.n = n; } }",
        ),
        (
            "src/main/java/demo/Step.java",
            "package demo; public interface Step { int run(); }",
        ),
        (
            "src/main/java/demo/Made.java",
            "package demo; public class Made { \
             public static Holder held(int n) { int v = 1; return new Holder(new java.io.File(\"a\")); } \
             public static Tagged tagged(int n) { int v = 1; return new Tagged(n); } \
             public static Step step(int n) { int v = 1; return () -> n; } }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Made.java"),
        "v = 1",
        "v = 2",
    );
    replace_in(
        dir.path().join("src/main/java/demo/Tagged.java"),
        "private final int n;",
        "private final int n; private int cached;",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["status"], "inconclusive", "{report}");
    let results = report["methods"].as_array().unwrap();
    for (name, reason) in [
        ("held", "a returned object could not be read"),
        ("tagged", "the fields of a returned object changed"),
        ("step", "a returned object could not be read"),
    ] {
        let name = format!("demo.Made.{name}(int)");
        let found = results.iter().find(|r| r["method"] == name.as_str());
        let found = found.unwrap_or_else(|| panic!("{report}"));
        assert_eq!(found["status"], "inconclusive", "{report}");
        assert_eq!(found["reason"], reason, "{report}");
    }
    let changed = report["changed_members"].as_array().unwrap();
    assert!(
        changed.iter().all(|m| m["result"] != "compared"),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn explore_leaves_out_what_an_answer_cannot_state() {
    let dir = committed_project(&[(
        "src/main/java/demo/Money.java",
        "package demo; public final class Money { private Money() {} \
         public static Money of(int n) { return new Money(); } \
         public static java.util.Map<Integer, Integer> by(int n) { return java.util.Map.of(n, n); } \
         public static int twice(int n) { return n * 2; } }",
    )]);
    let report = explore_in(dir.path()).1;
    assert_eq!(report["ran"], 2, "{report}");
    let left = report["not_run"].as_array().unwrap();
    assert_eq!(left.len(), 1, "{report}");
    assert_eq!(left[0]["method"], "demo.Money.by(int)", "{report}");
    assert_eq!(
        left[0]["reason"], "returns a value that an answer cannot state",
        "{report}"
    );
    assert_eq!(report["partial"], true, "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn methods_that_take_objects_are_run_with_built_ones() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Money.java",
            "package demo; public final class Money { private final int cents; \
             public Money(int cents) { this.cents = cents; } public int cents() { return cents; } }",
        ),
        (
            "src/main/java/demo/Counter.java",
            "package demo; public class Counter { private int value; public Counter() {} \
             public void add(int n) { value += n; } }",
        ),
        (
            "src/main/java/demo/Cart.java",
            "package demo; public class Cart { private final Money first; \
             public Cart(Money first) { this.first = first; } \
             public int total(int n) { return first == null ? n : first.cents() + n; } }",
        ),
        (
            "src/main/java/demo/Shop.java",
            "package demo; public class Shop { \
             public static int due(Money m) { return m == null ? 0 : m.cents() > 100 ? 1 : 2; } \
             public static void bump(Counter c) { if (c != null) c.add(1); } }",
        ),
    ]);
    let shop = dir.path().join("src/main/java/demo/Shop.java");
    replace_in(shop.clone(), "> 100", ">= 100");
    replace_in(shop, "c.add(1)", "c.add(2)");
    replace_in(
        dir.path().join("src/main/java/demo/Cart.java"),
        "first.cents() + n",
        "first.cents() - n",
    );
    let report = check_in(dir.path(), &[]).1;
    let method = |name: &str| {
        let all = report["methods"].as_array().unwrap();
        let found = all.iter().find(|r| r["method"] == name);
        found.unwrap_or_else(|| panic!("{report}")).clone()
    };
    let due = method("demo.Shop.due(demo.Money)");
    assert_eq!(due["status"], "difference_observed", "{report}");
    assert_eq!(
        due["smallest_observed"]["input"],
        serde_json::json!({"object":"demo.Money","arguments":[100]}),
        "{report}"
    );
    let bump = method("demo.Shop.bump(demo.Counter)");
    assert_eq!(bump["status"], "difference_observed", "{report}");
    assert_eq!(
        bump["smallest_observed"]["argument_differences"],
        serde_json::json!([0]),
        "{report}"
    );
    let total = method("demo.Cart.total(int)");
    assert_eq!(total["status"], "difference_observed", "{report}");
    assert_eq!(total["constructor"], "demo.Money", "{report}");
    assert_eq!(total["receiver"], "new object per call", "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn an_input_object_that_cannot_be_built_or_read_is_never_green() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Refuses.java",
            "package demo; public final class Refuses { \
             public Refuses(int n) { throw new IllegalStateException(); } }",
        ),
        (
            "src/main/java/demo/Holder.java",
            "package demo; public final class Holder { private final java.io.File file; \
             public Holder(int n) { file = new java.io.File(\"a\"); } }",
        ),
        (
            "src/main/java/demo/Grows.java",
            "package demo; public final class Grows { private int v; public Grows() {} \
             public void bump() { v++; } }",
        ),
        (
            "src/main/java/demo/Uses.java",
            "package demo; public class Uses { \
             public static int refused(Refuses r) { int v = 1; return 0; } \
             public static int held(Holder h) { int v = 1; return 0; } \
             public static void grown(Grows g) { if (g != null) g.bump(); } }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Grows.java"),
        "private int v;",
        "private int v; private int extra;",
    );
    replace_in(
        dir.path().join("src/main/java/demo/Uses.java"),
        "v = 1",
        "v = 2",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["status"], "inconclusive", "{report}");
    let results = report["methods"].as_array().unwrap();
    for (name, reason) in [
        (
            "demo.Uses.refused(demo.Refuses)",
            "no compared call received a built object",
        ),
        (
            "demo.Uses.held(demo.Holder)",
            "an input object could not be read",
        ),
        (
            "demo.Uses.grown(demo.Grows)",
            "the fields of a changed input object changed",
        ),
    ] {
        let found = results.iter().find(|r| r["method"] == name);
        let found = found.unwrap_or_else(|| panic!("{report}"));
        assert_eq!(found["status"], "inconclusive", "{report}");
        assert_eq!(found["reason"], reason, "{report}");
    }
    let changed = report["changed_members"].as_array().unwrap();
    assert!(
        changed.iter().all(|m| m["result"] != "compared"),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn explore_runs_what_takes_an_object_unless_every_object_is_refused() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Money.java",
            "package demo; public final class Money { public Money(int cents) {} }",
        ),
        (
            "src/main/java/demo/Never.java",
            "package demo; public final class Never { \
             public Never(int n) { throw new IllegalArgumentException(); } }",
        ),
        (
            "src/main/java/demo/Shop.java",
            "package demo; public class Shop { \
             public static int due(Money m) { return 1; } \
             public static int lost(Never n) { return 1; } }",
        ),
    ]);
    let report = explore_in(dir.path()).1;
    let left = report["not_run"].as_array().unwrap();
    assert_eq!(left.len(), 1, "{report}");
    assert_eq!(left[0]["method"], "demo.Shop.lost(demo.Never)", "{report}");
    assert_eq!(
        left[0]["reason"], "an object argument was refused on all sampled inputs",
        "{report}"
    );
    let (records, _) = saved_in(dir.path(), &report);
    let due = records
        .iter()
        .find(|record| record["method"] == "due")
        .unwrap_or_else(|| panic!("{report}"));
    let rows = due["observations"].as_array().unwrap();
    // One parameter is saved as the value itself, and null is one of the values.
    let built = |row: &serde_json::Value| row["input"]["object"] == "demo.Money";
    assert!(rows.iter().any(built), "{due}");
    assert!(
        rows.iter().all(|row| row["input"].is_null() || built(row)),
        "{due}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_changed_overload_that_cannot_be_run_is_never_green() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Checks.java",
            "package demo; public class Checks { private Checks() {} \
             public static int twice(int n) { return 2 * n; } \
             public static int map(Status s) { return 1; } \
             public static int map(demo.api.Status s) { return 1; } }",
        ),
        (
            "src/main/java/demo/Status.java",
            "package demo; public enum Status { ON }",
        ),
        (
            "src/main/java/demo/api/Status.java",
            "package demo.api; public interface Status {}",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Checks.java"),
        "map(demo.api.Status s) { return 1; }",
        "map(demo.api.Status s) { return 2; }",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(
        report["unverified_changes"],
        serde_json::json!(["demo.Checks.map(Status)"]),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn methods_of_an_enum_run_on_each_constant() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Level.java",
            "package demo; public enum Level { LOW, HIGH; \
             public int over(int n) { return n > 10 ? 1 : 0; } }",
        ),
        (
            "src/main/java/demo/Op.java",
            "package demo; public enum Op { \
             ADD { public int apply(int a) { return a + 1; } }, \
             SUB { public int apply(int a) { return a - 1; } }; \
             public abstract int apply(int a); }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Level.java"),
        "> 10",
        ">= 10",
    );
    replace_in(
        dir.path().join("src/main/java/demo/Op.java"),
        "a + 1",
        "a + 2",
    );
    let report = check_in(dir.path(), &[]).1;
    let method = |name: &str| {
        let all = report["methods"].as_array().unwrap();
        let found = all.iter().find(|r| r["method"] == name);
        found.unwrap_or_else(|| panic!("{report}")).clone()
    };
    let over = method("demo.Level.over(int)");
    assert_eq!(over["status"], "difference_observed", "{report}");
    assert_eq!(over["receiver"], "enum constant", "{report}");
    let witness = &over["smallest_observed"];
    assert_eq!(witness["constructor_input"], "LOW", "{report}");
    assert_eq!(witness["input"], 10, "{report}");
    let apply = method("demo.Op.apply(int)");
    assert_eq!(apply["status"], "difference_observed", "{report}");
    assert_eq!(
        apply["smallest_observed"]["constructor_input"], "ADD",
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn an_enum_method_that_keeps_state_is_never_green() {
    let dir = committed_project(&[(
        "src/main/java/demo/Tally.java",
        "package demo; public enum Tally { ONE; private int n; \
         public int next(int k) { int v = 1; n += 1; return n; } }",
    )]);
    replace_in(
        dir.path().join("src/main/java/demo/Tally.java"),
        "v = 1",
        "v = 2",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_ne!(report["status"], "no_difference_observed", "{report}");
    let changed = report["changed_members"].as_array().unwrap();
    assert!(
        changed.iter().all(|m| m["result"] != "compared"),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn explore_leaves_out_what_runs_on_an_enum_constant() {
    let dir = committed_project(&[(
        "src/main/java/demo/Level.java",
        "package demo; public enum Level { LOW; public int over(int n) { return n; } }",
    )]);
    let report = explore_in(dir.path()).1;
    let left = report["not_run"].as_array().unwrap();
    assert_eq!(left.len(), 1, "{report}");
    assert_eq!(
        left[0]["reason"], "runs on an enum constant, which an answer cannot state yet",
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_call_that_changes_an_enum_constant_is_never_green() {
    // The field ends up the same after every call, so both orders agree.
    let dir = committed_project(&[(
        "src/main/java/demo/Seen.java",
        "package demo; public enum Seen { ONE; private boolean seen; \
         public int mark(int k) { int v = 1; seen = true; return k; } }",
    )]);
    replace_in(
        dir.path().join("src/main/java/demo/Seen.java"),
        "v = 1",
        "v = 2",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["status"], "inconclusive", "{report}");
    let found = &report["methods"][0];
    assert_eq!(found["method"], "demo.Seen.mark(int)", "{report}");
    assert_eq!(
        found["reason"], "a call changed an enum constant, which later calls share",
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn listing_an_enum_does_not_run_its_initializer() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Config.java",
            "package demo; public enum Config { A; \
             static { if (A != null) throw new IllegalStateException(); } \
             public int get(int n) { return n; } }",
        ),
        (
            "src/main/java/demo/Twice.java",
            "package demo; public class Twice { private Twice() {} \
             public static int of(int n) { return 2 * n; } }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Twice.java"),
        "2 * n",
        "3 * n",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["status"], "difference_observed", "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn returned_lists_and_optionals_are_compared_by_what_they_hold() {
    let dir = committed_project(&[(
        "src/main/java/demo/Box.java",
        "package demo; import java.util.*; public class Box {\n\
         private final List<String> items = new ArrayList<>(List.of(\"a\"));\n\
         public static List<Integer> upTo(int n) { List<Integer> all = new ArrayList<>(); for (int i = 0; i < n && i < 5; i++) all.add(i); return all; }\n\
         public static Optional<String> label(int n) { return n > 10 ? Optional.of(\"big\") : Optional.empty(); }\n\
         public List<String> items() { return new ArrayList<>(items); }\n\
         public static List<String> one(int n) { return List.of(\"a\"); } }",
    )]);
    let source = dir.path().join("src/main/java/demo/Box.java");
    replace_in(source.clone(), "i < 5", "i <= 5");
    replace_in(source.clone(), "n > 10", "n >= 10");
    // Handing out the list itself lets a caller change the box.
    replace_in(
        source.clone(),
        "return new ArrayList<>(items);",
        "return items;",
    );
    // The same list, made another way.
    replace_in(
        source,
        "return List.of(\"a\"); }",
        "return java.util.stream.Stream.of(\"a\").toList(); }",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["status"], "difference_observed", "{report}");
    let mut differing: Vec<_> = report["methods"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|method| method["status"] == "difference_observed")
        .map(|method| method["method"].as_str().unwrap().to_owned())
        .collect();
    differing.sort();
    assert_eq!(
        differing,
        [
            "demo.Box.items()",
            "demo.Box.label(int)",
            "demo.Box.upTo(int)"
        ],
        "{report}"
    );
    assert_eq!(report["failed"], 0, "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn constructors_and_records_with_up_to_eight_values_are_built() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Plan.java",
            "package demo; public record Plan(String name, int seats, int used, long cents, boolean paused, boolean trial) {\n\
             public int free() { return paused ? 0 : seats - used; } }",
        ),
        (
            "src/main/java/demo/Billing.java",
            "package demo; public class Billing { public static int owed(Plan plan) { return plan.seats() > 7 ? 1 : 0; } }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Plan.java"),
        "? 0 :",
        "? 1 :",
    );
    replace_in(
        dir.path().join("src/main/java/demo/Billing.java"),
        "> 7",
        ">= 7",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["status"], "difference_observed", "{report}");
    for member in ["demo.Plan.free()", "demo.Billing.owed(Plan)"] {
        assert!(
            report["changed_members"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["member"] == member && entry["result"] == "compared"),
            "{member}: {report}"
        );
    }
    assert_eq!(report["changed"], 2, "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_changed_constructor_with_more_than_four_values_is_run() {
    let dir = committed_project(&[(
        "src/main/java/demo/Plan.java",
        "package demo; public record Plan(String name, int seats, int used, long cents, boolean paused, boolean trial) {\n\
         public Plan { if (seats > 7) throw new IllegalArgumentException(); } }",
    )]);
    replace_in(
        dir.path().join("src/main/java/demo/Plan.java"),
        "> 7",
        ">= 7",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["status"], "difference_observed", "{report}");
    // The methods called on it report that it threw on one side only, so look at the constructor.
    let constructor = report["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|method| method["kind"] == "constructor")
        .unwrap_or_else(|| panic!("{report}"));
    assert_eq!(constructor["status"], "difference_observed", "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn an_object_made_of_objects_is_built() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Book.java",
            "package demo; public record Book(String title, boolean isNew) {}",
        ),
        (
            "src/main/java/demo/Loan.java",
            "package demo; public record Loan(Book book, int days) {}",
        ),
        (
            "src/main/java/demo/Desk.java",
            "package demo; public class Desk { public static int fee(Loan loan) { \
             return loan.book().isNew() && loan.days() > 7 ? 1 : 0; } }",
        ),
    ]);
    replace_in(
        dir.path().join("src/main/java/demo/Desk.java"),
        "> 7",
        ">= 7",
    );
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["status"], "difference_observed", "{report}");
    let fee = report["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|method| method["method"] == "demo.Desk.fee(demo.Loan)")
        .unwrap_or_else(|| panic!("{report}"));
    // One parameter is reported as the value itself.
    let witness = &fee["smallest_observed"]["input"];
    assert_eq!(witness["object"], "demo.Loan", "{report}");
    assert_eq!(witness["arguments"][0]["object"], "demo.Book", "{report}");
    assert_eq!(witness["arguments"][1], 7, "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn lists_and_sets_are_passed_in() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Item.java",
            "package demo; public record Item(String name, int cents) {}",
        ),
        (
            "src/main/java/demo/Cart.java",
            "package demo; public record Cart(java.util.List<Item> items) {}",
        ),
        (
            "src/main/java/demo/Shop.java",
            "package demo; import java.util.*; public class Shop { \
             public static int size(Cart cart) { return cart.items().size() > 2 ? 1 : 0; } \
             public static boolean editor(Set<String> editors) { return editors.contains(\"A\"); } \
             public static void add(List<String> names) { names.add(\"x\"); } }",
        ),
    ]);
    let shop = dir.path().join("src/main/java/demo/Shop.java");
    replace_in(shop.clone(), "> 2", ">= 2");
    replace_in(shop.clone(), "contains(\"A\")", "contains(\"a\")");
    // Only what it writes into the list differs.
    replace_in(shop, "add(\"x\")", "add(\"y\")");
    let report = check_in(dir.path(), &[]).1;
    assert_eq!(report["status"], "difference_observed", "{report}");
    let mut differing: Vec<_> = report["methods"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|method| method["status"] == "difference_observed")
        .map(|method| method["method"].as_str().unwrap().to_owned())
        .collect();
    differing.sort();
    assert_eq!(
        differing,
        [
            "demo.Shop.add(java.util.List)",
            "demo.Shop.editor(java.util.Set)",
            "demo.Shop.size(demo.Cart)"
        ],
        "{report}"
    );
    assert_eq!(report["failed"], 0, "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_list_input_is_answered_and_checked_again() {
    let dir = committed_project(&[(
        "src/main/java/demo/Shop.java",
        "package demo; public class Shop { \
         public static int fee(java.util.List<String> names) { return names.size() > 2 ? 0 : 5; } }",
    )]);
    let (_, report) = run_in("questions", dir.path());
    let questions = report["questions"].as_array().unwrap();
    let (question, example) = questions
        .iter()
        .find_map(|q| {
            let examples = q["examples"].as_array()?;
            let example = examples.iter().find(|e| e["input"][0]["list"].is_array())?;
            Some((q, example))
        })
        .unwrap_or_else(|| panic!("{report}"));
    let names = example["input"][0]["list"].as_array().unwrap().len();
    let fee = if names > 2 { "0" } else { "5" };
    let answered = answer_in(
        dir.path(),
        &serde_json::json!({"snapshot":report["snapshot"],"answers":[
            {"questions":[question["id"]],"rule":"Three names or more are free.",
             "expected":[{"input":example["input"],"returns":{"type":"int","value":fee}}],
             "origin":{"kind":"user"}},
        ]}),
    );
    assert_eq!(
        answered["saved"],
        serde_json::json!(["D-0001"]),
        "{answered}"
    );
    let shop = dir.path().join("src/main/java/demo/Shop.java");
    replace_in(shop, "? 0 : 5", "? 1 : 6");
    let (_, broken) = run_in("questions", dir.path());
    assert_eq!(broken["status"], "violated", "{broken}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_returned_object_is_asked_about_answered_and_checked() {
    let dir = committed_project(&[(
        "src/main/java/demo/Desk.java",
        "package demo; public class Desk { \
         public record Claim(Status status, String note) {} \
         public enum Status { OK, WAIT } \
         public static Claim file(int amount) { \
           return amount > 400 ? new Claim(Status.WAIT, \"a manager decides\") : new Claim(Status.OK, null); } \
         public static java.util.Set<String> tags(int n) { \
           return n > 5 ? java.util.Set.of(\"b\", \"a\") : java.util.Set.of(); } \
         public static java.util.Optional<java.util.List<Integer>> half(int n) { \
           return n > 7 ? java.util.Optional.of(java.util.List.of(7)) : java.util.Optional.empty(); } \
         public static java.util.Map<String, Integer> counts(int n) { \
           return java.util.Map.of(\"n\", n > 3 ? 1 : 0); } }",
    )]);
    let (_, report) = run_in("questions", dir.path());
    let questions = report["questions"].as_array().unwrap();
    let showing = |method: &str, value: serde_json::Value| {
        questions
            .iter()
            .filter(|q| q["method"] == method)
            .find_map(|q| {
                let examples = q["examples"].as_array()?;
                let example = examples.iter().find(|e| e["observed"]["value"] == value)?;
                Some((q, example))
            })
            .unwrap_or_else(|| panic!("{report}"))
    };
    let waiting = serde_json::json!({"object":"demo.Desk$Claim",
        "fields":{"status":"WAIT","note":"a manager decides"}});
    let (question, example) = showing("demo.Desk.file(int)", waiting);
    showing("demo.Desk.tags(int)", serde_json::json!({"set":["a","b"]}));
    showing(
        "demo.Desk.half(int)",
        serde_json::json!({"optional":{"list":[7]}}),
    );
    // A map cannot be stated yet, so the method is listed and not asked about.
    let left = report["not_checked"].as_array().unwrap();
    assert!(
        left.iter().any(|n| n["method"] == "demo.Desk.counts(int)"
            && n["reasons"][0] == "returns a value that an answer cannot state"),
        "{report}"
    );
    let answered = answer_in(
        dir.path(),
        &serde_json::json!({"snapshot":report["snapshot"],"answers":[
            {"questions":[question["id"]],"rule":"A large claim waits for a manager.",
             "expected":[{"input":example["input"],"returns":example["observed"]}],
             "origin":{"kind":"user"}},
        ]}),
    );
    assert_eq!(
        answered["saved"],
        serde_json::json!(["D-0001"]),
        "{answered}"
    );
    let desk = dir.path().join("src/main/java/demo/Desk.java");
    // The numbers stay, so the answered input is still sampled.
    replace_in(desk, "new Claim(Status.WAIT", "new Claim(Status.OK");
    let (_, broken) = run_in("questions", dir.path());
    assert_eq!(broken["status"], "violated", "{broken}");
    // A comparison says that the objects differ without writing out what they hold.
    let (_, compared) = run_in("check", dir.path());
    assert_eq!(compared["status"], "difference_observed", "{compared}");
    assert!(
        !compared.to_string().contains("a manager decides"),
        "{compared}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_month_is_run_at_the_month_the_code_names() {
    let report = check_box(
        "public static boolean late(java.time.YearMonth m) { return m.getMonthValue() > 6; }",
        "> 6",
        ">= 6",
    );
    assert_eq!(report["status"], "difference_observed", "{report}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn what_the_package_can_call_is_run_and_private_members_are_not() {
    let report = check_box(
        "private final int base; Box(int base) { this.base = base; } \
         static int twice(int n) { int v = 1; return n * v; } \
         protected int plus(int n) { int v = 1; return base + n + v; } \
         private int hidden(int n) { int v = 1; return n + v; }",
        "v = 1",
        "v = 2",
    );
    let mut found: Vec<_> = report["changed_members"]
        .as_array()
        .unwrap_or_else(|| panic!("{report}"))
        .iter()
        .map(|entry| {
            format!(
                "{} {}",
                entry["member"].as_str().unwrap(),
                entry["result"].as_str().unwrap()
            )
        })
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "demo.Box.hidden(int) skipped",
            "demo.Box.plus(int) compared",
            "demo.Box.twice(int) compared",
        ],
        "{report}"
    );
    assert_eq!(report["status"], "difference_observed", "{report}");

    // The same result from fewer places is not "no difference": callers can lose the method.
    let report = check_box(
        "public static int twice(int n) { return n * 2; }",
        "public static",
        "static",
    );
    assert_eq!(report["status"], "inconclusive", "{report}");
    assert_eq!(report["changed"], 0, "{report}");
    assert_eq!(
        report["changed_members"][0]["reasons"],
        serde_json::json!(["access_narrowed"]),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn dates_times_and_amounts_are_run_at_their_boundaries() {
    for (signature, before, after) in [
        (
            "BigDecimal of(LocalDate due, LocalDate paid)",
            "return ChronoUnit.DAYS.between(due, paid) > 30 ? BigDecimal.TEN : BigDecimal.ZERO;",
            "return ChronoUnit.DAYS.between(due, paid) >= 30 ? BigDecimal.TEN : BigDecimal.ZERO;",
        ),
        (
            "boolean of(BigDecimal total)",
            "return total.compareTo(new BigDecimal(\"500\")) > 0;",
            "return total.compareTo(new BigDecimal(\"500\")) >= 0;",
        ),
        (
            "boolean of(LocalDateTime at)",
            "return at.getHour() >= 18;",
            "return at.getHour() > 18;",
        ),
        (
            "boolean of(Instant start, Instant end)",
            "return end.isAfter(start.plus(Duration.ofHours(24)));",
            "return !end.isBefore(start.plus(Duration.ofHours(24)));",
        ),
    ] {
        let source = format!(
            "package demo; import java.math.BigDecimal; import java.time.*; \
             import java.time.temporal.ChronoUnit; public class Rule {{ \
             public static {signature} {{ {before} }} }}"
        );
        let dir = committed_project(&[("src/main/java/demo/Rule.java", source.as_str())]);
        replace_in(
            dir.path().join("src/main/java/demo/Rule.java"),
            before,
            after,
        );
        let report = check_in(dir.path(), &[]).1;
        assert_eq!(
            report["status"], "difference_observed",
            "{signature}: {report}"
        );
    }
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_changed_write_to_a_static_field_is_never_green() {
    let total = "private static int total; private final int step; \
         public Counter(int step) { this.step = step; } public void add(int n) { total += n; }";
    let seen = "private static int seen; public static int of(int n) { seen = n; return n; }";
    for (body, before, after, expected) in [
        // What the sum holds depends on the calls before, so it cannot be compared.
        (total, "total += n", "total -= n", "inconclusive"),
        (seen, "seen = n", "seen = n + 1", "difference_observed"),
        (seen, "seen = n", "seen = n + 0", "no_difference_observed"),
    ] {
        let source = format!("package demo; public class Counter {{ {body} }}");
        let dir = committed_project(&[("src/main/java/demo/Counter.java", source.as_str())]);
        replace_in(
            dir.path().join("src/main/java/demo/Counter.java"),
            before,
            after,
        );
        let report = check_in(dir.path(), &[]).1;
        assert_eq!(report["status"], expected, "{after}: {report}");
        let witness = report["methods"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["smallest_observed"]["static_state_differs"] == true);
        assert_eq!(witness, expected == "difference_observed", "{report}");
    }
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_decision_with_earlier_calls_is_saved_and_run_again() {
    let dir = committed_project(&[
        (
            "src/main/java/demo/Comments.java",
            "package demo; public class Comments { \
             public enum Role { MEMBER, MODERATOR } \
             public enum Answer { DELETED, NOT_FOUND, FORBIDDEN } \
             public record User(String id, Role role) {} \
             public record Comment(String id, String author) {} \
             private final java.util.List<Comment> all = new java.util.ArrayList<>(); \
             public Comment post(User user, String text) { \
               Comment made = new Comment(\"c\" + (all.size() + 1), user.id()); all.add(made); return made; } \
             public Answer delete(User actor, String id) { \
               for (Comment c : all) { \
                 if (!c.id().equals(id)) continue; \
                 if (!c.author().equals(actor.id()) && actor.role() == Role.MEMBER) return Answer.FORBIDDEN; \
                 all.remove(c); return Answer.DELETED; } \
               return Answer.NOT_FOUND; } }",
        ),
        (
            "src/main/java/demo/Book.java",
            "package demo; public class Book { \
             private final java.util.Map<String, Integer> cents = new java.util.HashMap<>(); \
             public void add(String id, int amount) { cents.put(id, amount); } \
             public void add(String id) { add(id, 1); } \
             public int of(String id) { return cents.getOrDefault(id, 0); } }",
        ),
        (
            "src/main/java/demo/Bill.java",
            "package demo; public class Bill { private final Book book; \
             public Bill(Book book) { this.book = book; } \
             public int total(String id) { return book.of(id) * 2; } }",
        ),
    ]);
    let (_, report) = run_in("questions", dir.path());
    let user =
        |id: &str| serde_json::json!({"object":"demo.Comments$User","arguments":[id,"MEMBER"]});
    let delete = "demo.Comments.delete(demo.Comments$User,java.lang.String)";
    let forbidden = serde_json::json!({"type":"enum","value":"demo.Comments$Answer.FORBIDDEN"});
    let answers = |snapshot: &serde_json::Value, post: &str| {
        serde_json::json!({"snapshot":snapshot,"answers":[
            {"method":delete,"rule":"A member deletes only their own comments.",
             "expected":[{"before":[{"method":post,"input":[user("a"),"hi"]}],
                          "input":[user("b"),{"from":0,"field":"id"}],"returns":forbidden}],
             "origin":{"kind":"user"}},
            {"method":"demo.Bill.total(java.lang.String)","rule":"A bill doubles what the book holds.",
             "expected":[{"before":[{"on":0,"method":"add","input":["d1",500]}],
                          "input":[{"object":"demo.Book","arguments":[]},"d1"],
                          "returns":{"type":"int","value":"1000"}}],
             "origin":{"kind":"user"}},
        ]})
    };

    // A mistake in a call is refused, and nothing is saved.
    let refused = answer_in(dir.path(), &answers(&report["snapshot"], "psot"));
    let error = refused["reason"]
        .as_str()
        .unwrap_or_else(|| panic!("{refused}"));
    assert!(error.contains("earlier call 1 (psot)"), "{refused}");
    assert!(!dir.path().join(".mnm/decisions").exists(), "{refused}");

    let answered = answer_in(dir.path(), &answers(&report["snapshot"], "post"));
    assert_eq!(
        answered["saved"],
        serde_json::json!(["D-0001", "D-0002"]),
        "{answered}"
    );
    let checks = |report: &serde_json::Value| {
        report["decisions"]
            .as_array()
            .unwrap_or_else(|| panic!("{report}"))
            .iter()
            .map(|d| d["check"]["state"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(checks(&answered), ["satisfied", "satisfied"], "{answered}");
    assert!(answered["decisions"][0]["orphaned"].is_null(), "{answered}");

    let comments = dir.path().join("src/main/java/demo/Comments.java");
    replace_in(
        comments.clone(),
        "&& actor.role() == Role.MEMBER",
        "&& actor.role() == null",
    );
    let (_, broken) = run_in("questions", dir.path());
    assert_eq!(broken["status"], "violated", "{broken}");
    assert_eq!(
        broken["violated"][0]["examples"][0]["observed"][0]["value"],
        "demo.Comments$Answer.DELETED",
        "{broken}"
    );

    // An earlier call that fails leaves the decision unchecked, never satisfied.
    replace_in(
        comments,
        "Comment made =",
        "if (text.length() < 9) throw new IllegalArgumentException(); Comment made =",
    );
    let (_, unreached) = run_in("questions", dir.path());
    assert_eq!(
        checks(&unreached),
        ["not_checked", "satisfied"],
        "{unreached}"
    );
    let reason = unreached["decisions_not_checked"][0]["reason"]
        .as_str()
        .unwrap();
    assert!(
        reason.contains("earlier call 1 (post) threw java.lang.IllegalArgumentException"),
        "{unreached}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_decision_states_what_a_call_changes() {
    let dir = committed_project(&[(
        "src/main/java/demo/Shelf.java",
        "package demo; public class Shelf { \
         public static class Book { private final String id; private boolean lent; \
           Book(String id) { this.id = id; } } \
         private final java.util.Map<String, Book> books = new java.util.HashMap<>(); \
         private final int[] loans = new int[1]; \
         private final java.util.concurrent.atomic.AtomicInteger seen = \
           new java.util.concurrent.atomic.AtomicInteger(); \
         private final Runnable bell = () -> {}; \
         public void add(String id) { books.put(id, new Book(id)); } \
         public void lend(String id) { \
           seen.incrementAndGet(); Book book = books.get(id); \
           if (book != null && !book.lent) { book.lent = true; loans[0]++; } } }",
    )]);
    let (_, report) = run_in("questions", dir.path());
    let lend = "demo.Shelf.lend(java.lang.String)";
    let nothing = serde_json::json!({"type":"void","value":""});
    let add = serde_json::json!({"method":"add","input":["b1"]});
    let seen = serde_json::json!({"field":"seen","from":0,"to":1});
    let lent = serde_json::json!([
        {"field":"books[\"b1\"].lent","from":false,"to":true},
        {"field":"loans[0]","from":0,"to":1},
        seen,
    ]);
    let answered = answer_in(
        dir.path(),
        &serde_json::json!({"snapshot":report["snapshot"],"answers":[
            {"method":lend,"rule":"Lending a book marks it lent.",
             "expected":[
                {"before":[add],"input":["b1"],"returns":nothing,"changes":lent},
                {"before":[],"input":["b1"],"returns":nothing,
                 "changes":[{"field":"seen","from":0,"to":1}]},
             ],
             "origin":{"kind":"user"}},
        ]}),
    );
    assert_eq!(
        answered["decisions"][0]["check"]["state"], "satisfied",
        "{answered}"
    );

    // Lending that no longer counts the loan is seen, although the call returns nothing.
    let shelf = dir.path().join("src/main/java/demo/Shelf.java");
    replace_in(shelf, "loans[0]++;", "");
    let (_, broken) = run_in("questions", dir.path());
    assert_eq!(broken["status"], "violated", "{broken}");
    let observed = &broken["violated"][0]["examples"][0]["observed"][0];
    assert_eq!(
        observed["changes"],
        serde_json::json!([
            {"field":"books[\"b1\"].lent","from":false,"to":true},
            {"field":"seen","from":0,"to":1},
        ]),
        "{broken}"
    );
    // A field that cannot be written is named, so that silence about it means nothing.
    assert_eq!(observed["unread"], serde_json::json!(["bell"]), "{broken}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_rule_behind_earlier_calls_is_asked_about() {
    let dir = committed_project(&[(
        "src/main/java/demo/Thread.java",
        "package demo; public class Thread { \
         public enum Role { MEMBER, MODERATOR } \
         public enum Answer { DELETED, NOT_FOUND, FORBIDDEN } \
         public record User(String id, Role role) {} \
         public record Comment(String id, String author) {} \
         private final java.util.List<Comment> all = new java.util.ArrayList<>(); \
         public Comment post(User user, String text) { \
           Comment made = new Comment(\"c\" + (all.size() + 1), user.id()); all.add(made); return made; } \
         public Answer delete(User actor, String id) { \
           for (Comment c : all) { \
             if (!c.id().equals(id)) continue; \
             if (!c.author().equals(actor.id()) && actor.role() == Role.MEMBER) return Answer.FORBIDDEN; \
             all.remove(c); return Answer.DELETED; } \
           return Answer.NOT_FOUND; } \
         public int count() { return all.size(); } }",
    )]);
    let (_, report) = run_in("questions", dir.path());
    let after = |report: &serde_json::Value| {
        report["questions"]
            .as_array()
            .unwrap_or_else(|| panic!("{report}"))
            .iter()
            .filter(|q| q["class"] == "after_calls")
            .cloned()
            .collect::<Vec<_>>()
    };
    let gives = |value: &str| {
        let questions = after(&report);
        let found = questions.iter().find(|q| {
            q["method"]
                .as_str()
                .unwrap()
                .starts_with("demo.Thread.delete")
                && q["examples"][0]["returns"]["value"] == value
        });
        found.unwrap_or_else(|| panic!("{report}")).clone()
    };
    // Neither can be seen on a new, empty thread.
    let refused = gives("demo.Thread$Answer.FORBIDDEN");
    let deleted = gives("demo.Thread$Answer.DELETED");
    let example = &refused["examples"][0];
    assert_eq!(example["before"].as_array().unwrap().len(), 1, "{refused}");
    assert_eq!(example["before"][0]["method"], "post", "{refused}");
    assert_eq!(example["changes"], serde_json::json!([]), "{refused}");
    assert_eq!(
        deleted["examples"][0]["changes"][0]["field"], "all",
        "{deleted}"
    );
    assert!(report["scenarios"]["ran"].as_u64().unwrap() > 0, "{report}");

    let expected = |example: &serde_json::Value| {
        let mut expected = example.clone();
        expected.as_object_mut().unwrap().remove("unread");
        expected
    };
    let answered = answer_in(
        dir.path(),
        &serde_json::json!({"snapshot":report["snapshot"],"answers":[
            {"questions":[refused["id"]],"rule":"A member cannot delete another member's comment.",
             "expected":[expected(example)],"origin":{"kind":"user"}},
        ]}),
    );
    assert_eq!(
        answered["saved"],
        serde_json::json!(["D-0001"]),
        "{answered}"
    );
    assert_eq!(
        answered["decisions"][0]["check"]["state"], "satisfied",
        "{answered}"
    );
    assert!(
        after(&answered).iter().all(|q| q["id"] != refused["id"]),
        "{answered}"
    );

    let thread = dir.path().join("src/main/java/demo/Thread.java");
    replace_in(
        thread,
        "&& actor.role() == Role.MEMBER",
        "&& actor.role() == null",
    );
    let (_, broken) = run_in("questions", dir.path());
    assert_eq!(broken["status"], "violated", "{broken}");
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_branch_that_changes_a_rule_behind_earlier_calls_is_asked_about() {
    let dir = committed_project(&[(
        "src/main/java/demo/Thread.java",
        "package demo; public class Thread { \
         public enum Role { MEMBER, MODERATOR } \
         public enum Answer { DELETED, NOT_FOUND, FORBIDDEN } \
         public record User(String id, Role role) {} \
         public record Comment(String id, String author) {} \
         private final java.util.List<Comment> all = new java.util.ArrayList<>(); \
         public Comment post(User user, String text) { \
           Comment made = new Comment(\"c\" + (all.size() + 1), user.id()); all.add(made); return made; } \
         public Answer delete(User actor, String id) { \
           for (Comment c : all) { \
             if (!c.id().equals(id)) continue; \
             if (!c.author().equals(actor.id()) && actor.role() == Role.MEMBER) return Answer.FORBIDDEN; \
             all.remove(c); return Answer.DELETED; } \
           return Answer.NOT_FOUND; } }",
    )]);
    let changed = |report: &serde_json::Value| {
        report["questions"]
            .as_array()
            .unwrap_or_else(|| panic!("{report}"))
            .iter()
            .filter(|q| q["class"] == "changed")
            .cloned()
            .collect::<Vec<_>>()
    };
    // Nothing differs from the commit, so nothing is asked about the change.
    let (_, same) = run_in_with("questions", &["--base", "HEAD"], dir.path());
    assert!(changed(&same).is_empty(), "{same}");
    assert_eq!(same["scenarios"]["not_compared"], 0, "{same}");

    // Now any member can delete any comment. A new thread is empty, so only earlier calls show it.
    let thread = dir.path().join("src/main/java/demo/Thread.java");
    replace_in(
        thread,
        "&& actor.role() == Role.MEMBER",
        "&& actor.role() == null",
    );
    let (_, report) = run_in_with("questions", &["--base", "HEAD"], dir.path());
    let questions = changed(&report);
    // The one that needs the fewest calls comes first. What a post after a delete does also differs.
    let example = &questions[0]["examples"][0];
    assert!(
        questions[0]["method"]
            .as_str()
            .unwrap()
            .starts_with("demo.Thread.delete"),
        "{report}"
    );
    assert_eq!(example["before"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(example["before"][0]["method"], "post", "{report}");
    assert_eq!(
        example["returns"]["value"], "demo.Thread$Answer.DELETED",
        "{report}"
    );
    assert_eq!(
        example["was"]["returns"]["value"], "demo.Thread$Answer.FORBIDDEN",
        "{report}"
    );

    // The answer states what the branch does now, without what it did before.
    let mut expected = example.clone();
    let fields = expected.as_object_mut().unwrap();
    fields.remove("was");
    fields.remove("unread");
    let answers = serde_json::json!({"snapshot":report["snapshot"],"answers":[
        {"questions":[questions[0]["id"]],"rule":"Any member can delete any comment.",
         "expected":[expected],"origin":{"kind":"user"}},
    ]});
    let answered = questions_in(dir.path(), &["--base", "HEAD"], Some(&answers));
    assert_eq!(
        answered["saved"],
        serde_json::json!(["D-0001"]),
        "{answered}"
    );
    assert!(
        changed(&answered)
            .iter()
            .all(|q| q["id"] != questions[0]["id"]),
        "{answered}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_code_that_is_an_enum_name_is_tried() {
    // A customer types these, and no text in the code says them.
    let dir = committed_project(&[(
        "src/main/java/demo/Cart.java",
        "package demo; public class Cart { \
         enum Code { SPRING10, SAVE5 } \
         private int off; \
         public void apply(String code) { \
           for (Code c : Code.values()) if (c.name().equals(code)) off = c == Code.SPRING10 ? 10 : 5; } \
         public int total() { return 100 - off; } \
         public static boolean known(String code) { \
           for (Code c : Code.values()) if (c.name().equals(code)) return true; return false; } }",
    )]);
    let (_, report) = run_in("questions", dir.path());
    let examples = |method: &str| {
        report["questions"]
            .as_array()
            .unwrap_or_else(|| panic!("{report}"))
            .iter()
            .filter(|q| q["method"].as_str().unwrap().starts_with(method))
            .flat_map(|q| q["examples"].as_array().unwrap().clone())
            .collect::<Vec<_>>()
    };
    let known = examples("demo.Cart.known");
    assert!(
        known.iter().any(|e| e["observed"]["value"] == "true"),
        "{report}"
    );
    let applied = examples("demo.Cart.apply");
    assert!(
        applied.iter().any(|e| e["changes"][0]["to"] == 10),
        "{report}"
    );
}

#[test]
#[ignore = "requires the local Docker image"]
fn a_call_on_a_returned_object_is_asked_about() {
    let dir = committed_project(&[(
        "src/main/java/demo/Desk.java",
        "package demo; public class Desk { \
         public static final class Ticket { \
           private boolean done; \
           public Ticket(int number) {} \
           public void resolve() { done = true; } } \
         private final java.util.List<Ticket> all = new java.util.ArrayList<>(); \
         public Ticket open() { Ticket made = new Ticket(all.size()); all.add(made); return made; } \
         public int finished() { int n = 0; for (Ticket t : all) if (t.done) n++; return n; } }",
    )]);
    let (_, report) = run_in("questions", dir.path());
    let resolved = report["questions"]
        .as_array()
        .unwrap_or_else(|| panic!("{report}"))
        .iter()
        .filter(|q| q["class"] == "after_calls")
        .filter(|q| {
            q["method"]
                .as_str()
                .unwrap()
                .starts_with("demo.Desk.finished")
        })
        .find(|q| {
            q["examples"][0]["before"]
                .as_array()
                .is_some_and(|calls| calls.iter().any(|c| c["method"] == "resolve"))
        })
        .unwrap_or_else(|| panic!("{report}"))
        .clone();
    let example = &resolved["examples"][0];
    let calls = example["before"].as_array().unwrap();
    let resolve = calls.iter().find(|c| c["method"] == "resolve").unwrap();
    assert!(resolve["on"]["from"].is_u64(), "{resolved}");

    // The calls run again when the answer is saved, and a change of the rule violates it.
    let mut expected = example.clone();
    expected.as_object_mut().unwrap().remove("unread");
    let answered = answer_in(
        dir.path(),
        &serde_json::json!({"snapshot":report["snapshot"],"answers":[
            {"questions":[resolved["id"]],"rule":"A resolved ticket counts as finished.",
             "expected":[expected],"origin":{"kind":"user"}},
        ]}),
    );
    assert_eq!(answered["counts"]["decided_by_user"], 1, "{answered}");
    assert_eq!(answered["counts"]["violated"], 0, "{answered}");
    let path = dir.path().join("src/main/java/demo/Desk.java");
    let source = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, source.replace("if (t.done) n++", "if (false) n++")).unwrap();
    let broken = questions_in(dir.path(), &[], None);
    assert_eq!(broken["counts"]["violated"], 1, "{broken}");
}

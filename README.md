![Make No Mistakes (MNM) — compare Java behavior with mnm check](assets/header.svg)

<p align="center">
  <a href="LICENSE">MIT license</a> &nbsp; · &nbsp; Rust CLI &nbsp; · &nbsp; Java 21 &nbsp; · &nbsp; Gradle &nbsp; · &nbsp; Docker
</p>

**Run the same inputs against two versions of your Java code.** MNM shows the smallest difference it observed and flags tests that may have lost assertions.

<p align="center">
  <a href="#run-it">Quick start</a> &nbsp; · &nbsp; <a href="#reading-the-result">Reading the result</a> &nbsp; · &nbsp; <a href="benchmarks/0a/README.md">Pilot results</a> &nbsp; · &nbsp; <a href="AGENTS.md">Agent instructions</a> &nbsp; · &nbsp; <a href="docs/roadmap.md">Roadmap</a>
</p>

## for humans only

tests pass and something still broke? yeah.

try the [ByteUnits demo](#run-it). change `>=` to `>` and the output for `1024` goes from `1 KiB` to `1,024 B`. mnm finds the input that exposes it.

it's an early pilot written in rust. it works, but on small stuff.

where it's going: ai writes the code and the tests, everything is green, and you still don't know if it does what you wanted. mnm should find every behavior nobody decided on, ask you about it, remember the answer and make sure a test protects it. that part isn't built yet. [how it should work](docs/question-loop.md).

### what works (and what doesn't)

- works: small gradle java libraries, single or multi-module. outside libraries need `--fetch`
- it checks public static methods (1 to 4 params), public constructors (1 to 8 params, including Java records), public instance methods on public concrete classes with a supported public constructor (0 to 8 params, the method itself 0 to 4, including `void`, preferring the simplest constructor), and public methods of public enums, [called on each constant](#enum-methods). "public" here is about the class: in a public class it also runs the protected and package-private methods and constructors, not the private ones. supported params: the 8 primitives and their boxed types, `String`, enums, `BigDecimal`, `LocalDate`, `LocalDateTime`, `Instant`, `YearMonth`, `byte[]`, `ByteBuffer` and [objects mnm can build](#built-objects) from those. what a call writes into a `byte[]`, `ByteBuffer` or built object is compared too. a method may also [return an object](#returned-objects) of your code or a library
- doesn't (yet): spring, databases, collections, objects made out of other objects, all of that
- without `--fetch`, a module that needs an outside library is skipped and listed
- if you changed a method, a field or a class and mnm couldn't verify it, the result is never "no difference". usually it's `inconclusive`, and you get the list in `unverified_changes`. comments and formatting don't count. after each instance-method call mnm hashes each receiver field (never printing raw field values). if a field is unreadable or the field set changed, equal outputs don't cover the change, and methods left out by the run budget appear in `not_run`
- `mnm check` and plain `mnm audit` read test sources. choose `mnm audit --junit4` or `mnm audit --junit5` to run project tests
- "no difference found" doesn't mean it's safe. it means these inputs didn't find one

### run it

you need git, rust 1.90+ and a C11 compiler to build the parser. running Java comparisons also needs Docker with Linux containers. Java comes inside the container.

```sh
git clone https://github.com/TrueJacobG/make-no-mistakes.git
cd make-no-mistakes
docker pull mirror.gcr.io/library/gradle:8.14.3-jdk21
cargo install --locked --path .
mnm --help
```

want to see it catch something first? this changes one `>=` to `>` in a copy of a real library:

```sh
git clone https://github.com/JakeWharton/byteunits.git benchmarks/0a/byteunits
mnm demo benchmarks/0a/byteunits changed
```

look for input `1024`: it goes from "1 KiB" to "1,024 B".

then point it at your own repo. run it from a folder docker can mount, it writes temp files there:

```sh
mnm check path/to/repo
mnm check path/to/repo --base release   # compare against a specific branch
mnm check path/to/repo --fetch          # download the libraries your build asks for
```

it does run your code. inside docker with no network, but still: only point it at code you've read and trust.

`--fetch` is the exception. it runs your gradle build scripts in a container **with** network. they could send the source somewhere, or reach your local network and services running on your own machine. your home folder and git-ignored files stay out of it.

### recheck every test

```sh
mnm audit path/to/repo
mnm audit path/to/repo --base main
```

This reads Java tests in every supported module, including files you didn't edit. It works without Docker and never runs the build. Open `test_signals.files[].methods` to see which tests changed, lost assertions or might be skipped. Each entry has source lines and an unverified expectation. Check `assertion_findings` for constant checks, self-comparisons and missing fluent matchers, even in untouched tests. The same [source review](docs/test-auditing.md#current-pilot) runs during `mnm check`.

A completed audit returns `review_required` or `no_signals_observed`. Missing or incomplete method inventory returns `inconclusive` and exit code 2. A clean scan cannot tell you whether the expected values are correct.

### run the tests too

For a trusted single-module project using plain JUnit 4, run this from a Docker-mountable directory.

```sh
mnm audit --junit4 path/to/repo --base main
```

This executes code from **both revisions** in separate offline containers. MNM runs the current tests against both versions of production code. If the tests changed, it also runs the previous tests against both versions. Look at [the four results](docs/test-auditing.md#optional-junit-4-execution) together. If the old test fails only on new code while the new test passes everywhere, check whether the requirement changed before accepting the new expectation.

For JUnit 5, [provision the standalone jar](docs/test-auditing.md#junit-platform-setup), then run `mnm audit --junit5 path/to/repo --base main`. This runner also supports JUnit 4 through Vintage. See the [public controls](benchmarks/audit/README.md).

### which assertions catch a change?

```sh
mnm audit --junit5 --assertions path/to/repo
mnm audit --junit4 --mutate 3 path/to/repo
```

Both commands run trusted project code. `--assertions` counts how often individual assertion statements complete in disposable test copies. `--mutate 3` also tries up to three one-operator production changes. Either option works with either runner. The [experiment report](docs/test-auditing.md#assertion-tracing-and-mutation) links failed assertions to source lines without printing expected or actual values. A surviving mutation deserves investigation. A passing assertion can still encode the wrong rule.

### is the expected value even right?

```sh
mnm review path/to/repo
mnm review path/to/repo --assess < assessment.json
```

mnm lists every assertion it recognizes and the doc lines your agent can cite. your agent reads them, says `supported`, `conflict` or `unclear`, and mnm checks the citations point at real lines. citations from files you haven't committed are flagged. it can't check the agent read them right, and it never authorizes a test change. [the format](docs/test-auditing.md#review-against-documentation).

### run everything once

```sh
mnm explore path/to/repo
```

no reference, no comparison: every method mnm can call gets sampled inputs, and what each call returned or threw is saved under `.mnm/.local/explore/`. it has no 128 method limit, it works in batches, and if it stops you just run it again. methods that failed are tried again too. change the sources and it starts over. it's the raw material for `mnm questions`. it takes `--fetch` like `check` does.

the report counts what ran and lists what didn't: `failures`, `not_run`, `skipped` (same [reasons](#changed-members)) and `uncompiled` modules. the saved files hold the values your code returned, strings included, so treat them like your code. they're ignored by git.

### ask about it

```sh
mnm questions path/to/repo
```

runs the same exploration and turns it into questions: one for each method, parameter, kind of input and outcome. kinds are things like negative, zero, empty, missing, or next to a number in your code.

```json
{"id":"demo.Shipping.cost(int)#0:limit:10000","class":"limit:10000",
 "examples":[{"input":[10000],"observed":{"type":"int","value":"0"}}],
 "merged":[[10000],[10001],[2147483647]],"observations":35,"state":"open"}
```

on a branch, add `--changes` and it asks only about [what you changed](docs/question-records.md#questions-for-a-branch). older questions are counted apart.

you get every question, exceptions first. returned text is shown here (`check` still hides it), cut after 200 characters. `not_checked` lists what mnm couldn't run and why. object state isn't asked about, and neither is a method that returns an object, because an answer can't state one yet. expect many: a small parser library gave 182.

answer them by sending json back:

```sh
mnm questions path/to/repo --answer < answers.json
```

```json
{"snapshot":"copied from the report","answers":[
  {"questions":["demo.Shipping.cost(int)#0:negative"],
   "rule":"Reject negative totals.",
   "expected":[{"input":[-1],"throws":"java.lang.IllegalArgumentException"}],
   "origin":{"kind":"user"}}]}
```

- each answer is saved as a file under `.mnm/decisions/` in your project. commit them. nothing ever deletes one, a new answer can `replaces` an old one by its id.
- `origin` is `user`, or `source` with a `reference` and a `revision`, like a ticket. they're listed apart. the user wins over a source, two sources that disagree leave the question open.
- every question an answer settles needs at least one of its inputs in `expected`.
- if anything is wrong, or the code or the decisions changed since that `snapshot`, nothing is saved.
- every run checks each decision against what the code did on its inputs. a decision the code contradicts is listed under `violated` with the expected and the observed result, and its question is not counted as decided. one that couldn't be checked (method gone or renamed, it takes other types, or the input wasn't run again) is listed under `decisions_not_checked` with the reason. it never counts as decided, and nothing is dropped.
- `status` is `violated`, `needs_answers`, `decisions_not_checked` or `decisions_hold`, in that order. a decision is only checked on inputs this run observed. no test is linked or checked yet.

### reading the result

you get json. look at:

- `status`: `difference_observed`, `no_difference_observed` or `inconclusive`
- `smallest_observed`: the smallest input where old and new disagree, preferring one where the result differs
- `result_difference_count`: how many of the differing inputs return or throw something else. `0` with a nonzero `difference_count` means only the object's state or what was written into an argument differs
- `changed_members`: what happened to each method and constructor you added, edited or removed. [the results and skip reasons](#changed-members)
- `test_signals`: tests that look weaker (lost assertions, disabled, deleted)
- `partial`: `true` means not everything got checked

exit code `0` means it ran, **even if it found a difference**. `2` means it couldn't tell.

### changed members

each entry is `{"module": ".", "member": "demo.Box.add(int)", "result": ...}`, with one result per method or constructor:

| `result` | meaning |
|---|---|
| `compared` | ran on both sides, and the result covers the change |
| `new` | only exists after the change, and ran |
| `removed` | only exists before it |
| `failed` | ran, but with an error or an unstable or incomplete result |
| `not_run` | left out by a run limit |
| `skipped` | mnm can't run it. `reasons` says why, and `access` is `public`, `protected`, `package` or `private` |
| `not_compiled` | its module didn't build, or a file needed to tell couldn't be read |

a skipped member lists every reason that applies:

| reason | meaning |
|---|---|
| `not_public` | the method or constructor is private |
| `access_narrowed` | it is seen from fewer places than before, so callers can lose it, whatever it returns |
| `owner_not_public` | its class or an enclosing class isn't public |
| `owner_abstract` | needs an object of an abstract class or interface |
| `enum_receiver` | an enum's constructor, or a method inside one constant's body that the enum doesn't declare |
| `no_supported_constructor` | no constructor that isn't private takes only supported types |
| `constructor_without_parameters` | a constructor with nothing to vary |
| `too_many_parameters` | more than four for a method, or eight for a constructor |
| `parameter_type:T` | mnm can't build a `T` |
| `return_type:T` | mnm can't compare a `T`: a JDK type such as `Object`, a list or an array |
| `static_without_parameters` | a static method with nothing to vary |
| `unsafe_name` | its name can't be passed to the runner |
| `ambiguous_overload` | overloads that mnm can't tell apart by their simple type names. no `access` |

`reasons_from: "before"` means the reasons describe the old version: the new one has none, but there was nothing to compare it with.

only changes to methods and constructors are listed. changed fields and other declarations are in `unverified_changes`, and so is every member here that isn't `compared`. methods inside an enum constant's body, or inside an anonymous class in a field initializer, count as part of their class's declarations. without a reference the list is empty, and when a run fails there is no list.

### returned objects, lists and optionals

when a method returns an object of a class from your code or a library, mnm compares what its fields hold, private ones included, without calling its methods. a difference shows the class name and a short digest of the contents, never the field values. the method is `inconclusive` when the object can't be read, like a lambda, an anonymous class or a `File` inside, or when a class inside it declares other fields than before. a returned `List`, `Set`, `Map`, `Collection` or `Optional` is compared by what it holds and by its kind, so a list you can no longer add to is a difference. handing out the list the object keeps differs from handing out a copy, except when a static field keeps it. other JDK types returned directly, like `Object` and arrays, are still skipped.

### built objects

when a method or constructor takes an object of a class from your code or a library, mnm makes one with its simplest public constructor that takes only primitives, boxed types, `String`, enums, dates or `BigDecimal`, up to eight of them. null is tried too. objects inside objects aren't built. if a call changes the object, `argument_differences` says which one. the method is `inconclusive` when no compared call got a real object, for example because the constructor refused every value, when the object can't be read afterwards, or when both versions change it and its class declares other fields than before. `explore` and `questions` leave these methods out, because an answer can't state an object yet.

### enum methods

an instance method of a public enum is called on every constant, and a report names the constant in `constructor_input`. the constants are shared by all calls to that method, so when a call changes a field of any constant, the method is `inconclusive`. `explore` and `questions` leave enum methods out, because an answer can't state a constant yet.

### static fields

mnm also looks at what a call leaves in the static fields of the method's class and its superclasses. if the two versions write something different, you get `static_state_differs`. when what's written depends on the calls before it, like a running total, mnm can't compare it and the result is `inconclusive`. static fields of other classes, files and printed output are still not looked at.

### license

[MIT](LICENSE). do what you want with it.

---

## the details

the rest is the full reference and the spec for where this is going. humans welcome, agents start at [AGENTS.md](AGENTS.md).

MNM is an open-source CLI for finding gaps between what an application does, what people decided it should do and what its tests verify. The first target is Java 21+ with Gradle. Spring applications with Postgres, Liquibase and RabbitMQ come after plain Java code. The implementation is a Rust core with a thin Java helper that runs application methods. See the [pilot results](benchmarks/0a/README.md) and the [roadmap](docs/roadmap.md).

### How `mnm check` works

- Reference selection uses the merge base with an explicit target, otherwise the local origin/HEAD when it has a distinct merge base. With no distinct branch base, local Java changes compare against HEAD. A clean checkout compares the last commit with its first parent. Without a parent, only the candidate is explored. Inspect `selection` and `reference` and override guesses for release branches. No Git fetch is performed.
- The candidate includes current tracked and non-ignored untracked Java files, including edits and deletions. The final working copy wins over staged content. Symlinked Java sources are refused. Build script changes are outside the comparison unless `--fetch` is given. A committed HEAD is required, plus a Gradle build or settings file at the root.
- `--fetch` gets external libraries. For each side it copies the commit or working tree into a disposable container, without ignored files, symlinks, submodules, `.git` and files named like credentials (`.env*`, `*.pem`, `*.key`, `*.jks`, `local.properties` and similar). A `gradle.properties` is copied, including any repository password in it. There the image's Gradle 8.14.3 (never the project's wrapper) configures the build and resolves the `compileClasspath` and `runtimeClasspath` of every project of the root build. If that build fails and the wrapper pins Gradle 4.9 or later, up to 8.x and other than 8.14.3, MNM builds once more in the official image with that version, on JDK 8 for Gradle 4, JDK 11 from Gradle 5, JDK 17 from Gradle 7.3 and JDK 21 from Gradle 8.5. The image tag decides the patch release: a pin such as `7.5` gets Gradle 7.5.1. It reads only the version number from the wrapper, and never pulls an image: the report names the one to pull. Build scripts and plugins run with network access, including to services on your machine, so use it only on a build you would run anyway. The container gets no home folder, proxy settings or writable host folder. Each build has 2 GB of memory and 10 minutes, but no disk limit. Jars are downloaded again on every run. If the build fails, the report gives the last error block Gradle printed, cut to 600 characters. MNM takes passwords out of URLs, and the values that any `gradle.properties` names as credentials. It cannot know a secret written in a build script, and Gradle quotes the line that fails. It also misses a URL password with a space in it. A build script can also print anything, so treat that text as untrusted. After a failed fetch, `check` still compares what compiles without libraries, on both sides alike. Such a run can report a difference, never the lack of one: `reason` says the fetch failed, and a module that needs a library is listed under `uncompiled_before` or `uncompiled_after`. `explore` and `questions` stop instead.
- Each module then compiles and runs against its own jars, offline. `dependencies` reports how many jars each side got. A library that does not resolve fails the whole fetch. Included builds get no libraries, and a build that needs `.git` will fail. So will one that needs a JDK the two builds above do not offer. Any uncommitted edit counts as a local change. A module whose jars changed counts as edited, and when anything but Java sources changed, modules that do not compile are listed in `unverified_modules`.
- A method that hits a missing class (`NoClassDefFoundError` and other linkage errors) is reported as failed, not compared.
- Modules are found by layout: every path whose first `src` directory is followed by `main/java` or `test/java`, outside `buildSrc`. Modules nested under a top-level `src/` and custom source directories are missed without notice. Settings files are not read, so sample projects in the tree are picked up too. Each module compiles with `javac` against the modules that already compiled, until no more compile. Modules that need something else, and modules defining the same class as another one, are listed in `uncompiled_before` and `uncompiled_after`, which makes the result partial. `unverified_modules` lists those that compile on one side only, and ones with a changed method or declaration and no method compared. They rule out `no_difference_observed`, even when the edit is covered through callers elsewhere. `module-info.java` is ignored.
- `unverified_changes` lists added, edited and removed methods and constructors that were not verified, including constructors and instance methods whose post-call receiver state was unreadable or changed schema, or that could not be constructed on any sampled input, so any entry rules out `no_difference_observed`. `Class (declarations)` stands for everything else in a class: fields and constants, initializer blocks, its header and annotations. `unverified_files` names the files concerned. The two sides are matched on javac's parse tree, so comments and formatting are not changes. An import counts only where its name is used, except a wildcard import, which counts for its whole file. Overloads whose parameter types share a simple name cannot be told apart, so a change to one is listed even when it was compared. A listed method can still be exercised through callers elsewhere, including a private one. `module-info.java` is ignored, `package-info.java` counts only for its annotations, and the compiler-written `values` and `valueOf` of enums are not compared. When nothing compiles or the run fails, there is a `reason` and no list.
- To catch effects through unchanged callers in small projects, the pilot checks eligible public static methods, public 1–8 argument constructors (including Java records and compact constructors), and eligible instance methods on public concrete classes with a supported public 0–4 argument constructor (fresh object per call, preferring a constructor with only `int`, `long`, `boolean`, `String` or enum parameters, then other primitives and boxed types, then buffers, then built objects, and then the fewest parameters). Each side compiles in Docker for discovery and again for execution. Reflection inventories declared constructors (1+ parameters on public concrete non-enum classes) and methods, including overloads. Static methods take one to four parameters mixing primitives, their boxed types, `String`, enums, `BigDecimal`, `LocalDate`, `LocalDateTime`, `Instant`, `YearMonth`, `byte[]`, `ByteBuffer` and [built objects](#built-objects) and return a primitive, boxed type, `String`, enum, date, `BigDecimal` or [object](#returned-objects), or `void` when they take a `byte[]`, `ByteBuffer` or built object. Instance methods take zero to four of those parameters and may also return `void`. A `void` method on a class with no fields, static or not, is covered only when a sampled call changes a buffer argument or the two versions differ. After every constructor call that constructs an object and every instance-method call that finishes normally or throws an application exception (non-`ExceptionInInitializerError` linkage errors and oversized return strings abort the target), the helper hashes each non-static receiver field structurally without calling user code, reporting only field names (`state_differences` / `unreadable_fields`) and never raw field values or digests. A field holding a lambda is unreadable, because its class name changes between runs. When an instance method uses a parameterized constructor, inputs where the constructor throws on both sides are skipped, one-sided constructor throws count as unmatched, and witnesses include `constructor_input`. Static methods share each side's 128-method budget with constructors and instance methods, prioritizing changed members first and then other members of changed classes. Constructors, instance methods, and static methods that use another primitive, a boxed type a buffer or a built object, when left out by the 128-method, 8 MB plan, 60-second time, or 1.8 MB output caps, are listed in `not_run` and rule out `no_difference_observed`. Unsupported signatures, unmatched methods and failing sides are reported separately. Only run this on reviewed, pure public examples. Qualifying signatures cannot establish purity. JVMs share writable scratch within one side. Reports may contain numeric examples and source names.
- Look at `methods`, `changed`, `partial`, `failed`, `candidate_only`, `reference_only`, `not_run` and both unsupported lists. Each matched method or constructor reports the number of differing inputs and smallest observed witness; constructors include `"kind": "constructor"`, instance methods include `"receiver": "new object per call"` (and `"constructor"` plus `"constructor_input"` on witnesses/samples when constructed with arguments), and matched constructors/instance methods include `"state"` (`complete`, `unreadable`, `schema_changed` or `not_compared`). General string outputs are redacted. Test links are source hints. No project tests run. A partial result can exit 0. No sampled difference does not prove equivalence. Inconclusive or failed checks exit 2.
- Read `changed_tests` and [`test_signals`](docs/test-auditing.md#current-pilot) even when production behavior looks unchanged. The pilot scans every Java test source under each `src/test/java`, including untouched files. It flags lost assertion calls, fewer test markers, `@Disabled` and `@Ignore` markers, missing recognized assertions and deleted files. These hints do not change the behavior verdict or exit code. Review changed expectations manually, even when counts match.
- Combined probes use numeric hints from changed production lines, signed edges, seeded numbers, both booleans, enum constants, null references and synthetic strings including empty, Unicode, whitespace and selected lengths. Small products run exhaustively. Larger products use up to 400 cases per method and set `truncated`. See [typed sampling](docs/input-generation.md). This is a conservative method sweep, not the planned precise impact graph or test audit.

### Pilot setup and demo

Run from the MNM root with Rust 1.90+ and a C11 compiler, Git and a local Linux Docker engine with access to this directory. The container supplies Java 21, and Gradle for `--fetch`. On a fresh machine provision the image and the public sample once. Skip the clone if already present.

```sh
docker pull mirror.gcr.io/library/gradle:8.14.3-jdk21
git clone https://github.com/JakeWharton/byteunits.git benchmarks/0a/byteunits
git clone --revision=20c623a91051a3ea0e75c218dc6aa44233b3d246 https://github.com/JakeWharton/byteunits.git benchmarks/0a/check-byteunits
cargo build --locked --release
./target/release/mnm check benchmarks/0a/check-byteunits
```

With those prerequisites in place, run the prepared demo.

```sh
./target/release/mnm demo benchmarks/0a/byteunits changed
```

Look for input 1024, which changes from “1 KiB” to “1,024 B” in an intentionally altered copy. The clone stays untouched. For a real comparison of two unmodified commits, run the control.

```sh
./target/release/mnm compare benchmarks/0a/byteunits 20c623a^ 20c623a com.jakewharton.byteunits.BinaryByteUnit format long
```

### Pilot CLI

Use `mnm --help` for JSON command discovery or `mnm check --help` for comparison options and exit codes. Both accept `-h` and work without Git, Docker or a checkout.

- `mnm questions [repo] [--changes | --base REF] [--fetch] [--answer] [--protection]` explores, then prints open `questions`, `decided_by_user`, `decided_by_source`, `violated`, `decisions_not_checked`, `decisions`, `not_checked` and `counts`. `--answer` reads up to 1 MB of JSON from standard input and saves decisions. `--protection` runs the test each decision names and [checks that it fails](docs/question-records.md#protecting-tests) when the decided behavior changes. Exit 2 means a refused answer, a failed method or nothing observed.
- `mnm explore [repo] [--fetch]` runs the current version alone. A saved batch is reused only by the same MNM build, image, sources and libraries. Progress for anything else is deleted. MNM refuses to use `.mnm/.local` if Git tracks a file in it or a folder there is a link. Exit 2 means a method failed or nothing ran.
- `mnm compare REPO BEFORE AFTER CLASS METHOD int|long [STRATEGY]` reads local committed revisions. Supply the actual target pair and fully qualified class. No checkout or branch mutation.
- `mnm demo REPO [STRATEGY]` uses the pinned Java-era ByteUnits commit and injects one boundary change in memory.
- `mnm plan 47329` previews combined probes around numeric constants without Docker. `mnm doctor` checks local image availability only.
- Strategies are `random`, `boundary`, `changed` and default `combined`. JSON goes to stdout. Exit 0 means the comparison ran, including when a difference was found. Exit 2 means inconclusive or invalid invocation.
- Only use public or explicitly approved synthetic source in trusted local clones. The pilot supports small Gradle source trees with standard Java layout and the supported signatures described above. Manual `compare` and `demo` retain the single int or long interface and take no external libraries. It compiles with `javac` inside the container. Without `--fetch` it does not execute the project's own Gradle logic or resolve dependencies. Project tests run only with an explicit audit runner. No mode proves correctness. Run the [pilot checks](benchmarks/0a/README.md) before relying on a new environment.

### A change that passes every test

A discount used to apply at 100. A change moves the comparison from ≥ 100 to > 100. Tests for 50 and 150 still pass. Both branches execute. Only 100 distinguishes the two rules.

MNM should identify 100, find callers that can supply it, audit the unchanged tests and retrieve the basis for the old rule. If the confirmed contract includes 100, report a regression. If no independent evidence settles the threshold, ask one focused question. Never silently rewrite the expected value to match the change.

### Start here

| Reader or task | Reading path |
|---|---|
| New contributor | [Vision](docs/vision.md) → [Question loop](docs/question-loop.md) → [Roadmap](docs/roadmap.md) |
| Agent taking over | [Agent instructions](AGENTS.md) → [Work plan](docs/work-plan.md) → [Code map](docs/code-map.md) |
| Building the next steps | [Question records](docs/question-records.md) · [First version](docs/mvp-architecture.md) · [Decision register Q1–Q73](docs/decisions/index.md) · [Requirements](docs/product-requirements.md) · [Persistent knowledge](docs/knowledge-and-persistence.md) · [Acceptance matrix](docs/acceptance.md) |
| Determining whether to trust a change | [Verification](docs/verification-model.md) · [Test auditing](docs/test-auditing.md) · [Incremental analysis](docs/incremental-analysis.md) |
| Using MNM from an agent | [Agent workflow](docs/agent-integration.md) · [FF integration](docs/ff-integration.md) · [CLI and configuration](docs/configuration.md) |
| Measuring MNM on real projects | [Reach count results](benchmarks/reach/summary.md) · [Reach count protocol](benchmarks/reach/README.md) · [Question study protocol](benchmarks/questions/README.md) · [Application count results](benchmarks/application/summary.md) · [Application count protocol](benchmarks/application/README.md) · [Open source contributions](docs/open-source.md) |
| Checking terminology | [Glossary](docs/glossary.md) · [Worked example](docs/reference-scenario.md) |
| Later, not needed to finish Java | [Architecture](docs/architecture.md) · [Behavior analysis](docs/behavioral-analysis.md) · [Application models](docs/application-models.md) · [Simplification](docs/simplification.md) · [Technical research](docs/technical-research.md) |

### First usable version

An agent changing a Gradle project should be able to ask three questions in one check. Which inputs distinguish the old code from the new? What happens at the boundaries of a brand-new method? Did a test lose protection? Whatever nobody has decided becomes a question. A difference needs interpretation. A finite run without differences cannot certify equivalence.

Start with [MVP architecture](docs/mvp-architecture.md). Follow [differential execution](docs/differential-execution.md) or [new behavior exploration](docs/behavioral-exploration.md) through [input generation](docs/input-generation.md), [comparison and grouping](docs/comparison.md), [shrinking](docs/shrinking.md) and [execution isolation](docs/execution-isolation.md). The optional [FF integration](docs/ff-integration.md) belongs to Full Framework.

### Requirements for planned execution

Reading this specification requires no tools. The following prerequisites describe the intended experiments and product. There is no validated installation matrix yet.

| External prerequisite | When needed |
|---|---|
| Git and access to relevant history | Resolve the target and reconstruct previous behavior on demand |
| Project-compatible JDK, targeting Java 21+ | Compile the project and run the thin Java helper. Supply the JDK externally. |
| Gradle through the project's wrapper and available build dependencies | Build compatible isolated snapshots and run project tests. Gradle only. |
| An approved isolation environment | Run untrusted builds, fixtures, tests and methods. Docker or a compatible runtime is a candidate. Provider selection is open. |
| PIT, JaCoCo and controlled agent access | Relevant comparison workflows in the benchmarks. No model account is required for deterministic MNM analysis. |
| Rust toolchain | Future contributors building the core from source |

Do not vendor a JDK or prebuilt application binaries. Document exact supported versions and any additional dependencies here when validated. `mnm doctor` only checks for the local Docker image today. It should later diagnose every missing prerequisite before execution.

### Next milestone

The [reach count](benchmarks/reach/summary.md) showed that MNM reaches little of ordinary code yet, mostly because projects do not build. The [question loop](docs/question-loop.md) has now [run on a real library](benchmarks/loop/brigadier/README.md), with 33 questions still open. That run did not show whether the questions are worth answering. The next milestone is a [study](benchmarks/questions/README.md) of that on changes an AI wrote, before MNM supports more Java. The [work plan](docs/work-plan.md) splits this into tasks, and the [roadmap](docs/roadmap.md) lists every step until Java is finished. The earlier 0A study was [replaced](docs/decisions/index.md) before it ran.

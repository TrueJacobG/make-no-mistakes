# Test auditing and executable evidence

Every check audits tests. Initial adoption treats each existing expectation as an unverified claim. Reassessment applies equally to tests written by humans and agents. Preserve an independent account of why an outcome is expected.

## Current pilot

The source check ships in both `mnm check` and `mnm audit [repo] [--base REF]`. The optional execution mode is described below. Sections from “Find the tests” onward describe the intended audit. After Git snapshots load, `test_signals.files` lists the union of Java files under every module's `src/test/java` in path order, including unchanged helpers. A missing side has null counts. `has_reference` distinguishes a missing baseline from a file addition. `flagged_files` counts paths with one or more signals. The report remains available if Docker or production compilation fails. `executed` stays false in source-only mode.

| Signal | Reason to investigate |
|---|---|
| `test_source_removed` | A path disappeared. Check for a move first. |
| `test_marker_count_dropped` | Fewer common JUnit test annotations appear in the file. |
| `assertion_count_dropped` | At least one recognized call name occurs less often. Replacing assertEquals with assertNotNull triggers this even if total calls stay constant. |
| `disable_marker_added` | The number of Disabled and Ignore annotations increased against a known baseline. |
| `disable_marker_present` | At least one such marker remains without a measured increase. |
| `no_recognized_assertion` | Test annotations appear but the file contains no recognized assertion call. |

The file scanner strips ordinary comments and quoted literals and counts a [fixed set of names](../src/test_signals.rs), plus JUnit 4 `@Test(expected = ...)`. It does not resolve Java symbols or parse assertion arguments. Helper assertions, Mockito `verify` and custom annotations may be missed. Unrelated methods with the same names may be counted.

### Individual test methods

The [Java parser](../src/test_methods.rs) matches annotated methods by file, enclosing class path and method name. Each entry includes before and after line numbers and an `unverified` expectation. Method signals include the applicable count checks above, plus the following.

| Signal | Reason to investigate |
|---|---|
| `assertion_changed` | Recognized expression tokens changed without a drop in named call counts. Inspect arguments, fluent matchers, expected exceptions and inline parameter data. New assertions can trigger this too. |
| `test_added` or `test_removed` | A method appeared or disappeared. Renames can produce both. |
| `conditional_execution` | A recognized assumption or conditional JUnit annotation can skip the test. This does not establish that it was skipped. |

Inspect `methods[].assertion_findings` separately from `signals`. Each finding includes a candidate source line and contributes to the flagged method and file counts. These checks also apply when there is no reference or the test never changed.

| Finding | Reason to investigate |
|---|---|
| `constant_assertion` | A supported single-argument boolean or null check uses a literal, or both arguments of an equality or identity check are literals. Even a failing comparison of two constants does not observe application behavior. |
| `same_operand` | A two-argument equality or identity assertion compares the same simple identifier twice. Repeated method calls are deliberately excluded because two calls can observe different state. |
| `standalone_assert_that` | A one-argument `assertThat(x);` statement has no terminal matcher. Inspect the resolved assertion library. |

These patterns are source hints, including when a custom method shares a JUnit name. The scanner deliberately skips ambiguous optional message overloads. Check the actual contract before changing any expectation.

The scanner compares tokens in memory, ignoring comments and whitespace outside literals. It never writes assertion arguments to the report. It considers enclosing class disable markers, common conditional annotations, selected assumption calls and inline source annotations. It cannot resolve method references, external data, custom runners, helper semantics or every framework. A fluent assertion with a missing matcher can still appear valid without a baseline.

`method_entries` counts the union across snapshots. `flagged_files` includes method findings. A syntax error, duplicate test name in the same class, unsupported nesting or a file larger than 1 MB can make a file incomplete. In that case the file counters remain available and `method_scan_complete` is false. Read `incomplete_files` separately from findings. An audit with incomplete files or zero recognized entries exits 2. All audit results are partial. No expectation has been verified by execution.

Plain `mnm audit` reads only test sources in a Gradle Git checkout, including test-only projects. It uses the same revision rules as check, except that local production edits alone do not select HEAD. Use `--base HEAD` to compare explicitly with the current commit. It rejects `--fetch`. No project code runs. Changes to tests must still be confirmed individually.

`changed_tests` and `test_signals` cover Java files under `src/test/java` directories only. Review changes to test resources and other source sets in the Git diff. Review every `changed_tests` entry even if there are no signals. Neither a flag nor its absence settles whether an expectation is correct. Never change an existing expectation without confirmation.

## Optional JUnit 4 execution

Run `mnm audit --junit4 [repo] [--base REF]` only when both the reference and current code and tests are trusted. Put the flag immediately after `audit`. Local production changes also affect automatic reference selection in this mode. MNM never downloads libraries or invokes project build scripts here. It uses the [offline sandbox](execution-isolation.md), Java 21, the Gradle image’s JUnit 4.13.2 and Hamcrest Core 1.3. Only a single root module with ordinary Java sources and these libraries is supported. No project resources, annotation processing, additional dependencies or Gradle-specific configuration are supplied.

Each available combination gets its own disposable container. Read these fields under `junit4`.

| Tests | Production | Result path |
|---|---|---|
| Current | Current | `candidate_tests.candidate` |
| Current | Reference | `candidate_tests.reference` |
| Reference | Current | `reference_tests.candidate` |
| Reference | Reference | `reference_tests.reference` |

Identical suites run once per production version. Without a reference only the candidate pair runs. Each summary contains the JUnit run, failure, ignored and failed-assumption counts. The helper discovers classes declaring JUnit 4 test methods, suppresses messages and stack traces, and returns counts only. Matching totals cannot prove which methods ran. Parameterized invocations may hide missing tests. A single run cannot rule out flakiness.

`test_signals.executed` means at least one test run was reported. Check each cell separately. Missing Docker, unsupported layouts, compilation or execution errors, zero tests and mismatched marker totals make the result inconclusive. Failed assertions, assumptions or ignored tests require review when the matrix is otherwise complete. Source findings survive a blocked run. Counts are observations, never verified expectations. No existing test is edited.

## JUnit Platform setup

For Jupiter and Vintage, download the pinned console standalone jar from Maven Central once outside the analyzed checkout. Use an absolute path. Keep the executable jar outside Git.

```sh
export MNM_JUNIT5_JAR="$HOME/junit-platform-console-standalone-1.12.2.jar"
curl -fSL https://repo.maven.apache.org/maven2/org/junit/platform/junit-platform-console-standalone/1.12.2/junit-platform-console-standalone-1.12.2.jar -o "$MNM_JUNIT5_JAR"
mnm audit --junit5 path/to/repo --base main
```

The runner checks the jar against SHA-256 `329bd10288875a74d04c9ca6b7c9889c265ddf87b21a9ea42a7f7392f391472a` inside the offline container before using it. Missing or incompatible prerequisites leave execution inconclusive. The same trust and single-module restrictions as the JUnit 4 runner apply. Read the matrix under `junit5`. The runner counts distinct class and method names separately from invocations, so parameter rows can share a method. Missing method counts, failed or skipped containers and zero starts prevent a complete run. Aggregate totals cannot establish which individual cases ran. Dynamic tests, custom engines, inherited methods and extensions may require project-specific configuration.

## Assertion tracing and mutation

These experiments are opt-in. Use `mnm audit --junit4 --assertions [repo] [--base REF]` to trace the current suite, or replace `--assertions` with `--mutate N` to trace and mutate. Both also work with `--junit5`. The runner flag must come first. The same offline isolation rules apply to every execution.

1. Run the normal comparison matrix. Require a complete, passing candidate suite on candidate production code with no ignored tests or failed assumptions. An incompatible cross-run keeps the overall result inconclusive but does not erase usable candidate evidence.
2. Parse test sources with Tree-sitter. Wrap recognized standalone assertion statements in disposable copies. Count normal completions and caught `AssertionError` instances, rethrowing each error. The original expression, its arguments and its expected value stay intact. The working tree is never written. Two instrumented runs must repeat the same counts and match the original candidate summary. A compilation failure or inconsistent result blocks conclusions.
3. For mutation, select up to N sites in deterministic traversal order, comparisons before arithmetic. Each variant starts from the original production snapshot. Operators swap inclusive and exclusive bounds, equality and inequality, addition and subtraction, or multiplication and division. No combinations. Run each executable variant twice in separate containers. The limit is 1–24 sites. Check `eligible_operators` and `truncated`. Each site adds up to two container runs. The 90-second sandbox limit applies separately to each run.
4. Read `experiment.assertions` by ID, repository path and one-based line and byte column. `completed` and `assertion_errors` are per control run. A statement that never completes or already throws a caught assertion error needs review. `recognized_calls` counts assertion names excluding explicit fail calls and JUnit 4 expected annotations. A mismatch with traced sites prompts review. Name matching cannot identify every library or custom assertion. Assignments, embedded calls and nested assertions may be absent or grouped under an enclosing expression. A normal return does not prove a fluent chain checked anything.
5. Read each `experiment.mutants` entry. A stable failure with comparable run counts is `killed`. Stable passing runs mean `survived`. Compilation errors, changed test counts, timeouts and disagreements are `inconclusive`. A survivor might be equivalent, unreachable or insufficiently tested. The tool does not establish which explanation applies. `failed_tests` counts runner failures. `failed_assertions` lists IDs with additional assertion errors. Errors during argument evaluation may be counted. A runner failure without any traced assertion error cannot be attributed to an assertion.

This is a bounded source mutation experiment. It does not run PIT, measure branch coverage or determine whether the expected value matches an independent requirement. Do not infer correctness or a mutation score for all operators from a sample. `expectations_verified` remains false. See the [public control reports](../benchmarks/audit/README.md).

## Find the tests

Index production and test source sets, integration suites, generated tests and shared fixtures separately. Use naming and package conventions to discover candidates, then combine references, constructors, injection, mocks, calls, assertion data flow, entry points, previous records and observed execution. Record why a link exists.

A change to A always investigates an associated ATest even if untouched. CustomerCheckoutIntegrationTest may protect DiscountCalculator through several callers. A changed fixture may invalidate multiple suites. Inspect parameterized cases and dynamic tests where supported. When resolution is incomplete, expand selection or expose the missing link. An empty match list is not proof of no tests.

## Audit dimensions

| Question | Example of suspicious evidence | Follow-up |
|---|---|---|
| Is the expectation correct? | Method and test both reject age 18 despite an inclusive eligibility rule | Compare independent intent, present the distinguishing case and seek confirmation |
| Does the assertion observe the effect? | A non-null order after applying a discount | Trace the asserted value to the discount or its consequence |
| Can it detect a defect? | Changing ≥ to > survives | Check reachability and add the threshold case when relevant |
| Is the expected value independent? | Test repeats the production formula | Seek a known example, independent property or external contract |
| Can the check be bypassed? | Conditional assertion or swallowed exception | Establish execution conditions and inspect failure behavior |
| Is the boundary realistic? | A mock returns exactly the value asserted | Determine which real behavior remains under test |
| Is it redundant? | Five examples in one equivalence class | Compare obligations, mutants, effects, diagnostic purpose and domain stories |
| Is it testing owned behavior? | Checking the standard library alone | Retain checks of application configuration, mapping or assumptions |
| Is it reliable? | Shared database, execution order, clock, random seed, race or remote service | Reproduce in isolation and record conditions. Preserve intermittent failures. |

These patterns justify investigation. A mock may correctly verify an interaction contract. Similar examples can protect distinct domain rules. A failed assertion and a suspect implementation do not identify which expectation is correct.

## Behavioral coverage

For a threshold of 100, inputs 50 and 150 cover both branches. They cannot distinguish ≥ from >. Consider 99, 100 and 101, domain extremes and invalid requests. If an enforced range is 1–10,000, zero belongs at the rejecting boundary. Do not require a pure calculation to handle zero unless another current path permits it.

Classify each reachable expectation as protected, partially protected, uncovered, disputed or blocked. Keep excluded scenarios with the reason for exclusion. Count unknowns alongside the denominator. One example can protect multiple obligations and one property test can exercise a class of inputs. A large number of trials alone does not prove a universal property.

## Selecting a test layer

| Behavior | Preferred initial candidate | What it can miss |
|---|---|---|
| Pure arithmetic and predicates | Unit, parameterized or property-based | Actual request validation |
| Domain rule or transition | Domain test | Transaction and mapping semantics |
| Service orchestration | Service or component test | Proxy behavior and real persistence |
| HTTP binding, validation, serialization | Controller integration | External service state |
| SQL, constraints and rollback | Disposable database integration | Provider effects outside the transaction |
| External assumptions | Contract test and controlled simulation | Real provider compliance |
| Critical user journey | End-to-end test | Precise fault localization |

Build a candidate matrix from meaningful assertions, path fidelity and faults detected. Estimate runtime, setup, flakiness, coupling, maintenance and diagnostic cost. A proposed heuristic selects tests that cover the most important outstanding obligations at acceptable cost, then checks remaining gaps. Exact weighted set cover is unnecessary for the first version.

If a checkout integration test verifies a discount is wired in, a separate unit test may still protect all threshold cases. If two tests have the same meaningful coverage, preserve any unique intent or failure localization before proposing consolidation. Avoid one-test-per-method quotas.

## Execution and mutation

1. Establish a clean baseline run, separating application failures, failed setup, unavailable services, skipped cases and intermittent outcomes.
2. Link individual tests to observations where possible. Aggregate coverage cannot establish which test made which assertion.
3. Target meaningful variations such as boundary comparison, negation, arithmetic replacement, missing increment, removed save or altered return.
4. Record killed, survived, uncovered, timed out, invalid and inconclusive outcomes separately. A surviving mutation may be equivalent, unreachable, inadequately observed or a true gap. Require evidence before excluding it.
5. A killed mutant demonstrates sensitivity to a change. It cannot certify the business expectation. Recheck survivors against contracts and reachable scenarios.
6. Generate the smallest synthetic witness. Choose an isolated method, validator, controller, database or service simulation appropriate to the claim. Record model assumptions, environment, seed if relevant and result. Do not use production effects or raw user data.

A fresh audit reopens prior technical conclusions, including test-to-behavior mappings. Preserve the provenance of human decisions. Avoid collecting production traffic. Optional future instrumentation may add observations but cannot prove an unseen path impossible.

## Non-negotiable approval boundary

Before changing an existing test expectation, show the old and proposed behavior, scope, evidence, conflicting sources and lost protection. Obtain explicit user confirmation even when the change seems obvious. This includes changed expected values, broadened exception classes, weaker matchers, snapshot refreshes, narrower input sets, disabled tests, mock substitution or removal of unique assertions. If equivalence is uncertain, treat the edit as potentially changing expectations.

Analysis may flag an incorrect test automatically. A proposal, test run, passing mutation score or earlier general authorization to implement does not confirm the expectation change. Preserve unresolved disagreements for later review.

## First release and test skeletons

The MVP prioritizes changed, weakened, deleted and indirectly affected expectations. Match old and current assertions to protected behavior. A structural edit is a reason to investigate. Equivalent helper extraction may preserve the guarantee. Full mutation orchestration and universal test attribution remain subject to experiments. PIT and JaCoCo can be comparison evidence before native product integration.

Offer an optional test skeleton from a [minimized example](shrinking.md). Include the construction recipe, operation, distinguishing input, source finding and candidate observation channels. If intent is unknown, leave the assertion explicitly unresolved and keep the draft outside the active suite. Never insert a vacuous passing test. Once a rule is established, the agent selects the layer and assertions, reuses local conventions, checks for duplicate protection and executes the authorized change.

For a discount changing at 100, a draft can identify the exact amount and two observed results. Only the independent rule determines which value to assert. Approval to add a test does not authorize replacing an existing expectation. [Experiment 0C](experiment-0c.md) measures whether this protection adds value.

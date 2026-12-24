# Work plan

**On pause since 2026-12-24.** Start nothing here unless the user asks to resume, including tasks marked ready. The statuses below are the ones from that day. The [roadmap](roadmap.md) says why.

The [roadmap](roadmap.md) says what to build and in which order. This page splits it into tasks an agent can pick up. Read the [agent instructions](../AGENTS.md) and the [code map](code-map.md) first.

## How to take a task

1. Pick the first task marked **ready** whose dependencies are done. Check open pull requests and branches so two agents do not build the same thing.
2. Work on one branch per task. In that pull request change the task's status here, and update the docs that describe the behavior you changed.
3. Meet every line under “Done when”. Add tests for new behavior. Never change an existing test expectation without the user's confirmation.
4. If the task turns out wrong or too large, say so in the pull request and edit this page. Do not quietly deliver less.

| Status | Meaning |
|---|---|
| ready | Can start now |
| waiting | Needs another task first |
| paused | Do not start. The task it depends on may change or cancel it. |
| in progress | Somebody has a branch |
| needs the user | Blocked on a [decision](#decisions-only-the-user-can-make) |
| done | Merged |

Tasks that edit the same files should run one after another. Most tasks in steps 1 to 3 touch `src/check.rs` or `java/Probe.java`.

## Overview

| Task | Status | Depends on |
|---|---|---|
| [1.1 Say why a method was skipped](#11-say-why-a-method-was-skipped) | done | Nothing |
| [1.2 Reach counter](#12-reach-counter) | done | 1.1 set the report fields |
| [1.3 Run and publish the reach count](#13-run-and-publish-the-reach-count) | done | 1.2 |
| [2.1 Run a whole repository without a reference](#21-run-a-whole-repository-without-a-reference) | done | 1.1 |
| [2.2 Turn observations into questions](#22-turn-observations-into-questions) | done | 2.1 |
| [2.3 Save answers](#23-save-answers) | done | 2.2 |
| [2.4 Recheck decisions](#24-recheck-decisions) | done | 2.3 |
| [2.5 Check the protecting test](#25-check-the-protecting-test) | done | 2.3 |
| [2.6 Questions for a branch](#26-questions-for-a-branch) | done | 2.4 |
| [2.7 Prove the loop end to end](#27-prove-the-loop-end-to-end) | ready | 2.9 |
| [2.8 Write the study cases](#28-write-the-study-cases) | done | Nothing |
| [2.9 Run the question study](#29-run-the-question-study) | done | 2.8 |
| [2.10 Count methods in real applications](#210-count-methods-in-real-applications) | done | Nothing |
| [2.11 One answer for a whole project](#211-one-answer-for-a-whole-project) | ready | 2.9 |
| [3.x Normal Java code](#step-3-normal-java-code) | paused (Q71) | a passing study |
| [`mnm estimate-audit`](#estimate-an-audit) | waiting | 2.7 |
| `byte[]` and `ByteBuffer` parameters | done | [Pull request 15](https://github.com/TrueJacobG/make-no-mistakes/pull/15) |

## Step 1: measure

### 1.1 Say why a method was skipped

**Problem.** `unsupported_before` and `unsupported_after` list signatures without a reason. The report also never lists changed methods that were compared, only the changed ones that were not (`unverified_changes`). A count cannot be built from that.

**Build.** Give every skipped method and constructor one reason. Report every changed member with its result. `inventory` in `java/Probe.java` decides what is skipped, and `list` and `behavior` in `src/check.rs` read it.

| Reason to report | When the helper skips today |
|---|---|
| `not_public` | The method or constructor is private |
| `access_narrowed` | It is seen from fewer places than before, so callers can lose it |
| `owner_not_public` | The class or an enclosing class is not public |
| `owner_abstract` | Abstract class or interface, for an instance method |
| `enum_receiver` | Instance method of an enum or of one of its constants |
| `no_supported_constructor` | No constructor that is not private takes only supported types |
| `too_many_parameters` | More than eight. Until Q80, more than four for a method |
| `parameter_type` | A type the helper cannot build. Include the type. |
| `return_type` | A type the helper cannot compare. Include the type. A static `void` method counts here unless it takes a `byte[]` or `ByteBuffer`. |
| `static_without_parameters` | Static method with no parameters |
| `unsafe_name` | A name that would break the wire format |
| `constructor_without_parameters` | A constructor with no parameters. Added while building the task. |
| `ambiguous_overload` | Overloads whose simple type names match, so they cannot be told apart. Added while building the task. |

**Built.** The report has `changed_members`, described in the [command reference](commands.md#changed-members).

**Done when**

- Every skipped entry has a reason, and type reasons name the type.
- Several reasons can apply. Report all of them in a fixed order, so a count does not depend on which check ran first.
- Constructors without parameters, and those of abstract, enum and non-public classes, are not listed at all today. Changed ones get a result too.
- Each changed method and constructor appears once with its result: compared, failed, not run, skipped or not compiled.
- The existing fields keep their names and meaning. New fields are described in the [command reference](commands.md).
- One test per reason, and one showing that a changed private method is reported as `not_public`.

### 1.2 Reach counter

**Build.** A small tool that runs `mnm check` on recorded commits and adds up the results. Follow `examples/score_0a.rs`, which is a separate example and not part of the CLI. The input, output and counting rules are in the [reach protocol](../benchmarks/reach/README.md).

**Done when**

- Running it twice on the same input gives the same totals.
- A commit that fails to build or crashes MNM is counted, never dropped.
- A test covers the counting with recorded sample reports and needs no Docker.

**Built.** `examples/reach.rs`, run as described in the [reach protocol](../benchmarks/reach/README.md#running).

### 1.3 Run and publish the reach count

**Do.** Follow the [reach protocol](../benchmarks/reach/README.md) with the recorded projects. Read a project's code before running it.

**Done when**

- Results for all five projects are in `benchmarks/reach/`, including those where nothing worked.
- A summary ranks the reasons by how many changed methods each one blocks.
- [Step 3](#step-3-normal-java-code) is reordered to match, and the roadmap status is updated.

**Built.** The [summary](../benchmarks/reach/summary.md) and both results files.

## Step 2: question loop

The behavior is described in [the question loop](question-loop.md). The [record format](question-records.md) describes the questions, answers and saved decisions. Tasks 2.1 to 2.6 are built. What is left is to find out whether the questions are useful, and to act on the answer.

### 2.1 Run a whole repository without a reference

**Problem.** `mnm check` explores without a reference only when a repository has no parent commit. New methods show one input for each distinct outcome, and at most 12 of them. For the shipping fixture that is 0 and 10000, so the result for a negative total is lost. More than 128 public static methods with the older parameter types on one side stop the whole run with an error.

**Build.** A way to run the current version alone over every supported method, in batches.

**Done when**

- A fixture with more than 128 such methods completes, and every method is either run or listed with a reason.
- The outcome of every input is available to the next step.
- A run that is interrupted can continue without repeating finished batches, and notices when the source changed in between.
- `mnm check` behaves as before.

**Built.** `mnm explore`, described in the [command reference](commands.md#run-everything-once). Each batch compiles the project again, so a large one spends much of its time compiling. The listing of one repository still has to fit 2 MB.

### 2.2 Turn observations into questions

**Build.** The proposed `mnm questions` command. Group outcomes using the [starting rule](question-records.md#what-counts-as-one-question).

**Done when**

- The shipping fixture in the record format gives exactly the questions listed there.
- Every observed outcome belongs to a question or a decision. A test checks that nothing is left over.
- A method that returns text shows it in the question, following the [text rules](question-records.md#text-results). `mnm check` still hides text.
- Methods that could not run are listed as not checked, with the reason from task 1.1.
- The same source gives the same question IDs in the same order.
- The rule was tried on one library from the reach count. The pull request says how many questions it produced and shows ten of them unedited.

**Built.** `mnm questions`, described in the [command reference](commands.md#ask-about-it). On `brigadier` it gave 182 questions for 43 methods. The most repeated one is a constructor that accepts a missing text, after which each method throws. Asking that once would be a better rule, which is now [task 2.11](#211-one-answer-for-a-whole-project).

### 2.3 Save answers

**Build.** Accept answers as JSON on standard input, as `mnm review --assess` does, and save them as [decisions](question-records.md#saved-decision). Reuse the checks in `assess` in `src/review.rs`: a snapshot key, bounded text and rejection of the whole input on any error.

**Done when**

- Answers from the user and from a source are kept apart and listed apart.
- Two sources that disagree leave the question open and show both.
- A stale snapshot, an unknown question or a malformed answer changes nothing on disk.
- A decision can replace an earlier one and keeps a link to it. Nothing is deleted.

**Built.** `mnm questions --answer`, described in the [record format](question-records.md#answer). Task 2.4 checks them.

### 2.4 Recheck decisions

**Build.** Run each decision's examples against the current code and set its [state](question-loop.md#states).

**Done when**

- Changing `>=` to `>` in the fixture reports the decision about 100 as violated, with the expected and observed result.
- A decision whose method is gone is listed for review and never dropped.
- A decision that cannot be run is not checked. It never counts as decided.

**Built.** Every `mnm questions` run compares each decision's examples with what the exploration observed for the same inputs. The state, the `violated` list and `decisions_not_checked` are in the [record format](question-records.md#question). It does not call a method on an input the exploration did not run, so such a decision is not checked. A fixture test changes `>=` to `>` and reports the decision about 100.00 as violated.

### 2.5 Check the protecting test

**Problem.** The JUnit runners return totals for the whole suite. They cannot run one named test or say which test failed. They accept a single root module with no outside libraries.

**Build.** Run the test linked to a decision. Then change the decided behavior in a disposable copy and require that test to fail. `src/experiment.rs` already swaps operators, but across the whole project. It has to be limited to the decided method.

**Done when**

- A test asserting the result at 100 is reported as protecting. A test asserting only at 50 is not.
- If no available change alters the decided result, the report says protection is unconfirmed.
- The working copy is never edited, and no existing test is changed.

**Built.** `mnm questions --protection`, described in the [record format](question-records.md#protecting-tests). It runs the one JUnit 4 or 5 method a decision names, then changes operators in the decided method, and the result at each expected input alone. A fixture test reports the test at 100.00 as protecting and the one at 50.00 as not. It works on a single root module with no outside libraries. Constructors and nested classes are not changed yet, and JUnit 5 has no Docker test.

### 2.6 Questions for a branch

**Build.** The same command against a target branch, using the reference selection that `mnm check` uses.

**Done when**

- A changed threshold gives one question that shows both results and asks whether the change was intended.
- A new method gives the same questions as in a full run.
- A question raised through an unchanged caller in another module is included.
- Older open questions are counted separately and do not make the branch look finished or unfinished.

**Built.** `mnm questions --changes`, or `--base REF`, described in the [record format](question-records.md#questions-for-a-branch). Fixture tests cover the four points, and also behavior that hung on a number only the old code has.

### 2.7 Prove the loop end to end

**Do.** Take one project from the [question study](../benchmarks/questions/README.md) to zero open questions, after the study is scored. The user approved its tickets, so they can say what was intended. A library from the reach count cannot show this (Q73).

**Done when**

- The run, the answers, the unchecked list and the tests are recorded.
- A later change that breaks a decision is reported.
- [Agent integration](agent-integration.md) and the README describe the real commands, and step 2 is marked done in the roadmap.

**So far.** The [run on brigadier](../benchmarks/loop/brigadier/README.md) is recorded: 167 of 200 questions decided, and a breaking change reported. 33 are open, so step 2 stays unfinished. No test could be checked for protection, because of the libraries they use. The 33 questions can stay open: the user does not own that library's intent. Projects in the study use only JUnit, so protection can be checked there.

### 2.8 Write the study cases

**Do.** Write the tickets, documents and key for the ten cases and two rehearsals in the [question study protocol](../benchmarks/questions/README.md#cases). Change no MNM code.

**Done when**

- The tickets are in `benchmarks/questions/cases/` and `cases.json` lists them.
- The user has approved the tickets and the key.
- The key is stored outside the repository, and its SHA-256 is committed.
- `prompts.md` holds the prompts for each role, tried on the two rehearsals.

**Built.** The [cases](../benchmarks/questions/cases.json), the [prompts](../benchmarks/questions/prompts.md) and a runner, `benchmarks/questions/run.py`.

The first ten cases became examples to develop against, because MNM was changed against their builds before any scored run. Ten new cases and a new key replaced them on 2026-12-24, and the user approved both. Their starting projects compile and pass their tests with `javac` and the JUnit jar in a container without a network. Task 2.9 then ran them.

### 2.9 Run the question study

**Before the first scored case.** MNM now passes objects, objects made of other objects, lists and sets (Q75), and `questions` asks about returned objects, lists, sets and optionals (Q78). MNM then gets [earlier calls](#212-calls-before-the-question) (Q79) and, after the first stop rule check, three more things (Q80). Add nothing else, and record MNM's revision. The summary says that MNM's developer ran MNM on the first ten built cases and extended it against them, and that the scored cases are ten newer ones.

**Dry run.** After Q78, `questions` asked about the ticket's method in 9 of the 10 built cases, but in most of them the questions cannot show the rule at work. MNM calls one method on a new object, so a thread, a workspace or a scoreboard is empty. Some inputs that would have to differ, such as two dates, never do. Decide what to do about this before the first scored case. The user chose to build [earlier calls](#212-calls-before-the-question) and to write new study cases afterwards (Q79).

**Do.** Follow the [protocol](../benchmarks/questions/README.md#running). An agent that has seen the key cannot be the builder, A, B or the judge.

**Done when**

- Results, the key and the summary are published, including misses and cases MNM could not run.
- The summary names the row of the [decision table](../benchmarks/questions/README.md#what-the-result-decides) that applies.
- The roadmap and the status of step 3 here follow that row.

**Result.** Run on 2026-12-24. The [result](../benchmarks/questions/summary.md) is that the loop finds things but costs too much: MNM's arm found 12 gaps the plain agent did not, and 29% of its items were noise, over the limit of 20%. So the questions are to be improved and the study repeated with ten new cases. A control run afterwards, the same second pass without MNM, found 23 useful gaps against 31 with MNM, so most of the lead is MNM's. Two rules for what the agent should ask were then tried on the same cases, and [neither met the mark](../benchmarks/questions/summary.md#trying-to-lower-the-noise).

### 2.10 Count methods in real applications

**Do.** Follow the [application count protocol](../benchmarks/application/README.md). It reads source and runs nothing, so it can go on beside 2.8 and 2.9.

**Done when**

- The projects, rejections, counts and the agreement between the two labelers are published.
- The summary names the row of its decision table that applies, and the user has been asked if it is not the first.

**Result.** The [summary](../benchmarks/application/summary.md) has the counts. Plain code is 17.6% of the changed units that are not trivial, and 19.7% without the largest commit. That is the middle row, so the user chose what happens: plain Java is finished before Spring (Q76).

### 2.11 One answer for a whole project

**Problem.** The same question comes back for many methods. On `brigadier`, 28 of 200 questions were about a missing value. Each needs its own answer today, because one answer covers questions of one method only.

**Build.** An answer that covers a class of input in the whole project, such as “null is never allowed” (Q77). Write the record format down first, and show the user an example before building it. Do not start before the study is scored. Its result may change what is worth building.

**Done when**

- One answer settles every question it fits, now and in code added later, and the report lists what it covers.
- A method that behaves differently is reported as breaking the answer, with the input and the result.
- An answer about one method wins over the project-wide one, and the report shows both.
- A method MNM could not run is not checked. It never counts as settled.
- The number of questions on `brigadier` before and after is recorded.

### 2.12 Calls before the question

**Build.** The [design](setup-calls.md), one pull request per step: run and replay a list of calls, show what a call changed, generate scenarios, compare them across a branch (Q79).

**Built.** All four steps: an answer can state earlier calls and what the call changes, a saved decision runs them again, `mnm questions` makes scenarios up and asks about what only they reach, and `--changes` runs them on both versions. Maps are written in changes only; a returned map is still not asked about. The [stop rule](setup-calls.md#the-stop-rule-checked) was checked on 2026-12-24 and failed: five of ten, not six. The user chose to add three things and check once more (Q80): names of enum constants as text, methods of up to eight values, and calls on returned objects. The [second check](setup-calls.md#the-second-check) passed with seven of ten, which is weaker evidence because MNM was changed against those builds. The study then got new cases, which the user approved ([task 2.9](#29-run-the-question-study)).

**Done when**

- The [acceptance case](acceptance.md) for Q79 passes.
- On the ten old study builds, the questions show the ticket's rule at work in at least six, judged without the answer key. If they do not, report that and stop before new cases are written.

## Step 3: normal Java code

**Paused** (Q71). The [result](../benchmarks/questions/summary.md) is that the loop finds things but costs too much, so step 3 does not continue yet. A measurement that is already running may finish and be published. Do not add input types or Gradle versions to raise the reach count. Bug fixes are fine. The object, list and set inputs, the returned values and the earlier calls, with the three things of Q80, are the last support added before it runs (Q75, Q78, Q79, Q80).

Two things the reach results show beyond their summary:

- The first fetch fixes gave 13 more commits a member list, but reached only 2 members that neither earlier run had reached. Both are in the large `java-jwt` commit.
- After the object work, 53 skipped members have exactly one reason left, up from 22. For 31 of them it is `no_supported_constructor`, and 26 of those are in the large `java-jwt` commit. Building objects from other objects would look better in the total than it is.

The [reach count](../benchmarks/reach/summary.md) sets this order. Take the gaps from the top. "Members" counts the skipped members each one blocked, out of 86 in two projects, and they overlap.

| Order | Gap | Members | Where it stops today |
|---|---|---|---|
| 1 | Building the project. Report why a fetch failed, keep what compiles without it, and fetch with a Gradle that fits the project. | Not counted: 47 of 80 commits gave no member list in the [repeat](../benchmarks/reach/summary.md#repeat-after-the-first-fetch-fixes), down from 60 | A failed fetch now reports Gradle's error, and is retried with the Gradle the project pins, 4.9 to 8.x, when that image is pulled. After a failed fetch `check` compares what compiles without libraries; `explore` and `questions` still stop. |
| 2 | Objects as parameters and results, constructors that need them, and methods on enum constants | 42, and 17 need nothing else | Started: `check` compares a returned object of the project or a library by a digest of its fields, builds an object argument with a public constructor that takes up to eight plain values or other such objects, three deep, and runs an enum's instance methods on each constant. `explore` and `questions` ask about methods that take such an object, and leave out those that return one or run on an enum constant. The [repeat](../benchmarks/reach/summary.md#repeat-after-objects-and-enum-methods) on the same commits reached no more members: two moved from skipped to inconclusive, and the rest still need an object MNM cannot make. Objects made of other objects came with the question study's blockers. |
| 3 | Files, paths and streams, with `void` methods that only write them | 48, and 8 need nothing but files and `void` | New. `supports` and `decode` in `java/Probe.java`, `domain` in `src/cases.rs`. What was written must be compared. |
| 4 | Lists, sets, maps, `Optional`, and arrays other than `byte[]` | 12 | Started: `check` compares a returned `List`, `Set`, `Map`, `Collection` or `Optional` by what it holds and by the kind of container. A `List`, `Set` or `Collection` of values or objects can be passed in, which came with the question study's blockers. Maps and arrays cannot. |
| 5 | `BigDecimal`, `BigInteger`, `UUID`, dates and times | None in this count | Started for the question study: `BigDecimal`, `LocalDate`, `LocalDateTime`, `Instant` and `YearMonth` are passed in and compared. `BigInteger`, `UUID` and the other time types are not. |
| 6 | Code written by annotation processors, such as Lombok | None in this count | `java/Build.java` compiles with `-proc:none` on purpose. A processor is untrusted code, so this needs a design that keeps [isolation](execution-isolation.md). |
| 7 | Tests with outside libraries or several modules | Not counted | `run` in `src/junit.rs` refuses them |
| 8 | Resources and generated sources | Not counted | Never staged |

41 members were also blocked because they are not public. Since Q74 MNM runs the protected and package-private members of public classes. Private members and package-private classes are still skipped.

For each new type decide how it is built, compared, shown and shortened, and add it to [input generation](input-generation.md) and [comparison](comparison.md). A type is supported only when results that differ are reported as different and equal ones are not.

**Step done when** the reach count is repeated on the same commits, the main blockers are gone and the before and after totals are published.

## Steps 4 to 7: the real application

These are not split into tasks yet. Split each one here before starting it, using what the step before it taught.

| Step | Settle first | First useful result |
|---|---|---|
| 4. Spring, Postgres, Liquibase | Annotation processing from step 3. How the application is built and started offline. How images are pinned. How a request is described and a changed row compared. | One controller with one table. Send a request at a boundary and ask about the response and the stored row. |
| 5. RabbitMQ | How to tell that a consumer has finished | One consumer. Deliver a message twice and ask about the second result. |
| 6. Failures | Which failures can be injected repeatably | A database error after a message was sent |
| 7. Final check | The projects, the planted bugs and the passing score, agreed with the user before running | A written protocol |

## Estimate an audit

**Problem.** Nobody can tell how long an audit will take before starting it.

**Build.** `mnm estimate-audit`. Count the lines and methods an audit would cover and print a rough time range, such as “about 5–15 min”, for a full audit and for an incremental one. For each, give the time MNM's commands take and the time an agent needs to read the findings and settle open questions (Q70). Build it when the whole audit exists. Until then the agent's part could only be a guess.

**Done when**

- It runs no project code and finishes much faster than the audit it estimates.
- The full estimate counts the whole repository. The incremental one counts what the branch changes against its target.
- The ranges come from recorded runs, and the output says how many. Parts it cannot estimate are listed.
- A recorded run that falls outside its range is kept as evidence for the next version.

## Decisions only the user can make

| Decision | Needed by | Until then |
|---|---|---|
| The passing score for the final check | Step 7 | Do not run it |

Ask these in plain words with an example. Record the answer in the [decision register](decisions/index.md).

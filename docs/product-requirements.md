# Product requirements

These requirements describe intended product behavior across milestones. [Roadmap](roadmap.md) defines delivery order. [Acceptance](acceptance.md) gives observable checks. Examples of output do not freeze the interface.

## First release boundary

The [question loop](question-loop.md) is the core (R17). The [first version](mvp-architecture.md) delivers it for plain Java methods, with selected slices of the requirements below. For R02, R05–R08, R14–R16 start with changed production and tests, missed boundaries, expectation protection, controlled execution and structured results. For R03, R04, R09 and R10 start with observations, stored examples, uncertainty and reviewable findings. R01 covers plain methods first and grows with each [roadmap](roadmap.md) step. R12 application execution follows ordinary Java code. R11 cascading simplification and R13 performance analysis come after Java is finished. Keep the same standard for affected evidence in every supported scope. Never report an unsupported requirement as satisfied.

Q38–Q69 refine delivery and benchmark responsibilities. See [acceptance](acceptance.md) for executable examples to implement later. The first release is scoped to methods in Gradle Java applications, including constructible domain objects. Starting a Spring application comes in roadmap step 4.

## Required capabilities

| ID | User outcome | Minimum evidence in a report |
|---|---|---|
| R01 | Adopt an existing repository without trusting its prior tests | Source and test inventory, entry points, unsupported areas, full audit and durable baseline |
| R02 | Inspect a branch or working tree at file or method granularity | Target, merge base, analyzed snapshot, starting units, expanded scope and reasons |
| R03 | Understand a behavior from origin to consumer | Inputs, relationships, branches, results, exceptions, side effects, reachable callers and affected consumers |
| R04 | Distinguish safe, incorrect and uncertain behavior | Property, assumptions, evidence, limitations and a witness or explanation |
| R05 | Reassess existing tests independently | Expectation provenance, meaningful assertion, mutation evidence where applicable, reliability and redundancy assessment |
| R06 | Keep tests and production coupled in both directions | Mapped and missing counterparts including unchanged, indirect and deleted tests |
| R07 | Require executable protection without test duplication | Scenario-to-obligation-to-test links and residual gaps |
| R08 | Preserve user authority over intent | Grouped questions, recorded answers, explicit approval for any existing expectation change |
| R09 | Maintain knowledge across runs and agents | Stable identities, dependency fingerprints, decisions, acknowledgments, revalidation and fresh audit |
| R10 | Work through findings at a chosen pace | Priority, affected behavior, resolution candidates, history and separate change/repository status |
| R11 | Simplify without changing required behavior | Local or cascading scope, dependencies, impact report, preservation evidence and unresolved comparisons |
| R12 | Detect application-level failures | Supported Spring, configuration, SQL, persistence, lifecycle, concurrency and failure semantics identified by version and scope |
| R13 | Detect avoidable resource costs | Workload assumptions, cost bounds when possible, potential impact and measurement gaps |
| R14 | Integrate with humans and external agents | Readable summaries and equivalent structured evidence with drill-down, independent of FF |
| R15 | Analyze safely under incomplete information | Compilation provenance, missing models, blocked execution, unknown conclusions and protected data |
| R16 | Support controlled counterexamples | Synthetic inputs, path, expected versus actual outcome, reproduction status and isolation conditions |
| R17 | Resolve behavior nobody decided | Every observed undecided behavior with its input and result, sources checked, the answer and its origin, the protecting test, and what could not be checked |

## User journeys

**Initial adoption.** A developer opens an existing Gradle application. Discovery identifies modules, source sets, tests and relevant configuration. A full check audits production and tests. MNM asks about every undecided behavior it found. The developer can stop at any time and continue later from the saved answers. The audit is finished when no question is open and every decision has a test. First-run results cannot be called unchanged relative to an invented baseline.

**Agent-assisted feature.** An agent checks the current change against its actual target branch. It reads affected contracts before proposing tests, investigates untouched callers and tests, generates missing distinguishing cases and reruns verification. It looks for answers in the collected tickets, specifications and notes, then asks the user about everything still undecided. It pauses for expectation changes. The change is done when no question it raised is open and each decision has a test. A feature can pass with visible older debt when that debt has not expanded and does not invalidate required evidence.

**Review of inherited tests.** A fresh full check disregards cached conclusions. For a test and implementation agreeing on a disputed threshold, the report shows where the expected value came from. A passing run and a killed mutant do not settle the business question.

**Refactoring.** A user chooses whether to consider a local change or follow simplifications through callers. Compare outcomes, exceptions, persistence, effects and guarantees. List newly required decisions and retain rejected suggestions with reasons.

## Delivery boundaries

MNM checks and reports by default. Analysis alone grants no permission to edit applications, execute untrusted builds, update snapshots, use production services, stage files or publish anything. Agent workflows apply separately authorized changes. No external account or model should be necessary to inspect deterministic results. Unavailable external knowledge remains an explicit gap.

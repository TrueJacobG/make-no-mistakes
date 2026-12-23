# Measuring and validating MNM

The reach count comes first and needs no AI model. The question study is next, because the [question loop](question-loop.md) now works on plain methods (Q71). An [application count](../benchmarks/application/README.md) of changed methods in Spring projects ran beside it. Experiments 1–5 qualify technology for [later capabilities](roadmap.md#later-capabilities) and run only when a roadmap step needs them. The reach count and the application count have run. Their results are in the [reach summary](../benchmarks/reach/summary.md) and the [application summary](../benchmarks/application/summary.md).

Use authorized, disposable execution environments. Never use live customer data or production endpoints. Gradle only. For each run record the project and revision, tool and dependency versions, platform, settings, results, misses, false reports, blocked cases, duration and peak memory. Compare like-for-like snapshots. Record unsupported cases instead of silently excluding them.

## Reach count

**Question.** On ordinary code, how many changed methods can MNM compare, and what stops it on the rest?

Five small open source projects are recorded, with up to 20 commits each. The [protocol](../benchmarks/reach/README.md) has the projects, the commits, the counting rules and the files to produce. MNM first has to say why it skips a method, which is [task 1.1](work-plan.md#11-say-why-a-method-was-skipped).

There is no pass mark. The result orders the work on normal Java code and gives later steps a number to improve.

## Question study

**Question.** Do MNM's questions expose real bugs or missing decisions that the author, the agent and the tests overlooked?

Use small projects and changes with known outcomes, including changes with nothing wrong. Keep the later fix hidden from the agent. Give one agent the usual tools and another the same tools plus MNM.

| Count | Meaning |
|---|---|
| Questions that exposed a confirmed bug | Main benefit |
| Questions that exposed a missing decision | Main benefit |
| Questions a collected source already answered | The lookup failed |
| Repeated or meaningless questions | Noise. Q40 proposed at most 20%. |
| Known bugs with no question | Misses |

The [protocol](../benchmarks/questions/README.md) sets the sample, the scoring rules and the threshold. It was written before any case. Every open question is still shown to the user. Reduce noise by improving questions and lookup, never by hiding questions.

This replaces [0A](history/experiment-0a.md) (Q67). [0B](history/experiment-0b.md) asks a similar question about new code from public history and is not scheduled. [0C](history/experiment-0c.md) stays a separate proposal about test quality. The [benchmark methodology](benchmark-methodology.md) still applies to blinding, records and noise.

## 1. Link source to compiler evidence

**Question.** Can a Rust consumer connect source occurrences to Java declarations, compiled methods and unchanged tests without maintaining its own Java compiler?

Prepare a tiny multi-module Gradle application targeting Java 21. Exercise Kotlin and Groovy build scripts as separate fixtures. Include production, ordinary tests, custom integration sources, overloads, inheritance, generic bridges, records, lambdas, generated getters, constant references and a deliberately broken edit. Include an indirectly named test.

Compare Tree-sitter declarations and SCIP Java definitions and references against a manually labeled manifest. Use actual build artifacts for descriptors. Confirm test indexing and custom processors. Distinguish unresolved dynamic dispatch from missing declared binding.

**Pass condition.** Every required link in the declared supported subset is correct. Ambiguous or unsupported cases are exposed. A field-only change rediscovers the unchanged test referencing the inlined constant. An incomplete build does not attach stale evidence. If SCIP loses essential links, investigate Gradle integration and alternative compiler evidence before implementing a resolver.

## 2. Decode class files

Compare Ristretto and cafebabe over the same classes. Cross-check against JDK disassembly and a hand-reviewed control-flow example. Include branches, loops, arithmetic, switches, exception handlers, virtual calls, invokedynamic, nested classes and synthetic methods. Repeat with missing line information and an unsupported or malformed artifact.

**Pass condition.** Required descriptors, instructions, branches, exception regions and origins match the manifest. Missing debug data cannot create false source attribution. Unsupported artifacts produce bounded diagnostic failures. Select the least complex candidate meeting the requirements.

## 3. Incremental equivalence

Compare a simple recomputation baseline with dependency tracking and persistent summaries. Run initial full, no-change, method edit, file edit, annotation change, constant edit, test-only edit, deletion, migration, profile change, recursive cycle, dependency upgrade and process restart. Include stale and partially written cache entries.

**Pass condition.** Against independent before-and-after full runs, neither incremental mode loses an affected verdict, obligation, test or invalidation. Equivalent summaries avoid unnecessary downstream work while changed internal tests remain audited. Measure recomputed units, storage churn and restart cost. If the proposed engine adds complexity without measured benefit, retain explicit dependency tracking.

## 4. Behavioral reasoning

Exercise [countA](later/reference-scenario.md), checked and unchecked integer doubling, correlated values summing to 100, a zero guard, overflow near a signed boundary, an unsupported loop and an unknown dependency. Compare intervals alone with intervals plus relational solving. For small finite domains cross-check by exhaustive execution. For large domains replay selected synthetic witnesses.

**Pass condition.** No known reachable counterexample is labeled proven safe. Demonstrate at least one safe range, one feasible defect, one relational improvement and one honest unknown. Record supported Java semantics and solver limits. Refuse conclusions that depend on a mathematical model different from the executed operation.

## 5. Audit the tests

Seed independently labeled correct, incorrect, missing, weak, duplicated and flaky cases. Include an inclusive threshold with both branches covered but the exact threshold absent. Include a mock that verifies no real effect, a snapshot update, an equivalent mutant and a deleted assertion. Compare static links, individual execution evidence, aggregate coverage and mutation results.

**Pass condition.** Identify the uncovered threshold and unaffected-file test, preserve contradictory expectations for user review, distinguish setup errors from defects and avoid claiming aggregate execution proves a specific assertion. Record missed links and unjustified flags by category. No autonomous expectation changes.

## Handoff after each experiment

Keep raw transient outputs local. Publish only approved sanitized results. Include a reproducible procedure, failures, trade-offs, rejected alternatives and unresolved questions. Update the relevant research recommendation and roadmap when evidence changes. No experimental result automatically authorizes a dependency addition or product change.

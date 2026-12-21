# Technical validation plan

The [0A pilot](../benchmarks/0a/README.md) is runnable. The scored studies remain unrun. Experiment 0 uses public open-source history and labeled synthetic test controls. Experiments 1–5 use synthetic projects. Use authorized, disposable execution environments. Never use live customer data or production endpoints. Gradle only. Record unsupported cases instead of silently excluding them.

For each run retain exact tool and dependency versions, platform, module graph, compiler settings, fixture revision, expected mapping or verdict, actual output, misses, false positives, cold and warm durations, peak memory and conclusion. Compare like-for-like snapshots. Report adoption, narrower supported scope, rejection or further investigation. No performance numbers have been measured.

## 0. Validate three product hypotheses

Read the [shared benchmark protocol](benchmark-methodology.md) first. Use machine-readable records from the first case. Compare workflows on identical information. Keep later fixes separate. The outcome of each study informs its own capability.

| Order | Question | Decision |
|---|---|---|
| [0A](experiment-0a.md) | Does differential execution expose serious missed regressions? | Q36 incremental catches and Q40 human noise |
| [0B](experiment-0b.md) | Can exploration find missed scenarios in newly introduced behavior? | Proposed independent defect and noise thresholds |
| [0C](experiment-0c.md) | Does auditing identify weak or misleading tests? | Proposed category-level precision and recall |

These studies precede substantial investment in the broader engine. The remaining experiments qualify candidate technologies as needed. No study has run. The exact protocol must be settled before selecting cases.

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

Exercise [countA](reference-scenario.md), checked and unchecked integer doubling, correlated values summing to 100, a zero guard, overflow near a signed boundary, an unsupported loop and an unknown dependency. Compare intervals alone with intervals plus relational solving. For small finite domains cross-check by exhaustive execution. For large domains replay selected synthetic witnesses.

**Pass condition.** No known reachable counterexample is labeled proven safe. Demonstrate at least one safe range, one feasible defect, one relational improvement and one honest unknown. Record supported Java semantics and solver limits. Refuse conclusions that depend on a mathematical model different from the executed operation.

## 5. Audit the tests

Seed independently labeled correct, incorrect, missing, weak, duplicated and flaky cases. Include an inclusive threshold with both branches covered but the exact threshold absent. Include a mock that verifies no real effect, a snapshot update, an equivalent mutant and a deleted assertion. Compare static links, individual execution evidence, aggregate coverage and mutation results.

**Pass condition.** Identify the uncovered threshold and unaffected-file test, preserve contradictory expectations for user review, distinguish setup errors from defects and avoid claiming aggregate execution proves a specific assertion. Record missed links and unjustified flags by category. No autonomous expectation changes.

## Handoff after each experiment

Keep raw transient outputs local. Publish only approved sanitized results. Include a reproducible procedure, failures, trade-offs, rejected alternatives and unresolved questions. Update the relevant research recommendation and roadmap when evidence changes. No experimental result automatically authorizes a dependency addition or product change.

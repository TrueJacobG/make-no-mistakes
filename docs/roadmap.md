# Roadmap and handoff

**Status — [0A pilot](../benchmarks/0a/README.md) implemented and exercised on a public example.** No scored study or full product release yet.

## A. Validate usefulness

The goal is adoption by developers and their agents. Q30 records a planning assumption of more than 15 hours per week, without a delivery commitment. Start with the [shared methodology](benchmark-methodology.md). Set the eligibility rule, severity, grouping, judgments and decision thresholds before selecting cases. Keep later fixes hidden from evaluated workflows.

1. Run [0A](experiment-0a.md) first to test incremental regression detection.
2. Independently evaluate [0B](experiment-0b.md) for new behavior and [0C](experiment-0c.md) for weak tests.
3. Record continue, narrow, reconsider or inconclusive separately. A failed 0A does not veto 0B or 0C. Preserve failures and costs. No fixed latency or memory goals.
4. Use [technical experiments 1–5](experiments.md) where justified by the surviving hypotheses. Evaluate source mapping and execution first. Do not make a solver, complete IR or persistent query engine prerequisites for a useful pilot.

## B. First usable version

Target agents editing Java 21+ Gradle applications, including methods inside Spring projects. Support pure methods and constructible domain objects. Compare modified methods, explore new ones, audit expectations and revisit associated tests on both sides. Use isolated on-demand reference builds, deterministic then adaptive inputs, grouped observations, minimized witnesses, reusable examples and optional test skeletons. Deliver structured evidence from the first experiment.

Exit when an agent can distinguish a regression candidate, an intended difference, a new unverified boundary and a weakened expectation. Demonstrate blocked execution, deterministic replay, safe cache invalidation and no false green. See [MVP architecture](mvp-architecture.md) and [acceptance](acceptance.md).

Defer live application execution, full repository adoption, formal contract verification, general static reasoning, persistence modeling, concurrency, performance analysis and cascading simplification. The proposed CLI describes the destination. Unsupported scope must be disclosed.

## B2. Later end-to-end demonstration

Use the [countA fixture](reference-scenario.md). Support a narrow Java 21 subset, a Gradle application, one enforced Spring endpoint, representative database facts, an alternate caller, existing tests and a distinguishing mutation. Preserve source, symbol, bytecode and test identities. Report human and structured findings, save portable evidence and audit an incremental edit. Unsupported behavior stays explicit.

Exit when a new agent can explain the original safe bound, the missing assertion, an approved decision, a proposed simplification and the regression introduced by changing a caller. Verify both granularities against independent full scans.

## C. Broaden Java and Spring coverage

Expand types, calls, exceptions, loops, standard library summaries, generated code, configurations and validation. Add controller and integration test mapping, transaction boundaries, query semantics, migrations, data lifecycle, state and external effects. Introduce basic concurrency checks and cost estimates. Maintain an explicit support matrix as each model is implemented.

## D. Make repeated use dependable

Harden persistent identities, invalidation, recovery after interruption, multi-module and custom test discovery, mutation attribution, baseline comparison, acknowledgment review and grouped findings. Validate in larger authorized repositories. Measure false positives, missed cases, time, memory, storage, human decisions and reproducibility. Define stable report schemas, compatibility, exit codes and distribution requirements.

## E. Advanced work

Explore richer loop invariants, deeper SQL and trigger interpretation, dependency inspection, optional runtime observation, deadlocks, interleavings, distributed effects and wider equivalence checks. Retain explicit boundaries where complete verification is infeasible.

Add Ruby with Rails and TypeScript with Fastify and Hono through separate semantic frontends when the shared abstractions have evidence behind them. Frontend TypeScript remains open. Maven is excluded.

## Open choices

- Exact Gradle and JDK compatibility matrix, source mapping strategy and supported generated constructs.
- Initial database dialect, persistence fixture and dependency model sources.
- Evidence interchange format, policy for missing private knowledge and baseline promotion.
- Test attribution granularity, platform-specific isolation and reproducibility guarantees.
- CLI spelling, packaged external dependencies and performance targets. The license is MIT.

Resolve choices when the relevant experiment or implementation milestone needs them. Preserve [confirmed decisions](decisions/index.md) unless a user explicitly revises them.

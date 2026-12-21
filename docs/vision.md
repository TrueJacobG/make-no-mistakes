# Vision and product boundaries

A developer can implement the wrong rule, write a test that repeats the same misunderstanding and deliver a green build. The central question is whether independent evidence supports the expectation. A second question is whether the test would fail if that expectation stopped holding.

MNM is for developers reviewing changes, agents implementing features and teams inheriting test suites they do not yet trust. It should work as a standalone CLI. Full Agentic Workflow Framework (FF) is one intended consumer.

## Four views of behavior

| View | Evidence | Typical mistake |
|---|---|---|
| Declared | Decisions, requirements, contracts, accepted examples | Assuming an old rule still applies |
| Implemented | Operations, branches, exceptions, state and effects | Treating current output as the correct answer |
| Reachable | Entry points, validation, configuration, stored state and callers | Assuming an incomplete call graph is complete |
| Observed | Tests, reproductions, traces, mutation results | Assuming unseen inputs are impossible |

An implementation may count only uppercase A. A specification may include lowercase a. All current names may happen to be uppercase. Record the discrepancy and the reason it is dormant. A newly reachable lowercase input can change its severity without changing the counting method.

## What users should gain

1. On adoption, discover high-priority defects, unknowns and weak tests without a blocking interview. Save evidence so resolution can happen in batches.
2. While coding, explain precisely which behavior changed, where it is reachable and which tests protect it. Identify new failures even when introduced through an unchanged method.
3. Before changing expectations, show the user the current rule, competing evidence and smallest distinguishing example.
4. After verification, suggest ways to shrink invalid input domains and remove unnecessary complexity while preserving supported behavior.
5. On a later scan, explain which previous conclusions still apply and why others expired.

## Limits

No promise of bug-free arbitrary programs. Enumeration grows exponentially and some properties cannot be decided in general. Reason over sets of inputs, refine selected paths and report uncertainty. Neither coverage nor AI confidence certifies business correctness.

Do not require tests for invented future callers. Do account for present external entry points, dynamic dispatch and incomplete discovery. Do not benchmark product quality by test count, a smaller method count or a raw mutation score. Removing required behavior can improve all three metrics.

Advanced concurrency verification, live application instrumentation and general database procedure interpretation are future work. Frontend TypeScript remains undecided. Maven is out of scope.

## Entry point for the first release

The immediate user is an agent writing code. Give the agent a distinguishing input, a concrete new boundary or evidence of weakened protection before it declares completion. Preserve disagreements even when the suite passes. [Three independent studies](experiments.md) test whether that evidence changes real outcomes. The goal is adoption through demonstrable usefulness. Correctness and reproducibility precede speed targets.

# Vision and product boundaries

MNM helps people and their AI agents ship code that does what the user intended.

When an AI writes the code and the tests, a green build says little. The person responsible may not even know whether a surprising behavior is a bug, because nobody ever decided what should happen.

Many bugs are behaviors nobody specified. MNM looks for those behaviors, asks about them, remembers the answers and makes sure tests protect them. The [question loop](question-loop.md) describes how.

It is a standalone CLI for developers, for agents writing code and for teams inheriting tests they do not trust. Full Agentic Workflow Framework (FF) is one intended consumer.

## What users should gain

1. A first audit asks about every undecided behavior it finds in the repository. Answers are saved, so the work can stop and continue.
2. After that, each branch is compared with its target. Every question the change raises is asked and resolved before the change is done.
3. The agent searches tickets, specifications and notes first. The user is asked only when they hold no answer or disagree.
4. Every decision gets a test that fails when the behavior changes. A later violation is a known bug.
5. The result shows what was decided, what is open and what could not be checked.

## Four views of behavior

| View | Evidence | Typical mistake |
|---|---|---|
| Declared | Decisions, requirements, contracts, accepted examples | Assuming an old rule still applies |
| Implemented | Operations, branches, exceptions, state and effects | Treating current output as the correct answer |
| Reachable | Entry points, validation, configuration, stored state and callers | Assuming an incomplete call graph is complete |
| Observed | Tests, reproductions, traces, mutation results | Assuming unseen inputs are impossible |

An implementation may count only uppercase A. A specification may include lowercase a. All current names may happen to be uppercase. Record the discrepancy and the reason it is dormant. A newly reachable lowercase input can change its severity without changing the counting method.

## Limits

The aim is code the user can trust. MNM cannot promise that a program has no bugs. Inputs grow too fast to try them all, and some properties cannot be decided in general. Report what was decided and tested, what is open and what was not checked. Neither coverage nor AI confidence certifies business correctness.

Do not require tests for invented future callers. Do account for present external entry points, dynamic dispatch and incomplete discovery. Do not judge MNM by test count, question count or a raw mutation score.

Java is finished first, then Ruby, then TypeScript. The [roadmap](roadmap.md) gives the order. Proofs, performance advice and simplification come after Java works on real Spring applications. Maven is out of scope. Correctness and reproducibility come before speed.

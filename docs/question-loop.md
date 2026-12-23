# The question loop

This is the core of MNM. It finds behavior nobody decided on, gets an answer, remembers it and protects it with a test. See Q61–Q63 in the [decision register](decisions/index.md).

Many bugs are behaviors nobody specified. When an AI writes both the code and its tests, a passing suite shows that the two agree. It cannot show that either matches what the user wanted. The previous version has the same problem.

## Example

An agent adds a shipping calculation and its tests pass. MNM runs the method and reports what it does at the edges.

| Observed | Answer found | Result |
|---|---|---|
| 100.00 ships free | The ticket says “free from 100” | Decided, with a link to the ticket |
| −5 costs 5 to ship | Nothing | Open question for the user |
| 0 costs 5 to ship | The ticket and the specification disagree | Open question showing both sources |

The user says negative amounts must be rejected. The code now contradicts a decision, so this is a confirmed bug. The agent fixes it and adds a test for −5.

## Steps

1. **Observe.** Run the code around its [boundaries](input-generation.md) and record distinct outcomes. Compare with the previous version where one exists.
2. **Look up.** Check saved decisions, then the sources the agent collected before starting work. These include tickets, epics, specifications, wiki pages and the user's notes.
3. **Ask.** Ask the user when no source answers or when sources disagree. Show the input, the observed result, the sources checked and what each answer would change.
4. **Remember.** Save the answer with its scope, reason and origin. See [persistence](later/knowledge-and-persistence.md).
5. **Protect.** The agent adds a test in the project's own style. MNM checks that the test passes and that it fails when the decided behavior changes. Changing an existing expectation still needs explicit confirmation (Q7).
6. **Recheck.** Run the affected behavior again. A later change that breaks a decision is reported as a bug.

## States

| State | Meaning |
|---|---|
| Decided by the user | Confirmed directly |
| Decided by a source | A cited source answers it. Listed separately so the user can overrule it. |
| Open | No answer, or conflicting sources |
| Violated | The code contradicts a decision |
| Not checked | MNM could not run or observe it. The reason is listed. |

An existing test is evidence of what somebody once expected. It does not decide a behavior by itself. The same applies to current and previous output. In somebody else's project a question may stay open, because the user cannot say what its authors intended (Q73).

## Two scopes

| | First audit | Change |
|---|---|---|
| Covers | The whole repository | The branch and local edits against the target branch, usually main |
| Asks | Every open question | Every question the change raises, including through unchanged callers and tests |
| Finished when | No open questions or violations remain and every decision has a test | The same, for everything the change affects |

Show every question. There is no limit and no hidden remainder. One question may cover several observations that share an answer, and it must list them. Put the most serious first. Save progress so a long audit can stop and continue.

The list of unchecked behavior is part of the result. Without it, “no open questions” would look like more than it is. An [acknowledged](later/verification-model.md) uncertainty stays visible and never counts as decided.

A finished loop means every behavior MNM found has an answer and a test. It does not prove the program has no bugs.

## What exists today

`mnm check` samples behavior and compares versions. `mnm audit` inspects tests and can run small mutations. `mnm review` lets an agent tie assertions to documented lines and list questions. `mnm explore` runs the current version alone and saves what each call did. `mnm questions` turns that into questions, saves the answers it is given and reuses them on the next run. Every run checks each saved decision against what the code did on its inputs and reports a contradiction as violated. When a decision names a test, `mnm questions --protection` checks that it fails when the decided behavior changes. With `--changes` it asks only about what a branch changed.

What is not known is whether the questions find anything a user cares about. The [question study](../benchmarks/questions/README.md) measures that next.

## Still open

The [record format](question-records.md) has a first answer to each of these. The study and real use will show whether it holds.

- Which observations deserve a question. Hundreds of sampled inputs often describe one or two behaviors.
- How one answer covers a whole project, such as “null is never allowed” (Q77). It is [planned](work-plan.md#211-one-answer-for-a-whole-project).
- How to recognize the same question after code moves or is renamed.
- Whether the answer format holds up with real tickets as sources.

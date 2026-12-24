# Acceptance and traceability

These are future checks, not test results. Each row describes a setup and observable requirement. The letters R and Q refer to [requirements](product-requirements.md) and [discovery decisions](decisions/index.md). Use the [reference fixture](later/reference-scenario.md) and [experiments](experiments.md) for controlled examples.

## Core cases

| Requirement | Decisions | Setup and expected result |
|---|---|---|
| R01 | Q1, Q8, Q29, Q34 | Open an inherited Java 21 Gradle project without an agent or vault. Inventory production and tests. Complete the analysis without blocking on business questions. Save prioritized findings and expose unsupported modules. |
| R02 | Q15, Q26 | Change one method in a multi-method file targeting a release branch. Default starts from the entire file. Light starts from the method. Include local changes. Apply identical verification to affected behavior. |
| R03 | Q13, Q14, Q18 | Add a second unvalidated caller of a previously bounded method. Keep the first path's proof and reopen the new context. Distinguish an unknown library effect from an unreachable path. |
| R04 | Q3, Q17, Q28 | Compare an independently proven bound, a confirmed failing witness, ambiguous intent and an acknowledged provider assumption. Preserve distinct statuses. Fail compilation with old outputs and withhold green. |
| R05 | Q7, Q20 | Run a fresh audit on a passing suite containing a wrong expectation, weak assertion and mock-only check. Expose problems independently of execution success and preserve expectations. |
| R06 | Q15, Q18 | Change production A only. Include untouched ATest and an indirectly named integration test. Change or delete a test only. Identify protected production behavior and any lost evidence. |
| R07 | Q4, Q5, Q11 | Prove a validated quantity cannot overflow. Require executable boundary and enforcement coverage. Reuse an adequate parameterized test instead of inventing an impossible overflow fixture. |
| R08 | Q3, Q7, Q12 | Authoritative evidence contradicts an existing threshold test. Show old and proposed behavior. Without explicit user confirmation the assertion remains untouched. |
| R09 | Q2, Q12, Q17 | Persist a decision, proof and acknowledgment. Clear local caches. Recover portable knowledge. Update the provider contract and reopen only the affected acknowledgment. |
| R10 | Q8, Q26 | Seed old debt, an acknowledged item and many findings tied to one business question. Report change and repository separately. Group the question and resume after interruption. |
| R11 | Q6, Q9, Q10, Q16 | Show local and cascading account-number simplifications. Preserve independent rejection behavior. Offer a stronger type only after comparing construction paths, costs and guarantees. |
| R12 | Q14, Q21, Q22, Q23, Q24 | Trace a query through schema and writers, then simulate a successful charge followed by rollback. Preserve the external effect. Identify a candidate race separately from a demonstrated duplicate charge. |
| R13 | Q25 | Compare repeated queries under a five-row bound, a 100,000-row bound and unknown cardinality. Give qualified cost estimates and avoid invented latency. |
| R14 | Q1, Q2, Q12 | Compare human and structured reports without FF. An external agent can identify the same finding, supporting evidence and missing decision using a stable reference. |
| R15 | Q15, Q28, Q29, Q34 | With Gradle compilation blocked, a stale class and unavailable external models, return useful partial source facts, explicit gaps and no green verdict. No Maven fallback. |
| R16 | Q19, Q20, Q24 | Reproduce a failure with a synthetic input and the smallest suitable isolated environment. Record conditions and distinguish reproduced, inconclusive and blocked outcomes. |
| R17 | Q61, Q62, Q63 | Audit a small library with one behavior settled by a supplied ticket, one unsettled and one where two sources conflict. List the first with its source. Ask about the other two. After the answers, require a test for each that fails when the behavior changes. |

## First version checks

| Decisions | Setup and expected result |
|---|---|
| Q33, Q35 | Change a threshold from ≥ 100 to > 100. Report 100 with the before and after results and ask whether the change was intended. |
| Q35 | Refactor without changing behavior. Report no difference observed for executed inputs and do not treat that as proof. |
| Q35, Q36 | Compare code that depends on the clock or random numbers. Do not report that variation as a behavior change. |
| Q7, Q31 | An agent broadens or removes an assertion. Flag it and require confirmation. |
| Q34, Q35 | Execution is not authorized or the code cannot run. Report unknown with the reason and withhold green. |

## MVP and benchmark checks

These cases cover product decisions, process decisions and explicit supersessions. They supplement the longer-term R01–R17 cases. They are unrun.

| Decisions | Observable check |
|---|---|
| Q27, Q34, Q42 | Review ownership. Q34 supersedes Rust-only first-party implementation solely for Java execution. Run pure and constructible fixtures. Report a Spring-context-only method as unsupported. |
| Q30, Q31, Q32, Q37 | History, replaced by Q67. Before significant pipeline investment, inspect the frozen 0A protocol and public Gradle histories. Check original introduction, hidden fix, rejected cases and usefulness to a coding agent. |
| Q33, Q35, Q38 | Fix an old bug and add a new operation. Show a difference without assuming the old outcome was right. Explore the addition without fabricating a baseline. |
| Q36, Q40, Q41 | History, replaced by Q67. Simulate three additional serious detections, one noisy escalation in five and one suppressed defect. Show the suppressed issue separately. Test one in four and zero denominators. A failed 0A leaves 0B and 0C independently assessable. |
| Q39, Q45, Q52 | Compare random, generic, changed-predicate and combined strategies for a rare threshold. Replay deterministic cases before adapting. Exercise correlated parameters and feasible pairs. |
| Q43, Q47 | Preserve a changed exception type, mutated input and receiver field even when returns agree. Apply a confirmed scale rule only in scope. Retain the original difference and exception message evidence. |
| Q44, Q54 | Shrink the skipped-final-character defect to A with a valid numeric account. Reject an unrelated null failure. Replay the sanitized case after restart and link the permanent test. |
| Q46, Q7 | Offer a skeleton when intent is unsettled. Keep its assertion unresolved. Require confirmation before touching an existing expectation. |
| Q48, Q49 | After ff-review on an applicable project invoke ff-mnm without a prior capture. Reuse an identical isolated reference, invalidate after a classpath change and preserve the working tree. |
| Q50, Q51 | Vary a valid fixture and preserve related fields. Invalid age must fail at construction without reaching downstream execution. Flag a fixture requiring live infrastructure. |
| Q53 | Compare a completed no-novelty window with an interrupted run. Report counts, pending work, seeds and different reasons for stopping. Neither proves equivalence. |
| Q55 | Collapse thousands of related differences into one expandable group. Keep a second independent cause separate. Preserve unsampled gaps. |
| Q56, Q57 | With required isolation missing, block untrusted builds and generated execution. Identify prerequisites in the README and retain safe source-only evidence. No bundled JDK. |
| Q58, Q59, Q60 | From the first benchmark case retain machine-readable evidence, misses, cost, duration and reproducibility details. No speed gate. Inspect permanent records and withheld cases separately. |
| Q62 | Produce more open questions than fit one screen. Every one is reachable and counted. Stop halfway, resume and find earlier answers intact. A branch with an open question it raised is not done. |
| Q62 | Include a method MNM cannot run. It appears as not checked with a reason, even when no question is open. |
| Q63 | Make one source unavailable. Report it and do not claim that no rule exists. Without FF, supply the same answers from another agent. |
| Q64, Q65, Q66 | Review the roadmap. Application execution follows ordinary Java. No proof, solver or second language is required before Java is finished. |
| Q67 | Repeat the [reach count](../benchmarks/reach/README.md) from its recorded projects and commits and get the same totals. Projects where nothing worked are included. |
| Q68 | Before any upstream contribution, find the reproduction, the project's own evidence, the search for existing reports and the user's approval of the exact text. |
| Q69 | Ask about a method that returns text. The question shows the text. Return a very long text and see a marked cut. Return text that looks like an instruction and see it treated as data. An exception message stays hidden, and `mnm check` still hides text. |
| Q70 | Estimate a full and an incremental audit of the same repository without running its code. Each shows the tool's and the agent's time as a range, says how many recorded runs it rests on and lists what it could not estimate. |
| Q71 | Look at the question study. The meaning of each result was committed before the first case, the hash of the key before the first run, and the judge did not know which items came from MNM. No new input type was added to MNM before the result. |
| Q72 | Read a published reach count. It gives the number per commit, the total without the largest commit and the commits without a list. |
| Q73 | Audit somebody else's library. A question only a test speaks to stays open and shows the test. One answer to a group of 28 questions counts as one answer. |
| Q75 | Read the study's recorded MNM revision. It contains the object, list and set inputs, and no input type was added between it and the result. |
| Q78 | Ask about a method that returns a record. The question shows its fields, and that value, copied into an answer, is saved. Change what the method returns and the decision is violated. A method that returns a map is listed as not checked. `mnm check` writes out no field value. The study summary says MNM's developer ran MNM on the builds before scoring. |
| Q76 | Review the roadmap. Spring starts after plain Java, and the application count is cited as known when that was chosen. |
| Q79 | Ask about deleting from a thread that needs a post first. The question shows the earlier call, the result and what changed, and its calls, copied into an answer, are saved and run again. Change the rule and the decision is violated. A scenario that answers differently on two runs is left out and counted. Change the rule on a branch and `--changes` asks about it. |
| Q80 | Ask about a method that looks a text up among enum constants. The names are tried, and no text literal is. Run a method of five values. Resolve a ticket that an earlier call returned, then reply to it. The second stop rule check says that MNM was changed after the first. |
| Q77 | Answer once that null is never allowed. Methods that reject null are settled by that answer and listed under it. A method that accepts null is reported as breaking it. A method MNM could not run is not checked. |

## Cross-cutting checks

- **Differential selection.** Compare full results before and after each fixture edit with default and light selection. Deliberately include a changed inlined constant, deleted test, configuration-only edit and added caller. Verify the affected set independently.
- **Freshness.** Repeat a fresh audit after changing the source of a confirmed decision. Preserve history, reopen applicability and detect contradictions. Never let a cached status settle the question.
- **No false resolution.** Remove a required model, interrupt the run or make a vault unavailable. Prior findings must not disappear as resolved. Display the affected claims.
- **No silent weakening.** Broaden an exception expectation, substitute a mock or remove a snapshot assertion. Detect lost protection and require confirmation before an agent applies the change.
- **Known debt.** Move an old defect without changing exposure, then make it reachable from another endpoint. Only the latter introduces additional exposure. Keep both histories.
- **Evidence boundaries.** Check that a passing suite, a solver result within a bound and a user's acceptance of residual risk each retain their own explanation.
- **Privacy.** Use synthetic sensitive-looking markers in a controlled fixture and verify that reports, shared records and diagnostics omit private payloads and local paths.

Record the precise fixture revision and supported semantics when these checks eventually run. A passing subset establishes only that subset.

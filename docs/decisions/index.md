# Decision register

These are the outcomes of discovery. The final choice wins where earlier suggestions differed. “Proposed” identifies a recommendation without a separate user commitment. Technology choices remain subject to [experiments](../experiments.md). The [acceptance matrix](../acceptance.md) translates the decisions into observable results.

| Question | Outcome and rationale | Detail |
|---|---|---|
| Q1 | Independent CLI usable by anyone. External agents interpret results. Ship recommended agent guidance and allow FF integration without requiring it. | [Agents](../agent-integration.md) |
| Q2 | Keep expectations and executable tests. Configure where knowledge lives, including a repository or external vault. Tests remain mandatory. | [Storage](../later/knowledge-and-persistence.md) |
| Q3 | Agents may infer intent from strong applicable evidence. Ask when ambiguous. | [Agents](../agent-integration.md) |
| Q4 | Relevant behavior needs permanent executable protection even when mathematical evidence exists. Q11 defines the unit of protection. | [Verification](../later/verification-model.md) |
| Q5 | Avoid redundant tests. No fixed layer per method. Proposed selection weighs evidence, fidelity, cost and diagnostic value. | [Tests](../test-auditing.md) |
| Q6 | Surface simplifications and opportunities to narrow domains. | [Simplification](../later/simplification.md) |
| Q7 | Always obtain human confirmation for changes to existing test expectations, even with authoritative contrary evidence. | [Tests](../test-auditing.md) |
| Q8 | Save all findings, prioritize, group related questions and offer remedies at the user's pace. | [Storage](../later/knowledge-and-persistence.md) |
| Q9 | Offer local or cascading simplification. Allow verified internal cleanup in authorized work. Show impact and rationale for broader proposals and collect context first. | [Simplification](../later/simplification.md) |
| Q10 | Prefer explicit, enforced domain constraints. Investigate defensive checks before removal. | [Simplification](../later/simplification.md) |
| Q11 | Test boundaries and constraint enforcement. Retain the derived proof. No artificial reproduction of impossible inputs required. | [Verification](../later/verification-model.md) |
| Q12 | Agent retrieves knowledge and translates it into structured expectations for MNM. | [Agents](../agent-integration.md) |
| Q13 | Retain intrinsic and contextual method summaries separately. | [Analysis](../later/behavioral-analysis.md) |
| Q14 | Model common library and framework operations. Fall back to unknown and consider selective dependency inspection later. | [Application models](../later/application-models.md) |
| Q15 | One verification standard. Light changes only the starting scope. No weaker intensity levels. | [Scope](../later/incremental-analysis.md) |
| Q16 | Suggest stronger domain types when repeated constraints justify migration. | [Simplification](../later/simplification.md) |
| Q17 | Allow explicit acknowledgment of residual uncertainty. Preserve the underlying finding. | [Verification](../later/verification-model.md) |
| Q18 | Use currently reachable behavior. No obligations solely for hypothetical future callers. | [Analysis](../later/behavioral-analysis.md) |
| Q19 | Support isolated concrete reproduction of candidate defects. | [Tests](../test-auditing.md) |
| Q20 | Realistic traffic simulation is uncertain. Proposed approach uses tests and targeted runs, leaving live instrumentation optional. | [Tests](../test-auditing.md) |
| Q21 | Target schema, query and lifecycle analysis. For database-side logic, model common effects and flag opaque ones before advanced interpretation. | [Application models](../later/application-models.md) |
| Q22 | Analyze states, transitions, guards and their tests. | [Application models](../later/application-models.md) |
| Q23 | Start with recognizable concurrency risks. Defer advanced interleaving and distributed reasoning. | [Application models](../later/application-models.md) |
| Q24 | Investigate plausible failure paths, including partial success. | [Application models](../later/application-models.md) |
| Q25 | Include performance and resource findings, prioritized by reachable workload. | [Application models](../later/application-models.md) |
| Q26 | Separate change health from repository health. Surface existing unresolved and acknowledged issues. Newly exposed failures count as regressions. | [Scope](../later/incremental-analysis.md) |
| Q27 | Superseded by Q34. Earlier outcome: Rust first-party code may integrate external language tools and native dependencies. | [Architecture](../later/architecture.md) |
| Q28 | A green Java verdict requires a successful matching compilation. Partial analysis remains useful. | [Verification](../later/verification-model.md) |
| Q29 | Gradle only. Supersedes the earlier Maven-first proposal. | [Research](../later/technical-research.md) |

## Revisions on 2026-12-21

These narrow the first version. Earlier decisions about the full product stay in force unless a row says otherwise.

| Question | Outcome and rationale | Detail |
|---|---|---|
| Q30 | The main goal is a tool other people use. Plan for more than 15 hours a week and cut scope so something useful ships early. | [Roadmap](../roadmap.md) |
| Q31 | The first version serves an agent writing code. It should catch missed boundaries and quietly weakened tests during a change. | [Roadmap](../roadmap.md) |
| Q32 | Show value over existing tools before validating the Rust pipeline. | [Experiment 0](../experiments.md) |
| Q33 | Use the previous code as the initial reference. Its output is evidence of prior behavior and can itself be wrong. Show an input whose behavior changed and ask whether that was intended. Written contracts come later. | [Roadmap](../roadmap.md) |
| Q34 | A Rust core plus a thin first-party Java helper that runs methods and reports results. External compilers, tools and native dependencies remain allowed. Supersedes Q27. | [Architecture](../later/architecture.md) |
| Q35 | Find differences by running generated boundary and random inputs on both versions. Static reasoning and solving come later. Finding no difference proves nothing. | [Roadmap](../roadmap.md) |
| Q36 | Superseded by Q67. Original gate, scoped to 0A by Q41. Advance differential execution only if at least 3 serious defects out of 10–15 get past PIT, JaCoCo and an agent and a before/after comparison catches them. With 10 intended changes and refactors added, at most 1 in 5 human-facing reports (Q40) may be noise. | [Experiment 0](../experiments.md) |
| Q37 | Take the experiment's defects from real bug history in open-source Java projects. | [Experiment 0](../experiments.md) |

## MVP scope freeze · Q38–Q60

These decisions refine Q30–Q37. A narrower first release does not cancel the longer-term requirements. Q41 replaces the single product-wide gate. Q42 defers application execution. Q48 supersedes the proposed workflow with multiple FF invocations.

| Question | Outcome and rationale | Detail |
|---|---|---|
| Q38 | Explore new methods with one executable version. No reference is required to discover cases. | [Exploration](../later/behavioral-exploration.md) |
| Q39 | Include change-aware input generation in Experiment 0. Measure its contribution. | [Inputs](../input-generation.md) |
| Q40 | Apply the 20% noise ceiling to findings reaching people. Measure raw and agent stages and genuine defects suppressed. | [Scoring](../benchmark-methodology.md) |
| Q41 | Evaluate regressions, new behavior and test weaknesses independently. Start with 0A. Q67 replaces the starting point. | [Studies](../experiments.md) |
| Q42 | Support pure methods and constructible domain objects now. Defer Spring contexts, infrastructure and application execution. Q64 supersedes the deferral. | [MVP](../mvp-architecture.md) |
| Q43 | Compare returns, exception types, observable input mutation and instance state. Messages are contextual evidence. | [Comparison](../comparison.md) |
| Q44 | Shrink counterexamples and preserve a replayable witness. | [Shrinking](../later/shrinking.md) |
| Q45 | Cover deterministic candidates first, then guide generation with feedback. | [Inputs](../input-generation.md) |
| Q46 | Offer optional test skeletons. Agents adapt them to confirmed intent and project conventions. | [Tests](../test-auditing.md) |
| Q47 | Retain observed differences. Allow explicit scoped comparison rules and persist confirmed rules. | [Comparison](../comparison.md) |
| Q48 | A dedicated FF-owned ff-mnm skill runs immediately after ff-review in relevant projects. | [FF](../later/ff-integration.md) |
| Q49 | Reconstruct the reference on demand in isolation and cache matching builds across runs. | [Differential execution](../later/differential-execution.md) |
| Q50 | Reuse existing test fixtures and factories as controlled sources of realistic inputs. | [Inputs](../input-generation.md) |
| Q51 | Respect constructors and domain invariants by default. Test rejection at the enforcing boundary. | [Inputs](../input-generation.md) |
| Q52 | Prioritize boundaries, predicates, relationships, pairwise cases, random and feedback-driven exploration. | [Inputs](../input-generation.md) |
| Q53 | Complete applicable deterministic work. Stop adaptive exploration after a recorded period without meaningful novelty. | [Exploration](../later/behavioral-exploration.md) |
| Q54 | Store synthetic counterexamples as permanent knowledge for early replay, linked to decisions and tests. | [Knowledge](../later/knowledge-and-persistence.md) |
| Q55 | Group differences by likely cause and support expansion to individual witnesses. | [Comparison](../comparison.md) |
| Q56 | Isolate generated execution. Refuse unsafe execution if adequate controls are unavailable. | [Isolation](../execution-isolation.md) |
| Q57 | List external requirements in the README. Avoid unnecessary bundling, including JDK binaries. | [Requirements](../../README.md) |
| Q58 | Prioritize a working, correct, reproducible solution. Measure performance without targets. | [Roadmap](../roadmap.md) |
| Q59 | Supply machine-readable results from the first experiment. Agents are the primary consumers. | [Reports](../later/configuration.md) |
| Q60 | Keep transparent, permanent, reproducible benchmarks including misses and false reports. | [Benchmarks](../benchmark-methodology.md) |

The severity rubric, exact counting conventions, 0B and 0C continuation criteria, provider choice and generator settings remain proposals. Approve a protocol before case selection.

## Revisions on 2026-12-22 · Q61–Q70

These put undecided behavior at the center and set the order of work. Earlier decisions stay in force unless a row says otherwise.

| Question | Outcome and rationale | Detail |
|---|---|---|
| Q61 | The goal is code that does what the user intended. Many bugs are behaviors nobody specified, and AI-written tests can repeat the misunderstanding. MNM finds undecided behavior, gets an answer, remembers it and checks that a test protects it. Refines Q31 and Q33. | [Question loop](../question-loop.md) |
| Q62 | Ask every question. The first audit covers the whole repository. Later checks cover everything a branch raises against its target. Work is done when nothing is open and every decision has a test. Grouping is allowed, hiding is not. List what could not be checked. Refines Q8 and Q26. | [Question loop](../question-loop.md) |
| Q63 | The agent searches tickets, wiki pages, epics, specifications and the user's notes before starting work. It asks the user only when no source answers or sources conflict. Each sourced answer keeps its link. FF does this in projects that use it. MNM stays independent of FF. Refines Q3 and Q12. | [FF](../later/ff-integration.md) |
| Q64 | Run Spring applications with disposable Postgres and RabbitMQ and a schema built by Liquibase, right after ordinary Java code works. Supersedes the deferral of application execution in Q42. | [Roadmap](../roadmap.md) |
| Q65 | Static proofs, solvers, performance advice and simplification do not block finishing Java. They remain in the design. | [Roadmap](../roadmap.md) |
| Q66 | Finish Java, then Ruby, then TypeScript. Until Java is finished, test on open source projects. | [Roadmap](../roadmap.md) |
| Q67 | Replace the 0A study with a reach count and a smaller study of whether MNM's questions expose real bugs or missing decisions. Supersedes the Q36 gate and the instruction in Q41 to start with 0A. The 20% ceiling in Q40 becomes a reported measure until the new study sets its own threshold. 0A never ran. | [Experiments](../experiments.md) |
| Q68 | Test on small open source Java projects. When a finding is a real problem there, contribute the fix upstream. The user approves each contribution before it is sent. | [Open source](../open-source.md) |
| Q69 | Questions show the text a method returned, because the user cannot judge a result they cannot see. MNM makes up the inputs. The user accepts that text written in the source can appear in a report. `mnm check` and the other commands keep hiding text. | [Records](../question-records.md#text-results) |
| Q70 | `mnm estimate-audit` counts lines and methods and gives rough time ranges for a full and an incremental audit, for both MNM's run time and the agent's work. It is built after the whole audit exists. | [Work plan](../work-plan.md#estimate-an-audit) |

## Revisions on 2026-12-22 · Q71–Q73

These follow a review of the plan. The user asked for its recommendations to be carried out. Each can be undone by the user.

| Question | Outcome and rationale | Detail |
|---|---|---|
| Q71 | Show that the questions are useful before supporting more Java. Step 3 pauses until the question study has a result. The study uses changes an AI wrote, compares MNM with an agent simply asked to look for undecided behavior, and fixes what each result means before the first case. On the first library no question exposed a confirmed bug, and three features in a row moved the reach count by nothing. Sets the threshold Q67 left open. | [Question study](../../benchmarks/questions/README.md) |
| Q72 | The reach count shows what blocks MNM. It is not the measure of progress. It counts `mnm check`, not the question loop, on libraries rather than applications, and one commit holds 157 of its 260 members. Report it per commit too, and with and without the largest commit. A count on Spring applications decides whether Spring moves earlier. Refines Q64 and Q67. | [Application count](../../benchmarks/application/README.md) |
| Q73 | Zero open questions is required only where the user owns the intent. In somebody else's project a question may stay open, and the report says so. An existing test is evidence and does not settle a question by itself. One answer given to a group is recorded as one answer to that group. Refines Q62 and Q68. | [Question loop](../question-loop.md#states) |

## Revisions on 2026-12-23 · Q74

The user decided what the [work plan](../work-plan.md#decisions-only-the-user-can-make) had left to them, saying yes to the agent's recommendation.

| Question | Outcome and rationale | Detail |
|---|---|---|
| Q74 | MNM runs methods and constructors that are not private, on public classes: public, protected and package-private. Code of the same package calls them and tests them, and in the question study they held much of the changed logic. A private member is reached only through its callers. A public constructor still comes first for making a receiver. Object inputs are still built with public constructors, and package-private classes are still skipped. | [Code map](../code-map.md#running-the-tests) |

## Revisions on 2026-12-23 · Q75–Q77

The user chose these from options an agent put to them after a review of the documents.

| Question | Outcome and rationale | Detail |
|---|---|---|
| Q75 | Finish the work already on a branch, which lets MNM pass objects, objects made of other objects, lists and sets. Then add no more Java types and run the question study. The rehearsals showed MNM needs these types to see the changed code. Refines Q71. Q78 and Q79 make exceptions. | [Task 2.9](../work-plan.md#29-run-the-question-study) |
| Q76 | Finish plain Java before Spring, even though plain code was 17.6% of the changed units in the application count. This settles what Q72 left open. The study result still decides whether plain Java continues. | [Roadmap](../roadmap.md) |
| Q77 | One answer may cover a whole project, such as “null is never allowed”. MNM applies it to every method it fits and reports each method that breaks it. It is designed and built after the study, because MNM must not change while the study runs. Refines Q62 and Q73: such an answer is recorded as one answer, and what it covers stays listed. | [Task 2.11](../work-plan.md#211-one-answer-for-a-whole-project) |

## Revision on 2026-12-23 · Q78

The user chose this before any scored run, after `questions` on the built study cases asked about the ticket's method in about five of the ten, counted by method name. That count was [too generous](../work-plan.md#29-run-the-question-study).

| Question | Outcome and rationale | Detail |
|---|---|---|
| Q78 | Before the question study, `questions` also asks about methods that return objects, lists, sets and optionals. A question shows what the value holds, and an answer states it the same way. `mnm check` still hides it. Maps and arrays are not stated, and no other type is added. MNM's developer had seen how it did on the study builds, so the study's summary says that. Makes one exception to Q75. | [Returned values](../question-records.md#returned-values) |

## Revision on 2026-12-23 · Q79

The user chose this before any scored run, after a [dry run](../work-plan.md#29-run-the-question-study) on the study builds.

| Question | Outcome and rationale | Detail |
|---|---|---|
| Q79 | Before the question study, MNM makes earlier calls before the one it asks about, shows what that call changed, and compares the same calls across a branch. Calls are generated, and a user or agent can also write them. The study then gets new cases, which the user approves. It does not write them if, on the ten old builds, the questions show the ticket's rule at work in fewer than six. Makes another exception to Q75. | [Calls before the question](../setup-calls.md) |

## Revision on 2026-12-24 · Q80

The user chose this after the [stop rule](../setup-calls.md#the-stop-rule-checked) failed: the questions showed the ticket's rule in five of the ten builds.

| Question | Outcome and rationale | Detail |
|---|---|---|
| Q80 | Before checking the stop rule once more on the same ten builds, MNM gets three things: methods that take up to eight values, the names of the project's enum constants as text, and calls on objects that an earlier call returned. Text literals are not read, because they can hold secrets. A pass is weaker evidence, since MNM was changed against these builds. With fewer than six again, no new cases are written. Another exception to Q75. | [The stop rule](../setup-calls.md#the-stop-rule-checked) |

## Cross-cutting clarifications

Full and incremental checks always include test auditing. An audit subcommand cannot be the only way to activate it. Production A always brings its associated ATest into consideration, even when untouched. A test edit independently triggers production investigation. Persist portable evidence under a configurable repository location such as `.mnm`. Reassessment from scratch must be possible without destroying prior decisions.

The long-term Java approach combines source, compiler semantics and class files. The names of flags, formats, model providers, dependency versions, database dialects and reporting thresholds beyond the confirmed gates remain open. A public smoke pilot has run. The 0A study was replaced by Q67 before it ran.

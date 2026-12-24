# Roadmap and handoff

**On pause since 2026-12-24.** The user paused MNM to rethink it. The code, results and decisions stay as they are. The reasons:

- The [question study](../benchmarks/questions/summary.md) found that MNM adds useful gaps but too much noise. Why it helps is not settled.
- Running Java means teaching MNM one type and shape after another. Plain code was 17.6% of the changed units in [real Spring applications](../benchmarks/application/summary.md), and MNM accepted 2.6% when that was counted.
- The user's main problem is the time it takes to review code and tests. Existing offline tools, run on changed code only, look like a cheaper first thing to try. That work happens outside this repository.

The rest of this page is the plan as it stood on that day.

**Status.** The comparison and test audit [pilot](../benchmarks/0a/README.md) works on small Gradle libraries. The [reach count](../benchmarks/reach/summary.md) has run, so step 1 is done. The [question loop](question-loop.md) is partly built: `mnm explore` and `mnm questions` work and answers are saved and rechecked, a linked test can be checked, and a branch can be asked about alone. It has [run on one library](../benchmarks/loop/brigadier/README.md), where 33 of 200 questions are still open, so step 2 is not done. The [application count](../benchmarks/application/summary.md) has run too: plain code is 17.6% of the changed units in real Spring applications.

**Next, if resumed.** The [result](../benchmarks/questions/summary.md) is that the loop finds things but costs too much (2026-12-24). Improve the questions, then repeat the study with ten new cases. Step 3 stays paused (Q71).

The [work plan](work-plan.md) splits the steps into tasks and shows what is ready to start.

Java comes first and gets finished before another language starts (Q66). Until then MNM is tested on [small open source projects](open-source.md).

## Java, in order

| Step | Build | Done when |
|---|---|---|
| 1. Measure | The [reach count](experiments.md#reach-count) on small open source projects | We know how many changed methods MNM can compare and what blocks the rest |
| 2. Question loop | Find undecided behavior, look up or ask for an answer, save it and check the test that protects it. Whole repository and branch, plain methods only. | The [question study](../benchmarks/questions/README.md) shows the questions are useful, a small project whose intent the user owns reaches zero open questions, and a later change that breaks a decision is reported |
| 3. Normal Java code. Paused until the study in step 2 shows the questions are useful. | In the order the study and the [application count](../benchmarks/application/README.md) give. Until then, the order the reach count gave: building real projects, objects, files and paths, collections, then `BigDecimal`, dates and tests that use outside libraries or several modules | The main blockers from step 1 are gone |
| 4. Spring, Postgres, Liquibase | Start the application against a disposable database. Send requests and check responses and stored rows. | A small Spring application reaches zero open questions for its HTTP and database behavior |
| 5. RabbitMQ | Send messages, including duplicates and redelivery. Check consumers and published messages. | The same, for its messaging behavior |
| 6. Failures | Timeouts, partial success, rollback after an external effect, and two requests at once | Each supported failure is either decided and tested or listed as open |
| 7. Final check | Plant known bugs in several small Spring applications and run full audits | Planted bugs are found, misses are explained and every audit reaches zero open questions |

Java is finished when step 7 passes. Set the projects, the planted bugs and the passing score before running it.

Step 2 comes before Spring because it is the main idea and is cheaper to get right on simple code. The study in step 2 can change the order inside step 3. Spring stays after step 3 (Q76). Every step keeps [isolation](execution-isolation.md), deterministic replay, structured output and an honest list of what was not checked.

Steps 2 to 7 also have to preserve finding identity across edits, reopen answers when their basis changes and recover from interruption. See [persistence](later/knowledge-and-persistence.md) and [incremental analysis](later/incremental-analysis.md).

## After Java

1. Ruby with Rails.
2. TypeScript with Fastify and Hono. Frontend TypeScript remains open.

Each language gets its own frontend and semantics. Share only what the Java work has shown to be common. Maven is excluded.

## Later capabilities

These stay in the design and do not block finishing Java. Move one forward only if a step above cannot meet its goal without it.

- [Static reasoning and proofs](later/behavioral-analysis.md), solvers and the [full architecture](later/architecture.md)
- [Simplification](later/simplification.md)
- Performance and resource advice, opaque database procedures and systematic concurrency analysis from [application models](later/application-models.md)
- Optional observation of a running application

The [countA fixture](later/reference-scenario.md) stays a useful worked example for steps 2 and 4.

## Open choices

- Exact Gradle and JDK versions, custom source sets and generated code.
- How Postgres and RabbitMQ containers are provisioned and pinned.
- Record formats, stable report schemas, exit codes and command names.
- What counts as one question. See the [open design points](question-loop.md#still-open).

Resolve a choice when its step needs it. Preserve [confirmed decisions](decisions/index.md) unless a user explicitly revises them.

# First usable version

This covers [roadmap](roadmap.md) steps 2 and 3, the [question loop](question-loop.md) on plain Java code. The product serves an agent editing a Java 21+ Gradle project and the person who answers its questions. It should produce a concrete example the agent can investigate, a reason a test may have lost protection, or an honest explanation of why evidence is unavailable. The [work plan](work-plan.md) has the tasks and the [code map](code-map.md) shows what exists. The [broader architecture](architecture.md) describes later verification capabilities.

## Three independent routes

| Change | Investigation | Minimum useful result |
|---|---|---|
| Modified executable behavior | Compare previous and current versions with equivalent inputs. Also explore the candidate. | A reproducible difference, bounded observation of agreement or explicit gap |
| New unit with no predecessor | Explore current behavior, boundaries and untested relationships | Distinct outcomes, candidate missing cases and questions about intent |
| Test or fixture changed or removed | Compare old and current expectations, locate protected production code and remaining evidence | Lost guarantee, equivalent protection with evidence, or explicit uncertainty |

The routes can overlap. An untouched test still participates when a production method changes. Test-only changes still trigger production investigation. A removed method requires a lost-behavior review. A rename or incompatible signature needs justified matching before executions can be paired.

## Ownership

| Rust core | Thin first-party Java helper |
|---|---|
| Discover Git changes and Gradle inputs, coordinate isolated builds | Load a specific compiled target in its assigned environment |
| Plan inputs, select tests, assign case identities and control seeds | Construct supported inputs and receivers through ordinary construction |
| Compare observations, shrink witnesses, group differences | Invoke the selected operation, capture return or exception and permitted state |
| Persist knowledge, enforce policy and issue reports | Return typed results and explicit setup, construction or invocation failures |

Keep domain judgment, input strategy, comparison policy and verification status out of the helper. External Gradle, JDK and testing tools remain prerequisites where needed. A Java process by itself provides no isolation guarantee.

## Scope of construction

**A · pure methods.** Start with static or otherwise isolated operations accepting primitives, boxed values, strings and enums. Candidate expansions include BigDecimal, BigInteger, UUID, date/time values, arrays, lists, sets, maps and Optional. Document which types and comparisons have actually been qualified.

**B · constructible objects.** Include records, ordinary classes, nested values, instance methods and simple services whose required dependencies can be safely constructed. Preserve constructor validation, identity relationships, required receiver state and fixture provenance. Cycles, arbitrary object graphs, uncontrolled initialization and missing dependencies can block an individual case.

**C · application execution.** This follows in roadmap steps 4–6 with a real Spring application, Postgres, Liquibase and RabbitMQ in disposable containers. Transactions across several services wait. Reading a validation annotation or testing an ordinary method inside a Spring project does not establish that the real application enforces validation.

## Run lifecycle

1. Capture the analyzed snapshot, target, affected declarations and associated tests. Load applicable decisions, comparison rules and examples.
2. Check prerequisites and [isolation](execution-isolation.md). Preserve source-only findings when execution is unavailable.
3. Prepare the candidate and, where applicable, the [isolated reference](differential-execution.md). Verify build identity before use.
4. Plan [inputs](input-generation.md), replay historical cases, execute deterministic candidates and then explore adaptively. Record why each case was selected.
5. Collect independent typed observations. [Compare and group](comparison.md) differences, [minimize](shrinking.md) representative cases and retain links to all supporting examples.
6. In parallel with the reasoning about production, audit affected expectations, including unchanged tests and disappeared protection. Separate a proposed assertion from established business intent.
7. Look up an answer for each undecided behavior and ask the user about the rest. Save sanitized [knowledge](knowledge-and-persistence.md), emit [structured results](configuration.md) and make uncertainties and interrupted work visible. Recheck after authorized fixes.

## What completion means

The work is complete when no question or violation is open and every decision has a test. The list of unchecked behavior stays visible. A successful run can say what happened for identified inputs. It cannot certify all unobserved values. Keep run completion, observed difference, intended behavior, execution support and policy outcome separate. A missing reference prevents comparison but may still allow candidate exploration. A missing candidate build prevents executable claims about the new code.

The proposed implementation starts with a minimal execution path and source inspection. Evaluate Tree-sitter for predicates and affected units. Adopt SCIP, bytecode processing, Salsa, SQLite or solver integration only when evidence justifies the dependency. Full static verification, broad framework models and performance optimization are separate milestones.

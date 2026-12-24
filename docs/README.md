# Documentation

New here? Read the [question loop](question-loop.md), then the [roadmap](roadmap.md). That is enough to understand the project.

## Using MNM

| Page | What it answers |
|---|---|
| [Commands and reports](commands.md) | What does each command do, and how do I read its output? |
| [Agent integration](agent-integration.md) | How should my coding agent use it? |
| [Test auditing](test-auditing.md) | How are tests checked, run and mutated? The later sections are plans. |
| [Question records](question-records.md) | What do questions, answers and saved decisions look like? |

## Building MNM now

| Page | What it answers |
|---|---|
| [Agent instructions](../AGENTS.md) | Which rules apply when I change MNM? |
| [Work plan](work-plan.md) | Which task is next? |
| [Code map](code-map.md) | Where is what in the source, and how do I run the tests? |
| [Decisions](decisions/index.md) | What has the user already decided? |
| [Input generation](input-generation.md) | Which values does MNM try? The first half exists. |
| [Calls before the question](setup-calls.md) | How could MNM reach behavior that needs earlier calls? Accepted, partly built. |
| [Comparison](comparison.md) | What counts as a difference? |
| [Isolation](execution-isolation.md) | How is unknown code kept contained? |
| [Open source rules](open-source.md) | How do we treat other people's projects? |

## Measurements

| Page | State |
|---|---|
| [Question study](../benchmarks/questions/summary.md) | Run. The loop finds things but costs too much. |
| [Reach count](../benchmarks/reach/summary.md) | Done. How many changed methods can MNM run? |
| [Application count](../benchmarks/application/summary.md) | Done. How much of a real application is plain code? |
| [Question loop on brigadier](../benchmarks/loop/brigadier/README.md) | Done. The first run on a real library |
| [Experiments](experiments.md) | Overview, and later technology checks |

## Design for later

The pages in `later/` are mostly not built. Read one when a task links to it.

- **Product:** [vision](vision.md), [requirements](product-requirements.md), [acceptance checks](acceptance.md), [glossary](glossary.md), [worked example](later/reference-scenario.md)
- **First version:** [overview](mvp-architecture.md), [comparing two versions](later/differential-execution.md), [exploring new code](later/behavioral-exploration.md), [shrinking examples](later/shrinking.md)
- **Saving and reusing results:** [knowledge](later/knowledge-and-persistence.md), [incremental analysis](later/incremental-analysis.md), [verification model](later/verification-model.md), [proposed CLI](later/configuration.md), [FF integration](later/ff-integration.md)
- **Much later:** [architecture](later/architecture.md), [static analysis](later/behavioral-analysis.md), [application models](later/application-models.md), [simplification](later/simplification.md), [technical research](later/technical-research.md)

## Kept as a record

Replaced or unscheduled plans are in `history/`. The 0A study was replaced before it ran: [plan](history/experiment-0a.md), [protocol](../benchmarks/0a/protocol.md), [scoring](../benchmarks/0a/scoring.md), [pilot results](../benchmarks/0a/README.md). [0B](history/experiment-0b.md) and [0C](history/experiment-0c.md) are not scheduled. The [benchmark methodology](benchmark-methodology.md) still applies to blinding and records. The [audit controls](../benchmarks/audit/README.md) are small public examples.

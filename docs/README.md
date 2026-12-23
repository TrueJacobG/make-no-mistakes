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
| [Comparison](comparison.md) | What counts as a difference? |
| [Isolation](execution-isolation.md) | How is unknown code kept contained? |
| [Open source rules](open-source.md) | How do we treat other people's projects? |

## Measurements

| Page | State |
|---|---|
| [Question study](../benchmarks/questions/README.md) | Next. Are the questions worth answering? |
| [Reach count](../benchmarks/reach/summary.md) | Done. How many changed methods can MNM run? |
| [Application count](../benchmarks/application/summary.md) | Done. How much of a real application is plain code? |
| [Question loop on brigadier](../benchmarks/loop/brigadier/README.md) | Done. The first run on a real library |
| [Experiments](experiments.md) | Overview, and later technology checks |

## Design for later

Most of this is not built. Read a page when a task links to it.

- **Product:** [vision](vision.md), [requirements](product-requirements.md), [acceptance checks](acceptance.md), [glossary](glossary.md), [worked example](reference-scenario.md)
- **First version:** [overview](mvp-architecture.md), [comparing two versions](differential-execution.md), [exploring new code](behavioral-exploration.md), [shrinking examples](shrinking.md)
- **Saving and reusing results:** [knowledge](knowledge-and-persistence.md), [incremental analysis](incremental-analysis.md), [verification model](verification-model.md), [proposed CLI](configuration.md), [FF integration](ff-integration.md)
- **Much later:** [architecture](architecture.md), [static analysis](behavioral-analysis.md), [application models](application-models.md), [simplification](simplification.md), [technical research](technical-research.md)

## Kept as a record

The 0A study was replaced before it ran: [plan](experiment-0a.md), [protocol](../benchmarks/0a/protocol.md), [scoring](../benchmarks/0a/scoring.md), [pilot results](../benchmarks/0a/README.md). [0B](experiment-0b.md) and [0C](experiment-0c.md) are not scheduled. The [benchmark methodology](benchmark-methodology.md) still applies to blinding and records. The [audit controls](../benchmarks/audit/README.md) are small public examples.

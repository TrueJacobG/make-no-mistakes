# Behavioral exploration

Use a single executable version to discover observable outcomes and missing questions. This route serves newly added methods and supplements comparisons of existing ones. It does not need a written contract to begin.

## Example of a new shipping calculation

A new method accepts an order amount and a country. The following observations are illustrative.

| Candidate | Observation | Investigation |
|---|---|---|
| Missing amount | Null-related exception | Does a current entry point reject it first? |
| Negative amount | Shipping charge 5 | Is a refund possible and how should it be charged? |
| Zero amount | Shipping charge 5 | Does a free order qualify for free shipping? |
| 99.99 | Shipping charge 5 | Is the currency scale correct? |
| 100.00 | No charge | Is the threshold inclusive? |
| Missing country | Exception | Is the country optional or validated? |

Report distinct outcomes, input families, construction restrictions and meaningful tests already present. A surprising outcome is a question until intent and applicability are established. Reaching a method directly in the helper does not establish production reachability. Retain the distinction even when a whole-program model is unavailable.

## Adaptive exploration

Begin with [required deterministic candidates](../input-generation.md). Record duplicate origins and why cases could not run. Then prioritize additional cases around newly observed boundaries, distinct exception types, object mutations, changed comparison outcomes and previously unexplored predicate combinations. Use actual path evidence only when instrumentation is available. Label an inferred unexplored branch as a hypothesis.

For a promotion requiring a non-VIP customer and amount of at least 100, try holding the amount at 100 while toggling membership and promotion. Varying amount alone under VIP status may never exercise the relevant rule. Preserve the seed, traversal order and feedback signals necessary to explain the choice.

## Stopping rule

Before a run, define the applicable deterministic obligations, combination strategy, novelty definition and consecutive no-novelty window. Exact defaults await experiments. Record the effective choices. Novelty could include a new effect family, branch, failure type or distinguishing relation. A new arbitrary UUID or one more numeric result from a continuous calculation should not keep exploration running forever.

1. Account for historical regressions, deterministic boundaries, relevant changed predicates, fixtures and planned combinations. Count successful, duplicate, rejected, blocked and pending cases separately.
2. During adaptive exploration, reset the no-novelty counter on a meaningful new observation. Stop normally when required work has finished and the recorded window has elapsed.
3. If interrupted by safety limits, unavailable construction, process failure or cancellation, report the affected incompleteness. Preserve discovered examples. Do not substitute exhaustion for convergence.
4. State what was explored, remaining gaps, any unavailable feedback channels and why generation ended. The rule is identical for all selected scopes.

A normal stop establishes completion of the planned exploration. It is not a proof over all inputs. Reproducible examples can seed test skeletons, future exploration and [Experiment 0B](../history/experiment-0b.md).

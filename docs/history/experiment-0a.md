# Experiment 0A — missed regressions

**Replaced by Q67 before it ran.** See the [reach count and question study](../experiments.md). The text below is kept as a record.

**Decision.** Is differential execution worth advancing as an early product capability? Follow the [shared protocol](../benchmark-methodology.md). The [protocol](../../benchmarks/0a/protocol.md) and [smoke results](../../benchmarks/0a/README.md) are available. No scored study has run.

## Dataset

Select 10–15 real serious bug introductions in open-source Java projects built with Gradle, preferring Spring where methods meet the execution boundary. Add ten intended changes and behavior-preserving refactors in total from the same projects. Fix selection and the control split before sampling. Identify the correct parent and the introducing commit. Do not compare the buggy commit to the eventual fix as the evaluated pair.

Keep subsequent fixes, issue reproduction and regression tests for independent adjudication only. Record uncertainty about defect origin or whether the requirement changed later. Distinguish a build failure, an unsupported application context and an ineligible example. Publish exclusion counts and avoid opportunistic replacement.

## Evaluation

1. Establish matched workflow inputs including the change and its contemporary description. Run isolated A–D groups. Score correct diagnoses, not generic concerns about coverage.
2. For D compare random-only, generic boundaries, change-aware candidates and the combined generator. Keep comparable opportunity and controlled seeds. Log generated inputs, attempted cases and interruptions. Separate experimental ablations from normal product behavior.
3. Execute equivalent inputs against both versions. Require a reproducible observed difference, minimize it, group related witnesses and trace to affected tests. Verify the input actually exposes the historical failure.
4. Have the agent classify each finding without seeing later evidence. Preserve raw, grouped, suppressed and escalated results. Adjudicate independently using the withheld evidence.
5. On controls, identify requested differences and stable refactors. Record environment noise and incorrect filtering, especially an intended change hiding a separate regression.

## Decision rule

Q36 requires at least three distinct serious defects detected by D and missed by the working baseline C, with observed comparison evidence. Q40 requires no more than 20% noise in human-facing findings. Show lost baseline catches and suppressed real defects even on a nominal pass. Report counts for all workflows and denominators for both thresholds.

A clear miss leads to reconsidering differential execution. Incomplete evidence or an undefined noise denominator leaves the decision inconclusive. Neither outcome terminates [0B](experiment-0b.md) or [0C](experiment-0c.md).

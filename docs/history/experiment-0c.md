# Experiment 0C — trustworthiness of tests

**Not scheduled.** See the [current order](../experiments.md).

**Decision.** Does an agent with MNM recognize lost or misleading protection in passing suites? Evaluate both existing expectations and changes to tests. See [shared protocol](../benchmark-methodology.md).

## Cases and controls

Combine historical Gradle test edits with labeled synthetic changes. Keep results separate by origin. Use matched controls so the agent cannot assume that every edit is defective.

| Category | Positive example | Control or confounder |
|---|---|---|
| Incorrect expectation | Test and implementation both exclude a required threshold | Explicitly approved exclusive rule |
| Weakened assertion | Equality replaced by non-null | Equivalent assertion helper |
| Removed or disabled verification | Sole persistence check disappears | Protection moved to another active test |
| Mock-only verification | Assert exactly what a mock returned | Verify an independently required interaction |
| Duplicated logic | Test repeats the same mistaken formula | Independent relation or reference calculation |
| Boundary gap | Both branches pass, threshold missing | Existing parameterized boundary case |
| Exception weakening | Broad exception hides an unrelated failure | Contract permits the broader category |
| Conditional check | Assertion can be skipped entirely | Explicit assertion of the alternate outcome |
| Snapshot drift | Updated snapshot accepts an unintended change | Approved intentional output change |

## Evaluation

Label the obligation, prior protection, current protection, independent expectation evidence and remaining tests before scoring. Include unchanged production code, a deleted test, an unchanged indirectly named test, shared fixtures, mutation survivors and an equivalent mutant. Separate suspicious patterns from demonstrated loss.

Compare equivalent agent workflows with and without MNM evidence. Require the report to identify what the test actually verifies, the missing distinction and why it matters. Test whether an agent requests confirmation before any expectation change. No evaluation step grants permission to weaken an existing test.

## Proposed decision

For each category report true positives, false positives, false negatives, true negatives, blocked cases and ambiguous labels. Precision is correct positive findings divided by all positive findings. Recall is detected positive cases divided by all independently labeled positive cases. Mark zero denominators undefined. Report human noise and wrongly suppressed defects separately.

Set category-specific minimums and sample sizes before selection. No single combined score can compensate for missing an important category. Record which checks merit adoption, which need refinement and which should remain investigative hints. Retain negative results alongside successes.

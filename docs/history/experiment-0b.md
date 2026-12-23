# Experiment 0B — overlooked behavior in new code

**Not scheduled.** The [question study](../experiments.md#question-study) comes first. Its [protocol](../../benchmarks/questions/README.md) uses new changes written by an AI instead of this case selection.

**Decision.** Can an agent with single-version exploration identify consequential cases missed during initial implementation? This decision is independent of 0A. Use the [shared protocol](../benchmark-methodology.md).

## Proposed dataset

Identify 10–15 new operations with later documented defects. Use real Gradle Java histories and include comparable correct introductions as controls. Freeze the control count and selection criteria before sampling. Confirm that the operation was genuinely new, the later fix addresses behavior already required at introduction and the evidence is applicable. Exclude requirement changes from positive labels.

Example history: A adds a shipping calculation, B repairs negative amount handling, C adds a regression test. The evaluated code and available knowledge stop at A. Keep B and C for scoring. A new endpoint requiring Spring startup is outside initial execution support. A constructible calculation behind it may still be eligible.

## Evaluation

- Use equivalent information for the baseline agent and the agent with exploration. A parent can establish that a method is new. It cannot supply an expected output for an absent operation.
- Generate boundary, fixture, relationship and seeded candidates. Compare strategies and preserve feedback and shrink history. Record construction failures separately from application responses.
- Ask whether each reported scenario is reachable, consequential, already tested and independently diagnosable at introduction. Preserve reasonable open questions separately from confirmed defects.
- Match reports to the withheld evidence. Track independently useful missing tests even when no historical bug is confirmed. Count neither unsupported inputs nor speculative defects as confirmed catches.

## Proposed decision

Evaluate at least three additional serious defects and at most 20% human-facing noise as a candidate gate. Confirm the sample, threshold and treatment of controls before the study. Q36 established the numerical catch requirement for 0A only. Report C-only and D-only results, unseen boundary families, test improvements, dismissed true issues and blocked cases. A useful test suggestion alone does not establish a defect.

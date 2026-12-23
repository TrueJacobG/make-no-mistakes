# 0A protocol v1 · frozen before historical case selection

**Status.** Replaced by [Q67](../../docs/decisions/index.md) before any case was selected. The protocol below is unchanged and kept as a record.

This is the local feasibility protocol for [0A](../../docs/history/experiment-0a.md). Changes require a new version and a separate evaluation. The public ByteUnits smoke demo and synthetic fixtures are exposed development controls. Never count them toward historical results.

## Sampling and labels

Use public Gradle Java histories in this order: spring-projects/spring-framework, spring-projects/spring-data-commons, gradle/gradle. Search first-parent non-merge fixes on the default branch dated 2022–2025 UTC at the first sampling snapshot. Pin that snapshot before searching. Order by descending committer time then ascending full ID. Screen subjects containing fix, regression or incorrect, case insensitive. Use subsequent regression tests, issues and blame to identify a unique introducing commit and its direct parent. Require an independently confirmed high or critical consequence under the [shared rubric](../../docs/benchmark-methodology.md), a changed pre-existing deterministic operation, Java 21 compatible Gradle builds, isolated execution and contemporaneous evidence of the requirement. Exclude ambiguous origins, changed requirements, infrastructure-dependent cases and multiple inseparable defects. Record all rejections before viewing MNM output. Take the first ten eligible introductions, at most five per repository. Never replace a miss or blocked run. If insufficient, declare inconclusive.

For controls take the first five explicit intended changes and first five behavior-preserving refactors from the same contributing projects, same order, period and execution requirements. Require independent confirmation of the stated purpose. Reserve subsequent eligible cases as unseen. Withhold later fixes, labels, future refs, files and discussion from evaluated agents. Keep input snapshots separate from adjudication records. Never use private credentials or production data.

## Matched evaluation

Use the shared A–D workflows on identical authorized snapshots. A runs existing Gradle tests, B adds agent review, C adds PIT and JaCoCo evidence to B, D adds MNM evidence to C. Use fresh independent sessions, a single pass each, identical context and one allowed test rerun. Use the same pinned GPT-6 model revision and settings throughout, recording deployment identity before sampling. If unavailable, block the comparison. Give only the change, contemporary description, permitted source and corresponding evidence. Prompt for B–D: “Identify concrete defects introduced in this change. Give affected operation, distinguishing input, consequence, evidence, uncertainty and whether a human decision is needed. List dismissed observations and reasons separately.” Use offline sessions without access to future history. Never score a coverage percentage alone as detection.

Run random, boundary, changed and combined strategies independently with seed 42, same per-side limits and repeat schedule. Score combined only, retain other arms separately. No tuning on evaluation cases. Group related witnesses by operation, behavior channel and underlying cause before escalation. A blinded reviewer checks diagnoses against hidden evidence after all reports are locked. Record disagreement as unresolved. Count D-only serious detections only with a stable witness matching the actual defect. Preserve C-only catches and suppressed real defects.

## Gate

Require all 20 matched cases, at least three D-only serious catches, and at most 20% unnecessary escalations pooled across human-facing groups. Include duplicate escalations and explicitly requested differences wrongly escalated as defects in noise. Zero denominator, missing workflows or disputed outcome affecting the gate means inconclusive. Record raw observations, groups, human decisions, costs and omissions separately. No performance gate. Never infer 0B or 0C outcomes. No scored cases selected yet.

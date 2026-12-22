# Permanent benchmark methodology

**Status.** Q67 replaced the 0A study with a [reach count and a question study](experiments.md). The rules on blinding, records and noise below still apply. The 0A gate and checklist are kept as history. The [public demo](../benchmarks/0a/README.md) is complete. No scored cases were selected.

Q36 set a numerical gate for 0A. Q40 places the noise ceiling at the human stage. Q41 gives each study an independent continuation decision. Scope and scoring details below are proposals to settle before selecting cases.

## Prepare before sampling

1. Record the hypothesis, supported Java and Gradle conditions, selection window, project sources, sample size, ordering or sampling method, control mix and eligibility rules. Prefer relevant Spring projects with independently executable methods. Report the resulting selection bias.
2. Define what evidence establishes the introducing revision, independent expected behavior, consequence and severity. Specify how to handle ambiguous intent, multiple defects, merge commits, flaky runs and unavailable dependencies. Preserve rejection reasons and counts. Do not select only examples that MNM can already detect.
3. Fix the model, prompt, context, agent tools, opportunity to run tests, repeat policy, input generation configurations, grouping, safety limits, adjudication process and measurement definitions. Record differences across workflows. Do not tune against the final evaluation set.
4. Separate the material visible at the time of the change from later fixes and regression tests used for scoring. Restrict access to future history, descriptions, branches, logs, cached future artifacts and answer keys during evaluation. Record possible model familiarity with public fixes. Reserve unseen cases for later independent checks.

## Compare workflows

| Group | Available evidence |
|---|---|
| A | Existing test outcomes |
| B | Existing tests and a reviewing agent |
| C | Group B plus PIT and JaCoCo evidence |
| D | Group C plus the MNM capability under evaluation |

The primary comparison is C versus D on matched cases. Preserve the same task description, revisions, agent prompt policy, access and external constraints. Use separate clean sessions to avoid transferring diagnoses. Give D only the additional evidence under study. If a baseline cannot run, report blocked or incomparable. An unavailable baseline does not count as a miss.

A coverage report can identify unexecuted code. A surviving mutation may reveal a weak test. Neither alone identifies a specific historical defect. Credit a workflow when its report identifies the actual failure, relevant condition and consequence, supported by a reproducible case or independently checkable explanation. For 0A require an observed distinguishing input for MNM credit. Keep warnings, agent diagnoses, proposed fixes and independently validated diagnoses separate.

## Proposed severity and noise rules

Count critical or high consequences as serious. Examples include unauthorized access, irreversible corruption, material incorrect financial results, incorrect persisted business state or failure of a major business operation. A change to a public response alone does not establish severity. Record medium recoverable domain errors and low cosmetic differences separately. Establish consequence using independent history before inspecting tool success.

Use one independently adjudicated underlying defect as the unit of detection. Count it once per workflow even if multiple inputs or findings reveal it. Distinguish D-only catches, C-only catches, shared catches, misses and blocked cases. Report both additional and lost detections.

Measure three stages on every case.

| Stage | Preserve |
|---|---|
| Raw observations | Attempts, stable witnesses, duplicate counts, environment variation and unsupported outcomes |
| Agent-facing groups | Distinct reported issues, group membership, merges, splits and classification |
| Human-facing findings | Unique actionable issues or questions actually escalated, verdict, rationale and noise classification |

Proposed human noise share is adjudicated noisy human-facing findings divided by all adjudicated human-facing findings, pooled over defects and controls. Show counts as well as ratios. One noisy finding out of five meets 20%. One out of four exceeds it. With zero escalations the ratio is undefined. Report insufficient evidence rather than claiming a zero-noise pass. Disputed labels stay visible with sensitivity bounds. Do not remove difficult cases to meet the threshold.

Examples of noise include environment-only variation presented as a defect, repeated reports of the same cause and unnecessary escalation of an explicitly requested difference. An intentional difference is a valid observation. A real decision requiring confirmation can be useful. Separate beneficial changes, genuine ambiguity and technical blockers. Record every true issue lost in generation, grouping or agent filtering. A correct agent diagnosis resolved without interruption is distinct from a silently dismissed defect.

## Reproducible results

Machine-readable output is required from the first experiment. Include study and protocol revision, case ID, project and revision references, toolchain, dependencies, platform, model and prompt identity, available evidence, generation strategy, seed, stopping reason, comparison rules, observed outcomes, finding groups, adjudication, suppression reasons and final disposition. Keep the answer key separate from evaluated inputs.

Measure conditional detection rates, false reports, diagnosis time, execution duration, agent tokens and cost where available, memory, reproducibility, explanation quality and proposed fix validity. Record missing measurements explicitly. No performance targets. Show per-case and per-project results. A small feasibility study does not estimate general reliability.

## Permanent collection

Proposed future benchmark categories are regressions, new behavior, test weaknesses, intended changes, equivalent refactorings and results. Retain revision references, selection and rejection logs, sanitized reproduction instructions, input recipes, model and tool versions, limitations, failures and decision records. Prefer references to copying third-party code or binaries. Check permissions and licensing before redistribution. Keep credentials, private paths and raw user data out of reports.

Make the methodology and approved outcomes available for others to inspect, including cases where an agent outperformed MNM. Repeat against prior cases to measure drift and separately report unseen evaluations. Mark a case as exposed once its answer is shared. Never claim a published case remains blind. Publication itself requires authorization.

## Handoff checklist for the next agent

The next deliverable is a reviewable protocol before any case selection. Record each item as confirmed, proposed or unresolved. Keep the approved protocol revision tied to every result.

| Settle first | Already decided | Still to specify |
|---|---|---|
| Population | Public Java history, Gradle only, method-level execution | Sampling window, project list, JDK compatibility, ordering and replacement policy |
| 0A | 10–15 defects plus 10 controls, three additional serious detections, at most 20% human noise | Severity labels, control split, exposure limits and disputed outcomes |
| 0B and 0C | Independent assessment, with new methods and test quality evaluated separately | Sample sizes, controls, continuation thresholds and minimum usable denominators |
| Workflow fairness | Track incremental value and filtering losses | Model and prompt, repeated trials, access parity and adjudicator blinding |
| Execution | Isolation mandatory, no production data | Provider qualification, controlled dependency provisioning and interruption reporting |
| Evidence | Machine-readable from the start, permanent transparent results | Record schema, redaction, held-out case handling and review before publication |

No project history has been sampled. Do not select illustrative successes first and then derive eligibility rules from them.

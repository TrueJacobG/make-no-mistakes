# Optional Full Framework integration

**Decision Q48.** FF owns a dedicated `ff-mnm` skill that runs immediately after `ff-review` on relevant projects. This specification describes the integration. No skill is installed or modified here.

| MNM repository | Full Framework repository |
|---|---|
| CLI, execution, evidence, generic agent guidance and structured output | Workflow placement, applicability policy, authorized knowledge access and user interaction |
| Portable records, comparison rules and optional test skeletons | Project-specific interpretation, test conventions and approved vault updates |

## Proposed workflow

1. After review, consult the FF project configuration and change scope. Skip genuinely inapplicable projects with a reason. A supported project missing a prerequisite is blocked or partial, never a successful skip.
2. Identify the target and current snapshot. Run normal incremental verification by default. No extra invocation before editing is required. MNM builds or reuses the reference [on demand](differential-execution.md).
3. Inspect machine-readable completeness, source and test relationships, changed outcomes, unsupported methods and lost guarantees. Review affected prior findings even when change health is clean.
4. Retrieve relevant authorized business knowledge. Compare observed behavior with independent intent. Record filtered findings and rationale. Group unresolved questions by decision and prioritize high consequences.
5. Propose missing tests or corrections. An agent may apply only separately authorized changes. Always obtain explicit user confirmation before changing an existing test expectation. Preserve confirmation scope and reason.
6. If code or tests change, rerun affected project verification and review, then invoke ff-mnm again on the updated snapshot. If only a decision changes, reassess affected findings. Avoid repeating a loop without new evidence.
7. Report unresolved and acknowledged risks separately, save approved knowledge and return control to the existing FF workflow. A successful check grants no staging, commit, push or release permission.

The general [agent guide](agent-integration.md) lists other ways consumers can query MNM. Those are optional uses, not additional FF hooks. Standalone use must remain possible without a vault, FF or AI provider.

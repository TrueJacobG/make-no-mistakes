# Knowledge and persistence

A useful record lets another agent reconstruct why a claim was accepted, who established the expectation and which changes would reopen it. Store human knowledge independently of regenerable computational data.

## Proposed storage layout

| Location | Role | Default treatment |
|---|---|---|
| `.mnm/config.toml` | Portable project preferences and model choices | Share |
| `.mnm/contracts/` | Versioned expectations and examples | Share approved content |
| `.mnm/decisions/` | Answers, scope, rationale and supersession | Share curated decisions or reference an external source |
| `.mnm/acknowledgments/` | Explicit residual risks and invalidation conditions | Share when authorized |
| `.mnm/proofs/` | Portable verification records with evidence references | Share compact reproducible records |
| `.mnm/findings/` | Durable issue identities and dispositions | Share curated records, keep all results locally |
| `.mnm/baseline/` | Portable comparison manifest and input identities | Share deliberately selected baselines |
| `.mnm/.local/` | Proposed SQLite index, graphs, raw tool artifacts, generated reports and caches | Local, excluded from version control |

Support keeping all portable verification knowledge in the repository. Storage policy can route approved knowledge categories to an external vault through an agent. Never require committing transient results. MNM does not create any of these yet. Decisions come first, in the proposed [record format](question-records.md#saved-decision).

## Record design

| Record | Essential information |
|---|---|
| Contract | Stable ID, scope, condition, expected result or effects, authority, revision and example |
| Decision | Question, answer, applicable cases, reason, origin (the user or a cited source), protecting test and superseded record |
| Verification | Claim, snapshot, context, evidence kind, derivation or witness, assumptions, dependencies, model revisions and limitations |
| Test link | Test and case identity, obligation, observed or inferred relationship, assertion and mutation evidence |
| Finding | Stable identity, scenario, severity, technical conclusion, status, exposure, evidence, proposed resolution and history |
| Acknowledgment | Exact residual risk, explicit user action, applicable boundary, rationale and review triggers |
| Baseline | Snapshot identity, configuration, analysis coverage, tool and model versions, record references and omissions |

Example record in prose: contract C17 requires uppercase ASCII A counting for the validated endpoint. Decision D4 confirms case sensitivity. Evidence E9 bounds the result by 100 under validation V2. Tests T3 and T4 distinguish uppercase, lowercase and empty input. Altering the validation can invalidate E9 without superseding D4. Changing D4 requires reexamining both tests and user confirmation before changing their expectations.

## Authority and conflicts

Maintain one authoritative expectation per scope and revision. A vault entry may be authoritative while a portable contract is its approved projection. Link them by stable reference and revision. Do not copy private text or machine paths into shared records. If revisions diverge, preserve both references and ask the user to reconcile them. If a vault is unavailable, identify which conclusions still have independent evidence.

A fresh audit can challenge applicability of a confirmed decision. It cannot revoke that decision automatically. Never promote current implementation output into a contract simply because previous knowledge is missing.

## Finding lifecycle and prioritization

Persist all findings before interactive resolution. Separate technical conclusion from workflow state. A finding may be new, investigated, awaiting input, deferred, ready to resolve, proposed, implemented, verified, resolved or reopened. Deferral and acknowledgment do not imply correction. Verify a fix before closing. Reopen when dependencies change or evidence becomes invalid.

Rank by consequence, reachability, strength of evidence, affected domains and entry points, regression status and how many uncertainties one decision could resolve. Group by common assumptions. A question about whether refunds permit negative totals can unblock multiple reports. Present urgent independently actionable issues first, then the rest in domain batches. Always show how many remain. Preserve progress when the user stops.

Use a stable identity derived from the logical rule and subject, with occurrences and exposure tracked separately. Reconcile moves through symbol history where reliable. Avoid merging two unrelated findings that happen to share a line number. Keep orphaned decisions visible for review after deletion.

## Safety and recovery

Separate local caches from portable records. Discarding a cache must not erase confirmed expectations. Reject incompatible cache versions, interrupted snapshots and stale evidence. Preserve the last complete comparison point until a replacement is validated. Detect concurrent updates to human records and reconcile rather than overwriting them. Regenerate deterministic outputs in stable order to avoid noisy diffs.

Do not store secrets, raw customer payloads or production traces. Prefer synthetic witnesses, value categories and project-relative locations. Review reports and external knowledge exports for sensitive content. A shareable format does not authorize external publication.

## Historical examples and comparison policies

Keep approved, reviewable synthetic examples under a proposed `.mnm/examples/` location, organized by regression, boundary or confirmed behavior. Deduplicate equivalent cases while retaining all issue, test and decision links. Replay applicable historical failures early. A fixed issue can close while its regression example remains active.

Store the logical recipe, minimized input, provenance, applicable context, observation signature, independent expectation when available, comparison policy revision and related permanent test. Separate historical observations from current expectations. A fixture change or new constructor restriction can block replay. Keep the record and explain why it needs review. Stored examples complement permanent tests and cannot replace them.

Persist explicitly confirmed normalization policies separately from observations. Record scope, affected field, authority and triggers for review. A change to a policy should invalidate normalized comparisons and allow reassessment from preserved safe evidence. Keep raw builds, intermediate generator state and large diagnostic artifacts local. Shared examples and public benchmarks have separate permissions. See [shrinking](shrinking.md) and [comparison](comparison.md).

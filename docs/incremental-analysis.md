# Incremental analysis and baseline comparison

## Scope contract

| Invocation proposal | Starting scope | Required work |
|---|---|---|
| `mnm check --full` | All supported application and test units, configuration and models | Establish or revalidate the entire baseline and audit all tests |
| `mnm check` | All units in entire changed files | Expand to affected behavior, dependencies and tests |
| `mnm check --light` | Changed methods, constructors, fields and other declarations | Expand with the same rules and verification standard |

All three include test auditing, failure analysis, applicable mutation checks, simplification review and saved findings. Freshness is independent. A fresh check recomputes selected conclusions from evidence. It keeps human decisions and historical records available for comparison. No mode turns off scrutiny of associated tests.

## Selecting the comparison

Use the branch targeted for integration, which may be a release branch. Compare its merge base with the analyzed branch snapshot, including staged, unstaged and relevant new working files for local work. Record the resolved revisions and local content fingerprint. Avoid mixing changes made during a run with earlier artifacts.

If target, merge base or a compatible baseline cannot be established, say what is missing. Reconstruct the baseline in isolation when authorized or offer a full current assessment and label change classification incomplete. Never use an unrelated prior scan as the comparison. Repositories without history can still support a full assessment.

## Compute affected behavior

1. Inventory additions, edits, renames and deletions. Compare both old and new representations. A deleted symbol and its test relationships may exist only in the old graph.
2. Seed whole files by default. In light mode map hunks to declarations. Expand ambiguous edits conservatively. Imports, package annotations, shared fields, static initialization, build settings and migrations can affect many units.
3. Refresh production and test source relationships, compiler symbols and matching artifacts. Track constants referenced in source even when bytecode inlines their values.
4. Follow callers toward entry points to recompute reachable inputs. Follow relevant callees for effects and return guarantees. Follow returned values, state and persistence into downstream consumers.
5. For every affected production unit, discover associated tests across modules and layers. Reassess unchanged tests too. For a test change, locate protected production behavior and expectations. A deleted test triggers a search for remaining protection.
6. Recompute affected summaries until stable. Revisit cycles together. Stop propagation only for properties whose full dependency set and relevant guarantees remain equivalent. Widen scope or mark unknown when completeness is uncertain.
7. Reassess coverage, assertions, relevant mutations and changed assumptions. Reuse valid evidence with recorded reasons. An identical return summary cannot excuse ignoring a new branch or changed internal test obligation.
8. Compare old and new findings, obligations, exposure and evidence. Save a candidate snapshot without overwriting the comparison point prematurely.

## Invalidation examples

| Change | Minimum investigation |
|---|---|
| Add a caller with raw imported data | Recompute domains, callee safety, affected consumers and tests |
| Update DTO validation | Recheck enforcement on each path, reachable values and rejected requests |
| Delete a production method | Find stale references, old contracts, lost behavior and remaining tests |
| Edit a snapshot or matcher | Compare accepted outcomes and affected production guarantees |
| Change a database check | Follow existing rows, writers, readers, queries, derived ranges and tests |
| Change Java target, dependency or profile | Invalidate affected compiler evidence, generated code, framework bindings and model assumptions |
| Change confirmed decision | Reevaluate obligations, tests and acknowledgments sharing its scope |
| Refactor with identical output | Check effects, exception order, branches and test strength before reusing caller results |

## Two independent summaries

**Change health** covers new behavior, newly exposed failures, regressions, missing obligations and uncertainty introduced by the change. **Repository health** covers the last valid whole-repository picture plus subsequent known changes. Label the age and incomplete portions of that picture. An incremental run cannot claim every unrelated file was freshly reverified.

| Baseline comparison | Treatment |
|---|---|
| Same old issue, unchanged exposure, touched file | Highlight prominently. Do not automatically fail an independent change. |
| Old unresolved finding prevents a required new guarantee | Mark the new guarantee unresolved and explain the dependency. |
| Previously impossible defect gains a feasible caller | Regression, even if the defective line never changed |
| Old issue expands to another endpoint or a wider domain | Report the added exposure as new impact |
| Existing acknowledgment still applicable | Show it separately and preserve its boundary |
| Defect no longer observed because analysis failed | Unknown, never resolved |
| Evidence establishes the old problem is gone | Record resolution and its proof or test |

A finding identity should survive line movement. Compare affected scenarios and severity in addition to identity. A green change with old debt must still expose outstanding items, including acknowledged items. Never silently accept a changed rule by making the latest scan the new expected behavior.

## Correctness check

Compare incremental results with a fresh full run of the same snapshot and models, projected onto the affected behavior. Compare obligations, unknowns, test links, witnesses and dispositions, allowing differences in timing or order. Check that the selected scope includes all affected findings identified independently by comparing two full runs. Checking only the selected units would miss selection errors.

## First-release implementation boundary

Build the [reference on demand](differential-execution.md). Use two separate identities for the previous executable behavior and the stored verification baseline. The former can be wrong and the latter can be stale. Neither determines business intent on its own.

Route newly added methods to [single-version exploration](behavioral-exploration.md). For an existing change with a broken reference, record missing comparison evidence even if candidate exploration succeeds. Treat a deleted method as a lost-behavior investigation. A change to a test alone still requires comparing accepted outcomes and reviewing its production counterpart. First-release discovery can be incomplete. Disclose missing links instead of claiming full graph coverage.

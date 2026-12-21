# Simplification policy

This is a longer-term capability. The MVP's [counterexample shrinking](shrinking.md) simplifies individual inputs. It does not authorize or establish the safety of a production refactoring.

Reduce unnecessary behavior while protecting contractual results, failures, state changes and integrations. A smaller implementation is useful only when its required behavior stays intact.

## Candidates

Look for unreachable branches, redundant null checks, repeated validation, unused parameters, duplicated rules, overly broad input types, unnecessary dependency calls, redundant tests and avoidable repeated work. Distinguish facts about one call path from properties of every present caller.

A defensive condition may enforce an independent boundary, a deliberate invariant or compatibility with an active consumer. Verify its role before removing it. Do not invent future callers. A user can still explain planned usage and choose to retain a design.

## Scope and approval

**Local.** Propose the smallest internal change and necessary direct caller adjustments. An authorized agent may apply internal simplifications when preservation is established and editing is in scope. A check by itself changes no application code.

**Cascading.** Ask whether to explore the chain. Follow newly unnecessary parameters, data fetches, validations, dependencies and tests until no new justified opportunities arise. Present the complete impact report before applying broader changes. The user can exclude steps or provide missing reasons.

Public interfaces, database changes, changed exception behavior and business decisions require separate consideration. Internal preservation does not grant authority to change external expectations. Existing test expectation changes always require explicit confirmation.

## Example cascade

| Proposed step | Supporting fact | What could invalidate it |
|---|---|---|
| Remove account number counting | Digits cannot contain uppercase A | Unvalidated importer, nullable argument or unknown caller |
| Narrow score input to name | No other field contributes to the result | Getter side effects, authorization or other observed reads |
| Drop upstream validation | Score no longer needs digits | Invalid accounts may still have to be rejected |
| Fetch only the name | Other fields appear unused | Entity lifecycle hooks, locking, query multiplicity or lazy loading behavior |
| Consolidate tests | Same cases and effects appear protected | Unique failure behavior, boundary or integration guarantee |

The third step cannot follow automatically from the first. Explain this to the user before proposing a change to rejection behavior.

## Stronger domain types

When many paths independently validate account numbers, compare their actual accepted domains, normalization rules and exceptions. A value type enforcing ten digits at construction may remove duplicated checks. Check construction paths, deserialization, ORM compatibility, migration cost and nullable references. A well-formed contained value does not guarantee a non-null reference. Avoid adding types where the benefit is too small.

## Required report

List root observation, applicability, each proposed change and reason, affected files and callers, tests requiring review, external contracts, unresolved questions and rollback boundary. Show preserved, changed and unverified properties. Compare reachable branches or obligations only for the same scope. Where equivalence is unproven, state which tests or examples support confidence and what remains uncertain.

After an authorized change, recheck affected code and tests. Preserve any user rationale for rejecting a suggestion. Reopen only when relevant evidence changes.

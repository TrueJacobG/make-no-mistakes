# Behavioral analysis

This chapter describes the later static engine. The first release uses [generated inputs](../input-generation.md) and [observations](../comparison.md). Extracting a literal to test a boundary does not prove that the branch is reachable in production.

For each unit, answer what values can enter, how they change, what can leave, who relies on the outcome and which state or external effects change. Hold these answers separately from what people intend.

## Summaries

An intrinsic summary describes a unit under language and declared contract semantics. A contextual summary specializes it for a feasible invocation path. Keep contexts separate when merging would hide relevant differences.

| Field | Example |
|---|---|
| Identity and context | Method descriptor, source location, caller and active profile |
| Preconditions | Non-null arguments needed for normal return |
| Input facts | First length 0–100, second contains digits only |
| Relational output | Count bounded by occurrences in the first string |
| Exceptional exits | Null dereference before normal return |
| Effects | No writes, observable calls or external mutations |
| Cost | Traversal proportional to combined lengths |
| Evidence | Validation path, loop model, upstream and downstream dependencies |
| Limitations | Unresolved imports or unsupported loop relationship |

A caller introducing unvalidated data gets its own summary. Do not remove a contribution globally just because it has no effect on one path. See the [worked example](reference-scenario.md).

## Value domains

| Representation | Example | Important distinction |
|---|---|---|
| Unknown and unreachable | No usable constraint versus no feasible value | Missing evidence does not eliminate a path |
| Nullability and types | Null or a Customer subtype | A validated field does not make its containing reference non-null |
| Integer facts | Exact, interval, finite set, excluded value, congruence | Track width, signedness, conversion and wraparound |
| Boolean and predicates | Paid implies an existing payment reference under a contract | Preserve correlated conditions |
| Relations | b equals 100 minus a | Independent ranges lose precision |
| Strings | Length, possible characters, prefix, literal, pattern | Distinguish UTF-16 units, code points, locale and database units |
| Collections | Cardinality, element restrictions, order and aliasing | Mutation may invalidate prior facts |
| Object state | Order is created, paid or cancelled | Track transitions, identity, aliases and side effects |

## Proposed reasoning sequence

1. Extract entry conditions and enforcement evidence. Keep unknown origins explicit. Trace callers back to real entry points.
2. Build control flow with normal and exceptional edges. Refine facts separately on each branch. Track when methods can mutate shared objects.
3. At joins retain facts valid across alternatives. Keep separate paths when a lost relationship changes a relevant answer.
4. Calculate reusable method summaries. At a call, bind actual arguments, combine possible dispatch targets and propagate returns, exceptions and effects to consumers.
5. For loops and recursion iterate until facts stabilize. If convergence requires widening ranges, retain precision loss. Attempt narrowing or a supported invariant. Bounded exploration alone cannot establish unbounded safety.
6. Apply relational reasoning selectively when intervals are insufficient. Any solver encoding must preserve language operations. Record bounds, timeouts and unsupported expressions.
7. Generate boundary and counterexample candidates. Check reachability through the full context before presenting them as confirmed failures. Reproduce in isolation where appropriate.

## Precision examples

**Correlated values.** For a in 0–100 and b equal to 100 minus a, independent intervals give a sum in 0–200. The relation establishes exactly 100. A wide interval is useful for conservative screening but may invent infeasible values.

**Guarded division.** Returning early when b equals zero excludes division by zero on the remaining path. Java integer division of the minimum signed integer by −1 is a separate arithmetic case. Check the intended contract before classifying it.

**Downstream assumption.** A correct count can return zero. A consumer dividing an amount by that count must handle zero or establish a stronger precondition. Explain the mismatch at the consumer and trace back to the input.

**Loop invariants.** For a supported character-counting loop, after i iterations the mathematical count is between zero and i. To prove exact occurrences requires a stronger invariant about the processed prefix. A range proof alone cannot establish the choice of character, correct indexing or handling of repeated occurrences.

## Analysis limits

Do not enumerate every input. Summarize equivalent classes, preserve relevant boundaries, and use specific witnesses to demonstrate distinctions. If a method has unknown runtime targets, assume possible effects conservatively and separate known paths. Retain an explicit analysis boundary for unsupported library behavior. Record resource exhaustion as incomplete work, never as a weaker successful verification mode.

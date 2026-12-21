# Reference scenario — countA

This is a proposed synthetic fixture, not an existing application. It carries the original two-string example from initial discovery through auditing, change analysis and simplification. Its policy choices are illustrative. They do not define anyone's real business rules.

## Two milestones

**MVP exercise.** Call the pure method directly using synthetic strings and supported domain fixtures. Compare a change that skips the final character, minimize the differing name to A, preserve a valid account and investigate the unchanged test. For a newly introduced method, show observed behavior without a previous version. A fixture constraint alone does not establish application reachability.

**Later end-to-end exercise.** Establish the Spring and persistence assumptions below when application-level models and execution become available. Do not claim those guarantees during method-only exploration.

## Setup

A Java 21 Spring service built with Gradle takes two strings, scans each using an indexed loop and increments a signed 32-bit counter for every uppercase Latin A (U+0041). The method returns the sum. A controller passes a name and a string account number. A downstream service can divide a total by the result.

For the initial scenario, use independent example decisions that uppercase A counts, lowercase a does not, valid empty names contribute zero and invalid requests are rejected before reaching the service. Require evidence that request validation is active. The name is non-null with at most 100 UTF-16 code units. The account number is non-null and consists of one through ten ASCII digits. Preserve leading zeros.

## Step 1 — Intrinsic behavior

Without caller constraints, either argument may be null. The corresponding traversal can throw. The mathematical number of occurrences is nonnegative and at most the sum of the two lengths. If that sum fits a signed 32-bit integer then the count fits. Exceeding that sum bound does not itself demonstrate overflow. Enough actual matches, feasible input sizes and a path to the method would be needed.

Distinguish the mathematical count from Java wraparound. Model arithmetic risk without allocating enormous strings. Range, case sensitivity, traversal correctness and the absence of side effects are separate claims.

## Step 2 — Current context

| Property | Validated endpoint | Alternate import added later |
|---|---|---|
| Name | Non-null, length 0–100 | Must be established independently |
| Second argument | 1–10 digits | May be free text or null |
| Contribution of second argument | Exactly zero | Potentially nonzero or exceptional |
| Normal result | 0–100 | Recompute from actual constraints |
| Integer overflow | Excluded by the bound | Requires analysis |
| Safe to omit second traversal | Candidate after preserving effects | Cannot infer globally |

If the only caller is the validated endpoint, keep the intrinsic risks visible without demanding tests for imaginary callers. If a persistence path is added, verify actual database constraints and query behavior. A column name containing “number” is insufficient.

## Step 3 — Executable protection

| Synthetic input or action | Expected observation | Why it matters |
|---|---|---|
| Empty name and account 01 | 0 | Lower length boundary |
| Name a and account 1 | 0 | Case sensitivity |
| Name A and account 1 | 1 | Single positive example |
| Names ABB, BAB and BBA | 1 for each | First, middle and last positions |
| Names BAAB and ABA | 2 for each | Consecutive and separated matches |
| 100 uppercase A characters | 100 | Upper bound and repeated matches |
| 101 characters | Request rejected | Enforcement of the upper bound |
| Null name, missing account, empty account, alphabetic account or 11 digits | Request rejected for each invalid form | Enforcement of the input domain |
| Valid zero-count name used as a divisor | Business decision required if handling is unspecified | Producer and consumer contract mismatch |

These are candidate cases. Use parameterized or property-based tests and existing integration evidence to avoid duplication. For this fixture, appending one A to an accepted name shorter than 100 should increase the count by one. Varying only an accepted account number should leave the count unchanged. These relations complement independent examples.

Seed the inherited suite with a test that expects lowercase a to count, a weak assertion checking only that a response exists, a test repeating the production calculation and an integration test under an unrelated name. Distinguish disputed intent, weak observation and indirect coverage. Always get confirmation before changing the old expectation.

## Step 4 — Mutation and simplification

Mutate the loop to skip the final character, remove the increment or count lowercase a. Check which tests distinguish each change. Removing only the account traversal may be equivalent for the established endpoint. Do not generate an impossible alphabetic account request just to kill that mutant.

Before proposing removal, check argument evaluation, null checks, independent account validation, method consumers and externally visible contracts. Retain the HTTP rejection rule if required even when scoring no longer reads the account number. Review [cascading simplification](simplification.md).

## Step 5 — Incremental regressions

Run these as separate changes against a known baseline.

1. Change the loop bound. Reaudit the unchanged count tests and indirectly named integration suite. A one-character A is a distinguishing input.
2. Change only the account pattern to allow letters. The second traversal can now matter. Invalidate the simplification rationale and investigate the intended new score.
3. Add a scheduled importer passing a free-text description. An empty first argument and description A distinguish the old shortcut from counting both. Retain the prior HTTP guarantee.
4. Delete the sole case-sensitivity assertion. Reassess coverage even if production is untouched.
5. Introduce a database trigger that may normalize case. If the effect cannot be modeled, reopen affected persistence claims. Keep unrelated endpoint results separate.
6. Fail compilation with old class files present. Provide partial findings and withhold green.

For every change compare full and incremental results. Verify the justification, affected test set, invalidation and outstanding questions, not just the color.

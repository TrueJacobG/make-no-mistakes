# Verification model

A verdict belongs to a specific property, application snapshot, configuration and set of assumptions. “This method is safe” is too broad. “For validated requests reaching this endpoint, the count fits a signed 32-bit integer” is checkable.

## Records and relationships

1. A **scenario** identifies an entry point, input class, prior state, path conditions and observable outcomes. A scenario can remain unresolved.
2. A **contract** expresses an independently supported expectation, its scope, source, authority and revision. Separate confirmed decisions and inferred candidates.
3. An **obligation** asks whether the expectation holds for a relevant scenario and what executable protection it needs. One scenario can yield several obligations.
4. An **evidence record** links the claim to its supporting reasoning or observations. Several independent records may support one obligation. One parameterized test can protect many obligations.
5. A **finding** records a discrepancy, missing evidence, uncertainty, technical limitation or improvement. A decision can resolve several findings.

Track identity, revision and provenance separately. An assertion copied from production is evidence of agreement. Independent intent still needs support.

## Technical conclusions

| Conclusion | Meaning | Required explanation |
|---|---|---|
| Proven | Property follows under stated semantics and assumptions | Reasoning chain, model, bounds and inputs |
| Violated | A supported reachable case contradicts an established property | Witness or derivation and applicable expectation |
| Possible | The approximation admits a candidate | Missing feasibility evidence and next check |
| Unknown | Evidence or model is insufficient | Specific blocker, consequence and remaining useful facts |
| Unreachable | An established constraint excludes the path in the stated scope | Excluding facts and what would reopen it |

A bounded search that finds nothing establishes at most the searched bound. An interval crossing an overflow boundary is a candidate until feasibility is established. A concrete failing test demonstrates a failure in its environment. A test failure caused by missing infrastructure leaves the product claim unsettled.

## Presentation and gates

| Indicator | Rule |
|---|---|
| Green · verified | Required expectations established, relevant permanent tests pass and meaningfully protect them, applicable analysis complete within the declared supported scope and compilation matches |
| Yellow · unresolved | Missing contract, meaningful test, model, reachability information, current build or other material evidence |
| Red · violated | Confirmed contradiction or reachable regression, including loss of an established required guarantee |
| Acknowledged | Separate disposition on a finding. Keep its technical result, owner, rationale, boundary and invalidation triggers visible |

Acknowledge residual uncertainty intentionally. A policy may allow “pass with acknowledgments” while retaining the unresolved count. Do not silently convert a known defect into a verified claim. Track known defect acceptance separately. Missing current compilation precludes green even if someone accepts that risk.

A red finding takes precedence over yellow within its scope. Keep other unknowns visible. If a change cannot compile, display the build failure separately from the behavioral conclusion. Missing evidence alone cannot establish a business defect. Report advisories separately unless an established requirement is violated. See [change policy](incremental-analysis.md).

## Example of evidence composition

For an enforced quantity range 1 through 100 and multiplication by two, the result lies between 2 and 200. Retain the derivation and its dependency on enforcement. Require executable examples of valid boundaries and rejection outside them, with assertions on the relevant results. Do not invent a direct overflow test for an unreachable quantity. If another path bypasses validation, the derivation survives for the original path only.

For a payment API, verify request formation, documented responses, timeout handling, retries and local state. Whether a remote provider always honors the contract may remain unknown. A user can acknowledge that exact assumption. A provider version or contract change reopens it.

## Explaining a verdict

Show the claim, application and tool revisions, configuration, evidence type, path and relevant source locations. Include constraints in derivation order, any approximations and the dependencies that can invalidate the result. A precise explanation might trace a database age check of 0–120, a query restricting age to at least 18, multiplication by 100 and a final range of 1,800–12,000. State any assumptions about nulls, mapping and later mutation.

Keep machine-checkable proof artifacts distinct from analyzer summaries, solver outcomes, test observations and human judgments. A stored green label by itself is insufficient evidence.

## MVP observation versus verification

Keep execution status, observation, intent and action separate in [structured results](configuration.md). “No difference observed” is bounded by the generated cases and available channels. “Difference observed” can indicate a deliberate correction, a regression or an unresolved change. Nondeterminism or incomparable inputs may leave the observation inconclusive. An infrastructure failure records an execution gap.

A present version without a predecessor can still yield useful behavior examples. A previous implementation supplies a reference, never independent proof of intent. Q28 remains necessary for green and successful compilation alone is insufficient. A completed MVP exploration must not display the full-product verified status solely because every generated example passed.

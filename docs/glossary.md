# Glossary

## Program understanding

| Term | Meaning in MNM |
|---|---|
| Unit | A method, constructor, declaration or other analyzable subject |
| Entry point | A present route into application code, including requests, jobs, events and supported external callers |
| Intrinsic behavior | Behavior possible under a unit's own semantics before applying caller constraints |
| Contextual behavior | Behavior under the established constraints of a specific route into that unit |
| Reachability | Whether a path can be taken from an applicable entry point under stated conditions |
| Input domain | Possible values or combinations of values, including their relationships |
| Abstract interpretation | Reasoning over sets of states, with explicit loss of precision |
| Symbolic execution | Following paths with symbolic inputs and constraints |
| IR | Intermediate representation used to analyze operations independently of original syntax |
| Summary | Reusable account of conditions, results, errors, effects and limitations |
| Effect | Observable event beyond the returned value, such as a write or network request |
| Witness | Concrete input, state and path demonstrating a distinction or violation |
| Model | Explicit account of supported language, library or environmental semantics |
| Invariant | Property maintained at specified points, such as each loop iteration |
| Cardinality | Number of elements or rows, possibly expressed as bounds |

## Verification

| Term | Meaning in MNM |
|---|---|
| Scenario | Relevant combination of context, input category, prior state and outcome |
| Contract | Independently supported expectation with scope and provenance |
| Obligation | Claim requiring verification for an applicable scenario |
| Evidence | Derivation, proof artifact, test, observation or decision supporting a particular claim |
| Proof | Reasoning establishing a property under explicit assumptions. Identify whether independently machine-checkable. |
| Behavioral coverage | Relevant expectations meaningfully protected by executable evidence, with identified gaps and exclusions |
| Mutation | Deliberate implementation variation probing whether tests distinguish an outcome |
| Equivalent mutant | Variation with no observable difference in the established domain. Survival alone cannot demonstrate equivalence. |
| Finding | Durable record of a problem, uncertainty, gap or opportunity |
| Observation | What the code did for one input: a result, an exception or a change of state |
| Question loop | Observe, look up, ask, remember, protect and recheck. See [the loop](question-loop.md). |
| Undecided behavior | Something the code does that no decision or source settles |
| Decision | An answer from the user or a cited source about what should happen |
| Not checked | Behavior MNM could not run or observe, listed with the reason |
| Acknowledgment | Human acceptance of a specified residual uncertainty. The technical conclusion remains visible. |
| Regression | Newly introduced or expanded failure, or loss of an established required guarantee |
| Baseline | Identified prior snapshot and its evidence used for comparison |
| Invalidation | Reopening a conclusion because a supporting assumption or input changed |
| Fresh check | Reassess the specified scope without relying on previous technical conclusions |
| Light check | Incremental analysis seeded from changed units and expanded to affected behavior |
| Change health | Outcome for new and changed behavior relative to an identified baseline |
| Repository health | Overall known status with age, historical debt and incomplete areas |
| FF | Full Agentic Workflow Framework, an optional consumer |
| SCIP | Code intelligence interchange protocol proposed for compiler symbol information |
| SMT | Satisfiability modulo theories, a method for reasoning about logical constraints |

## Execution and evaluation

| Term | Meaning in MNM |
|---|---|
| Reach | Share of changed methods MNM can compare |
| Reference | Earlier executable behavior selected for comparison, potentially incorrect |
| Candidate | Snapshot being investigated, including applicable local edits |
| Expected behavior | Independent applicable rule or unresolved decision |
| Differential execution | Run equivalent cases against two versions and compare observable channels |
| Exploration | Exercise one version to discover outcomes and questions |
| Shrinking | Simplify an input while preserving the relevant observation |
| Novelty | A previously unseen meaningful class of outcome under a declared strategy |
| Comparison rule | Scoped policy for interpreting raw differences |
| Finding group | Related observations presented together under a likely cause |
| Human-facing noise | Adjudicated unnecessary escalations as a share of human-facing findings |
| Suppressed defect | A genuine issue filtered out before the relevant consumer could act |
| Holdout | A case kept unseen during design and tuning for later independent evaluation |

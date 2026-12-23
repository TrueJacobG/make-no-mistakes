# Differential execution

Use two independently built versions to find an input on which observable behavior differs. The reference describes what happened before. Only independent evidence can establish which outcome is correct.

## Select the pair

Resolve the actual integration target and merge base for branch work. Include relevant uncommitted candidate edits. For historical experiments pin the parent and bug-introducing revision instead. Attach revision identities, module, source set, method descriptor and content fingerprints to each run.

Match logical operations before comparing. For overloads use the full supported descriptor. For a method move, rename or signature change, retain mapping confidence. Require a demonstrated equivalent input mapping before comparing different shapes. When matching is uncertain, report the gap. A genuinely new method goes to [exploration](behavioral-exploration.md). A missing or unbuildable reference is a separate condition.

## On-demand reconstruction

No pre-edit capture is required. Resolve a valid cached reference or prepare a disposable copy of the exact selected revision. Never check out the reference over the user's files, stash changes or run both builds against mutable shared outputs. Capture candidate inputs consistently and detect edits made mid-run.

A reusable build must match the source snapshot, relevant Gradle configuration, resolved dependencies, toolchain, processor inputs, generated artifacts, compile options and effective execution environment. Include helper and serialization compatibility where they affect replay. Unknown or mismatched inputs invalidate reuse. Rebuilding the same commit with a different classpath may produce a different reference.

Publish reusable outputs only after successful matching compilation. Keep incomplete artifacts separate. Prefer immutable references and disposable per-run state. A fresh audit can reuse authenticated matching inputs while discarding prior technical verdicts. If build identity itself is questioned, reconstruct it.

## Execute and interpret

- Generate one logical case with an explicit seed, construction recipe, initial state and comparison rules. Construct independent copies in each environment. Verify equivalent starting conditions, including aliases and order where relevant.
- Separate a constructor or fixture failure from a method throwing. A changed constructor can be an observation about that constructor. It cannot be counted as a return from a method that never ran.
- Compare [observable channels](../comparison.md). Repeat suspicious differences under controlled conditions. Record nondeterminism, timeouts, missing classpath entries and instrumentation failures separately.
- Shrink a stable difference, link affected tests and retrieve independent task evidence. Never discard an unexplained difference solely because all tests pass.

| Result | Interpretation |
|---|---|
| Difference observed | Show the input, both observations and impacted channel. Intent remains open. |
| No difference observed | State the actual executed domain and sample count. Unexplored behavior remains unknown. |
| Inconclusive | Explain unstable outcomes, incompatible inputs, unsupported comparison or interrupted work. |
| Execution failed or unavailable | Report the failing stage and remaining useful source evidence. Do not invent a behavioral result. |

## Worked threshold

For a change from ≥ 100 to > 100, 99 and 101 agree. At 100 the old discount is 10 and the new discount is 0. If the task explicitly excludes 100, the change can be intentional. If the confirmed policy still includes 100, it is a regression. If sources disagree, ask. If the old version itself contained the defect, preserving it would be incorrect.

A comparison against only the last invocation can hide cumulative drift. Keep the chosen integration reference stable until an explicit new comparison is requested or the target changes.

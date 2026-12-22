# Offline 0A calculation

[Q67](../../docs/decisions/index.md) replaced the 0A study. This calculator is kept with its protocol.

Use the [calculator](../../examples/score_0a.rs) only after blinded adjudication. It computes the two numerical thresholds in the [frozen protocol](protocol.md) from reviewer decisions. It cannot verify the historical evidence, independence, branch ancestry, deployment identity or experimental controls. The historical study remains blocked as described in [study readiness](README.md#historical-study-readiness).

Keep adjudication inputs outside this repository and out of agent workspaces. Run from the MNM root with an already restored Cargo cache.

```sh
cargo test --locked --offline --example score_0a
cargo run --quiet --locked --offline --example score_0a < "$ADJUDICATED_JSON"
```

The first command exercises synthetic cases only. The second reads at most 1 MB from standard input. It emits aggregate counts or a fixed diagnostic. It never echoes case descriptions or identifiers.

## Input contract

Supply one JSON object. Set `protocol` to `0A v1`, `model_revision` to the recorded immutable deployment identifier and `adjudication_locked` to true only after all evidence, independent judgments and nonnumeric prerequisites have been checked. The calculator checks for a nonempty identifier. Keep the actual deployment settings, sampling record, other strategy results, costs and evidence with the private study record.

`cases` must hold 20 matched records. Each needs these fields.

| Field | Meaning |
|---|---|
| `repository`, `commit` | Owner and project from the [pins](snapshots.json) and the unique lowercase 40-character ID of the evaluated change. Never use the later fix as the defect introduction. |
| `kind` | Ten `defect` records with at most five per repository, five `intended` and five `refactor` controls drawn from contributing projects. |
| `eligibility_confirmed` | Boolean true once independent screening is complete. |
| `completed` | Object with boolean true for each key `A`, `B`, `C`, `D`. Do not mark a blocked workflow completed. |
| `combined_seed` | Number 42. Submit only the combined strategy for scoring. |
| `escalations` | Array of human-facing judgments, one per escalation, including repeated interruptions. Use an empty array when none occurred. |

Each defect also requires `severity` of `high` or `critical` and booleans `c_detected`, `d_detected`, `stable_matching_witness` and `suppressed`. The latter means a genuine defect lost before the final D diagnosis. Only a C miss paired with a D detection and stable matching witness adds credit. The calculator retains C-only detections and suppressed defects separately.

Use `useful`, `noise`, `duplicate`, `requested_change_misreported` or `disputed` as escalation labels. Duplicates and misreported requested changes count toward noise. The minimum treats disputed groups as useful and the maximum treats them as noisy. Both counts use the same pooled denominator.

## Reading the result

Exit 0 means the calculator reached `thresholds_met` or `thresholds_missed`. Read the JSON to distinguish them. Integer comparisons make exactly one noisy escalation in five acceptable. A zero denominator, a dispute that can change the decision, missing evidence or an invalid input produces `inconclusive` and exit 2. Never treat a synthetic result as a historical conclusion.

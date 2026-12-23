# Proposed CLI and configuration

See [commands and reports](commands.md) for the actual commands and their limitations. The pilot supports `mnm check [repo] [--base REF]` as a conservative scan of supported methods. The broader interface and precise incremental behavior below remain proposed.

## Checks

| Proposed invocation | Meaning |
|---|---|
| `mnm check --full` | Repository-wide analysis and audit |
| `mnm check` | Normal incremental check starting from whole changed files |
| `mnm check --base release` | Compare with the merge base of the selected target |
| `mnm check --light` | Incremental check starting from changed declarations |
| `mnm check --fresh` | Recompute selected conclusions without trusting prior verification |
| `mnm check --full --fresh` | Reassess the entire codebase and every test from underlying evidence |
| `mnm check --format json` | Equivalent evidence for an agent or automation |

Full and light describe incompatible starting scopes. Reject contradictory requests explicitly. Freshness can accompany either incremental granularity or full scope. A separate audit shortcut, if introduced, must preserve integrated code and test analysis. There is no reduced verification intensity.

## Candidate investigation commands

| Query | Intended result |
|---|---|
| `mnm explain <symbol-or-id>` | Derivation, dependencies, assumptions, related tests and next investigation |
| `mnm inputs <symbol>` | Intrinsic domain and reachable constraints per caller |
| `mnm callers <symbol>` | Paths to entry points including uncertain edges |
| `mnm impact --base <target>` | Affected producers, consumers, tests and invalidated decisions |
| `mnm compare --base <target>` | Added, removed, preserved and unresolved behavior |
| `mnm scenarios` | Behavioral scenarios and executable coverage |
| `mnm findings` | Persistent backlog filterable by priority, domain and disposition |
| `mnm questions` | Every open question and everything not checked. Accepts answers. See the [record format](question-records.md). |
| `mnm acknowledge <id> --reason <text>` | Record an explicit bounded user decision about residual uncertainty |
| `mnm simplify` / `mnm simplify --cascade` | Local or cascading proposal with preservation evidence |

Reporting and analysis commands should leave application source and expectations untouched. Acknowledgment is an explicit knowledge mutation. Proposals to update contracts, tests or implementation use separate authorization.

## Configuration concerns

| Area | Intended choices and limits |
|---|---|
| Comparison | Target discovery and explicit override. No assumption that every branch targets main. |
| Discovery | Gradle modules, custom source sets, test tasks, profiles and generated sources. Surface exclusions. |
| Storage | Repository, local or external knowledge by record kind. Retain executable tests in the application suite. |
| Models | Language, framework, dependency and database semantics matched to the project. Expose unsupported versions. |
| Execution | Authorized build and test environments, isolation, available resources and offline behavior. Interruptions become incomplete analysis. |
| Reporting | Human or structured output, priority grouping, historical debt and acknowledgment visibility. |
| Policy | Strictness for older findings and acknowledged uncertainty. Never treat missing proof as demonstrated correctness. |

Proposed precedence is explicit invocation over project preferences over documented defaults, subject to applicable permissions. Report the effective settings with sensitive values removed. No setting may bypass expectation approval or silently suppress an affected test audit.

## Agent report contract

Include a schema revision, run identity, target and actual snapshot, full or incremental scope, granularity, freshness, compilation status, tool and model versions, included and excluded units, and completeness. Give change health and repository health separately. A first scan may lack a comparison.

For each finding expose stable ID, category, priority, technical conclusion, disposition, old and new reachability, witness if available, expected versus actual effects, source references, evidence kinds, supporting tests, invalidation triggers, assumptions, missing work and proposed next action. Identify any required human decision. Preserve all findings even when the display is filtered.

Illustrative summary for a threshold edit:

| Field | Example |
|---|---|
| Comparison | Feature against release merge base, including local edits |
| Change health | Red, one newly violated rule |
| Repository health | Older unresolved and acknowledged findings remain visible |
| Distinguishing input | Amount exactly 100 |
| Expected and observed | Discount 10 required, 0 returned |
| Tests | Existing 50 and 150 pass, exact boundary absent |
| Next action | Restore the confirmed rule and add boundary protection within scope |

Define exit codes, schema compatibility, script behavior on partial results and supported configuration keys before promising a stable interface. Automation must distinguish a clean result, a policy exception, a violation and an incomplete or failed run.

## First experiment output

The first consumer is an agent. Structured evidence started with the pilot, even before a stable command interface exists. The proposed fields below are a semantic contract. Serialization, exact names and exit values remain open.

| Record | Required distinctions |
|---|---|
| Run | Study, case, workflow, schema revision, target and actual snapshots, toolchain, supported scope, prerequisites and omissions |
| Execution | Logical case, side, build identity, constructor and fixture, seed, strategy, attempt, stage, isolation outcome and failure category |
| Observation | Typed return or thrown type, supporting exception message if safe, argument and receiver changes, unavailable channels |
| Comparison | Both observations or candidate only, raw and normalized differences, applicable rule and version, repeat stability |
| Finding | Group ID, proposed cause, witness links, minimized case, affected tests, prior decisions, confidence and intent status |
| Exploration | Deterministic work accounted for, adaptive feedback, novelty window, stopping reason, pending cases and exclusions |
| Review | Disposition, action needed, human escalation, suppression rationale and required approval |

Keep adjudication labels and future fixes outside agent-visible records until evaluation closes. Human summaries and machine output must agree. Avoid embedding large object dumps or private payloads. Support retrieving individual witnesses by stable ID.

## Additional proposed commands

| Invocation | Role |
|---|---|
| `mnm doctor` | Extend the existing Docker image check to external prerequisites, project compatibility and available isolation |
| `mnm explore <symbol>` | Inspect candidate behavior even when there is no predecessor |
| `mnm reproduce <finding-id>` | Replay a stored case against identified artifacts |
| `mnm reproduce --regressions` | Revisit approved historical examples |

These are design examples. No speed presets, fixed latency targets or requirement to capture a pre-edit build. The optional [FF hook](ff-integration.md) defaults to a normal incremental check.

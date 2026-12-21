# Make No Mistakes (MNM)

MNM is a proposed open-source CLI for finding gaps between what an application can do, what people expect it to do and what its tests actually verify. The first target is Java 21+ with Gradle, including methods in Spring projects. MNM's own implementation will be a Rust core with a thin Java helper that runs application methods.

**Runnable 0A pilot.** Run `mnm check` in a supported Java repository to discover methods, choose a reference and compare sampled behavior. The larger product remains a specification. See the [pilot results](benchmarks/0a/README.md) and [historical study protocol](benchmarks/0a/protocol.md).

## Automatic check

With the binary on PATH and Docker running, run `mnm check` inside a reviewed, dependency-free single-module Gradle Java library, or `mnm check path/to/repo` from elsewhere. Use `mnm check --base release` or `mnm check path/to/repo --base release` for a specific integration target. No Git checkout or repository build script is run by MNM.

Try the prepared Java-era [ByteUnits](https://github.com/JakeWharton/byteunits) checkout from the MNM root.

```sh
mnm check benchmarks/0a/check-byteunits
```

- Reference selection uses the merge base with an explicit target, otherwise the local origin/HEAD when it has a distinct merge base. With no distinct branch base, local Java changes compare against HEAD. A clean checkout compares the last commit with its first parent. Without a parent, only the candidate is explored. Inspect `selection` and `reference` and override guesses for release branches. No fetch is performed.
- The candidate includes current tracked and non-ignored untracked Java files, including edits and deletions. The final working copy wins over staged content. Symlinked Java sources are refused. Build script changes are outside the comparison. A committed HEAD and a standard root Java layout are required.
- To catch effects through unchanged callers in small projects, the pilot checks **all eligible methods**. Each side compiles in Docker for discovery and again for execution. Reflection inventories declared methods, including overloads. Public static methods of public classes can take one to four parameters mixing `int`, `long`, `boolean`, `String` and enums. Supported results include non-void primitives, strings and enums. Unsupported signatures, unmatched methods and failing sides are reported separately. Only run this on reviewed, pure public examples. Qualifying signatures cannot establish purity. JVMs share writable scratch within one side. Reports may contain numeric examples and source names.
- Look at `methods`, `changed`, `partial`, `failed`, `candidate_only`, `reference_only` and both unsupported lists. Each matched method reports the number of differing inputs and smallest observed witness. General string outputs are redacted. Test links are source hints. No project tests run. A partial result can exit 0. No sampled difference does not prove equivalence. Inconclusive or failed checks exit 2.
- Read `changed_tests` and [`test_signals`](docs/test-auditing.md#current-pilot) even when production behavior looks unchanged. The pilot scans every root Java test source, including untouched files. It flags lost assertion calls, fewer test markers, `@Disabled` and `@Ignore` markers, missing recognized assertions and deleted files. These hints do not change the behavior verdict or exit code. Review changed expectations manually, even when counts match.
- Combined probes use numeric hints from changed production lines, signed edges, seeded numbers, both booleans, enum constants, null references and synthetic strings including empty, Unicode, whitespace and selected lengths. Small products run exhaustively. Larger products use up to 400 cases per method and set `truncated`. See [typed sampling](docs/input-generation.md). This is a conservative method sweep, not the planned precise impact graph or test audit.

## Try it

Run from the MNM root with modern stable Rust (edition 2024), Git and a local Linux Docker engine with access to this directory. The container supplies Java 21 and Gradle. On a fresh machine provision the image and the public sample once. Skip the clone if already present.

```sh
docker pull mirror.gcr.io/library/gradle:8.14.3-jdk21
git clone https://github.com/JakeWharton/byteunits.git benchmarks/0a/byteunits
git clone --revision=20c623a91051a3ea0e75c218dc6aa44233b3d246 https://github.com/JakeWharton/byteunits.git benchmarks/0a/check-byteunits
cargo build --locked --release
./target/release/mnm check benchmarks/0a/check-byteunits
```

With those prerequisites in place, run the prepared demo.

```sh
./target/release/mnm demo benchmarks/0a/byteunits changed
```

Look for input 1024, which changes from “1 KiB” to “1,024 B” in an intentionally altered copy. The clone stays untouched. For a real comparison of two unmodified commits, run the control.

```sh
./target/release/mnm compare benchmarks/0a/byteunits 20c623a^ 20c623a com.jakewharton.byteunits.BinaryByteUnit format long
```

### Pilot CLI

- `mnm compare REPO BEFORE AFTER CLASS METHOD int|long [STRATEGY]` reads local committed revisions. Supply the actual target pair and fully qualified class. No checkout or branch mutation.
- `mnm demo REPO [STRATEGY]` uses the pinned Java-era ByteUnits commit and injects one boundary change in memory.
- `mnm plan 47329` previews combined probes around numeric constants without Docker. `mnm doctor` checks local image availability only.
- Strategies are `random`, `boundary`, `changed` and default `combined`. JSON goes to stdout. Exit 0 means the comparison ran, including when a difference was found. Exit 2 means inconclusive or invalid invocation.
- Only use public or explicitly approved synthetic source in trusted local clones. The pilot supports small dependency-free single-module Gradle source trees with standard Java layout, and the supported signatures described above. Manual `compare` and `demo` retain the single int or long interface. It builds with a generated offline Java plugin configuration. It does not execute the project's own Gradle logic, resolve dependencies, run project tests or prove correctness. Run the [pilot checks](benchmarks/0a/README.md) before relying on a new environment.

## A change that passes every test

A discount used to apply at 100. A change moves the comparison from ≥ 100 to > 100. Tests for 50 and 150 still pass. Both branches execute. Only 100 distinguishes the two rules.

MNM should identify 100, find callers that can supply it, audit the unchanged tests and retrieve the basis for the old rule. If the confirmed contract includes 100, report a regression. If no independent evidence settles the threshold, ask one focused question. Never silently rewrite the expected value to match the change.

## Start here

| Reader or task | Reading path |
|---|---|
| New contributor | [Vision](docs/vision.md) → [Requirements](docs/product-requirements.md) → [Worked example](docs/reference-scenario.md) |
| Agent taking over | [Agent instructions](AGENTS.md) → [Decision register Q1–Q60](docs/decisions/index.md) → [Roadmap](docs/roadmap.md) |
| Designing the engine | [Architecture](docs/architecture.md) · [Behavior analysis](docs/behavioral-analysis.md) · [Spring and persistence](docs/application-models.md) |
| Determining whether to trust a change | [Verification](docs/verification-model.md) · [Test auditing](docs/test-auditing.md) · [Incremental analysis](docs/incremental-analysis.md) |
| Working through findings | [Agent workflow](docs/agent-integration.md) · [Simplification](docs/simplification.md) · [Persistent knowledge](docs/knowledge-and-persistence.md) |
| Evaluating the proposal | [CLI and configuration](docs/configuration.md) · [Technical research](docs/technical-research.md) · [Validation experiments](docs/experiments.md) |
| Checking terminology or coverage | [Glossary](docs/glossary.md) · [Acceptance matrix](docs/acceptance.md) |

## First usable version

An agent changing a Gradle project should be able to ask three questions in one check. Which inputs distinguish the old code from the new? What happens at the boundaries of a brand-new method? Did a test lose protection? A difference needs interpretation. A finite run without differences cannot certify equivalence.

Start with [MVP architecture](docs/mvp-architecture.md). Follow [differential execution](docs/differential-execution.md) or [new behavior exploration](docs/behavioral-exploration.md) through [input generation](docs/input-generation.md), [comparison and grouping](docs/comparison.md), [shrinking](docs/shrinking.md) and [execution isolation](docs/execution-isolation.md). The optional [FF integration](docs/ff-integration.md) belongs to Full Framework.

## Requirements for planned execution

Reading this specification requires no tools. The following prerequisites describe the intended experiments and product. There is no validated installation matrix yet.

| External prerequisite | When needed |
|---|---|
| Git and access to relevant history | Resolve the target and reconstruct previous behavior on demand |
| Project-compatible JDK, targeting Java 21+ | Compile the project and run the thin Java helper. Supply the JDK externally. |
| Gradle through the project's wrapper and available build dependencies | Build compatible isolated snapshots and run project tests. Gradle only. |
| An approved isolation environment | Run untrusted builds, fixtures, tests and methods. Docker or a compatible runtime is a candidate. Provider selection is open. |
| PIT, JaCoCo and controlled agent access | Relevant comparison workflows in the benchmarks. No model account is required for deterministic MNM analysis. |
| Rust toolchain | Future contributors building the core from source |

Do not vendor a JDK or prebuilt application binaries. Document exact supported versions and any additional dependencies here when validated. A proposed `mnm doctor` would diagnose missing prerequisites before execution.

## Next milestone

Use the [frozen 0A protocol](benchmarks/0a/protocol.md) and [benchmark methodology](docs/benchmark-methodology.md) for historical sampling. Evaluate [0A regressions](docs/experiment-0a.md), [0B new behavior](docs/experiment-0b.md) and [0C test trust](docs/experiment-0c.md) independently. No scored gate has been established. The [roadmap](docs/roadmap.md) separates this work from later static verification.

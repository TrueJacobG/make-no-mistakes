# 0A pilot · ByteUnits

**Smoke test only. Historical gate unassessed.** The [frozen study protocol](protocol.md) excludes this exposed project. The upstream test already contains an assertion for 1024. This case demonstrates how probes work, not an extra defect caught over a baseline agent.

## Historical study readiness

The [sampling snapshots](snapshots.json) record all three default branch tips in one GitHub GraphQL request before any candidate search. Preserve these tips even after branches move. A second check inspected each pinned root tree for Gradle and Maven markers. Spring Data Commons has Maven markers only at its tip. Check build eligibility at each historical revision before excluding any case. A build file alone cannot qualify a case.

**Sampling is blocked.** This session cannot pin an immutable GPT-6 deployment revision and identical settings across independent offline sessions. The [frozen protocol](protocol.md) requires that identity before sampling. No historical subjects have been screened, accepted, rejected or scored. The gate remains inconclusive. The counts in the snapshot describe the initial state.

To resume, record the deployment identity and settings separately from these immutable pins. Verify isolated A–D runners and PIT and JaCoCo availability. Use complete first-parent histories rooted at the recorded IDs. Keep rejection reasons and later fix evidence in a separate adjudication workspace, outside evaluated checkouts. Never place the answer key in this public repository.

## Latest automatic control

With MNM at `b07642f`, run `mnm check benchmarks/0a/check-byteunits` from the repository root after the [pilot setup](../../README.md#pilot-setup-and-demo). The [recorded result](constructor-control.json) compares six formatter overloads on the same Java revision and its parent. There were no observed differences or execution failures. The source scan flagged none of the three test files. The check remains partial because it samples large input sets and skips unsupported signatures.

The [earlier typed control](typed-control.json) included three compiler-generated enum `valueOf(String)` methods. Those account for the entire change from nine comparisons to six. ByteUnits does not exercise the new record support. The separate `java_record_with_compact_constructor` integration test covers that case.

## Reproduce

Follow the [root setup](../../README.md). Use a full clone of [JakeWharton/byteunits](https://github.com/JakeWharton/byteunits). Current upstream is Kotlin. The demo reads Java revision 20c623a91051a3ea0e75c218dc6aa44233b3d246 and substitutes a strict greater-than for the inclusive 1024 threshold in BinaryByteUnit in memory. The original source and tests remain intact. The control compares its actual parent fe4e93d54c0d2f337ab7a3fded0fbd74d09797af to that Java revision, which removes package documentation.

Run from the root after provisioning the clone and image.

```sh
cargo test --locked
MNM_PRIVATE_SENTINEL=synthetic cargo test --locked -- --ignored --test-threads=1
./target/release/mnm demo benchmarks/0a/byteunits changed
./target/release/mnm demo benchmarks/0a/byteunits boundary
./target/release/mnm demo benchmarks/0a/byteunits random
./target/release/mnm demo benchmarks/0a/byteunits combined
./target/release/mnm compare benchmarks/0a/byteunits 20c623a^ 20c623a com.jakewharton.byteunits.BinaryByteUnit format long
```

## Local observations

| Run | Distinct inputs | Differences | Elapsed ms |
|---|---:|---:|---:|
| [Changed lines](demo-changed.json) | 6 | 1 | 13860 |
| [Generic boundaries](demo-boundary.json) | 7 | 0 | 14177 |
| [Random](demo-random.json) | 64 | 0 | 14031 |
| [Combined](demo-combined.json) | 75 | 1 | 13687 |
| [Real revision control](control.json) | 74 | 0 | 13896 |

The two positive runs found 1024. Reference “1 KiB” became “1,024 B”. The observed input sets differ in size. These durations and detection counts describe individual runs and cannot rank strategies generally. The unchanged BinaryByteUnitTest.java is linked heuristically. It was inspected, not run. No PIT, JaCoCo or blinded agent comparison was performed.

## Automatic discovery

The [automatic control](automatic-control.json) runs the installed `mnm check` inside the clean pinned checkout from the root README. The [local change](automatic-local-edit.json) runs the identical command inside a separate disposable clone with only the inclusive 1024 comparison changed to strict. Neither run specifies a method, input type or comparison revision. Both are unscored. The integration suite also introduces a new untracked class with int and long overloads in a disposable copy.

## Boundaries

- The CLI reads committed Java sources with Git, limits source size to 8 MB, stages disposable snapshots and compiles each module with `javac`. No upstream wrapper or application environment is evaluated, and without `check --fetch` no build script or plugin either. Nonstandard source sets, dependencies and generated sources can invalidate comparison.
- A Docker container runs each side, without network, with a read-only root and snapshot, disposable temporary storage, a non-root user, dropped capabilities, cleared proxy variables, bounded memory, CPU, process count and 90-second command timeout. The opt-in `check --fetch` is outside this boundary: it first runs the project's build scripts in another container with network access. The helper limits result length and Rust bounds captured output. The canary tests the synthetic environment marker, HTTPS proxy, non-loopback interfaces and snapshot writability. It does not certify malicious-code resistance. Use only approved public or synthetic inputs and a trusted local Docker engine and image.
- Within each side two JVMs traverse inputs in opposite orders. Disagreement blocks the comparison. A shared class within one traversal can still carry state, and JVMs within one side share the same container UID (separate `/tmp/work` and `/tmp/harness` directories prevent accidental interference, not adversarial same-UID tampering). Use deterministic pure methods. Strings are redacted in general comparisons. The pinned demo exposes its public formatting results.
- Decimal hints come from positionally changed lines across production sources. They can include unrelated literals and miss Java syntax. Probe generation adds adjacent values, generic signed edges and/or 64 deterministic values from seed 42. A zero-sized plan or over 400 inputs is inconclusive.
- Exact typed return, `void` (instance methods), `new` (constructors), and thrown class comparisons, plus per-field structural 128-bit truncated SHA-256 digests of receiver state after constructor and instance-method calls (including instance-method exceptions). Only field names, never raw values or digests, appear in reports. Unreadable state or schema changes do not cover a change. Zero-argument instance methods run once with an empty input tuple. Instance methods use a fresh receiver per call (preferring the simplest supported public 0–4 parameter constructor; parameterized constructor throws skip both-sided throws and include `constructor_input` on witnesses/samples) and share the 128-method per-side budget with statics and 1–4 parameter constructors, plus soft 60-second and 1.8 MB caps that defer remaining non-static targets to `not_run`. The smallest sampled difference by absolute magnitude is not a shrunk proof. The manual compare route takes explicit Git revisions and remains static-only. The automatic route matches binary owner, method (or `<init>`) and input type, including working files. No rename inference, adaptive exploration, causal grouping, mutation scoring, assertion semantics or complete test mapping yet.

## Next step

Before scoring, pin the model and repository snapshots, qualify actual project builds and matched baseline workflows, separate later evidence and log all rejected candidates. If those prerequisites cannot be established, leave the result inconclusive. The [study](../../docs/experiment-0a.md) remains distinct from this smoke test.

## Typed method pilot

The [typed control](typed-control.json) uses the same clean Java-era checkout. It compares nine public methods, including formatter overloads and the compiler-provided enum lookup operations. The older automatic reports above describe the previous numeric-only release.

The [typed local edit](typed-local-edit.json) uses a separate copy of the same checkout. To reproduce it, insert the following line at the beginning of BinaryByteUnit's two-argument format method in a disposable copy, then run `mnm check` there.

```java
if (bytes == 1024 && "#,##0.#".equals(pattern)) return "synthetic regression";
```

Only the two-argument BinaryByteUnit formatter differed. The witness contains both 1024 and the pattern. String results are redacted. This synthetic change is a demonstration of mixed inputs. It cannot be counted as a real missed defect. The typed control and edited runs are partial because some signatures are unsupported and larger products are sampled.

## Standalone source audit

Run `mnm audit benchmarks/0a/check-byteunits` on the clean pinned checkout. The [source inventory](test-audit.json) contains 15 methods across three test files. All 15 expectations remain unverified. No project build, project tests or network access are required for this scan.

## Test-only control

The [test-only report](test-only-edit.json) uses another disposable copy of the clean pinned Java checkout. In BinaryByteUnitTest.java, prefix the first `@Test` with `@org.junit.Ignore` and comment out the first `assertEquals` call. Leave production sources untouched and run `mnm check`.

The expected result is unchanged sampled production behavior, one changed test path, and both `assertion_count_dropped` and `disable_marker_added` on that path. The integration test checks that MNM leaves the edited source intact. No project tests run. This synthetic control is separate from the historical study and does not establish assertion correctness.

## Executable test control

Run `mnm audit --junit4` in a disposable copy of the clean pinned checkout after replacing the single `count >= 1024d` with `count > 1024d` in BinaryByteUnit.java. The [JUnit report](junit4-edit.json) records 15 tests executed against each revision, zero failures on the reference and two failures after the synthetic edit. The tests were unchanged. This demonstrates that the existing suite already catches this change. The image provides JUnit 4.13.2 while the upstream build requests 4.13.1. This isolated subset cannot substitute for workflow A in the historical protocol.

The separate `original_assertion_catches_regression_hidden_by_weaker_test` fixture starts with a method returning 10, changes the result to 9 and replaces exact equality with positivity in its temporary checkout. The original test fails only against the new implementation. The edited test passes against both implementations. This is a review signal. Intent still needs independent evidence.

## Scoring

The [offline calculation guide](scoring.md) describes the input contract and synthetic threshold checks. No historical cases have been scored.

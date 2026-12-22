# Test audit controls

These public development examples are separate from the historical gate. Provision the [JUnit Platform jar](../../docs/test-auditing.md#junit-platform-setup) and the image in the root README first.

- The [Jupiter run](jupiter.json) uses the [JUnit team's Gradle starter](https://github.com/junit-team/junit-examples/tree/7e5d4d8701f38e34bb5e870125b4bbf7431ac1e8/junit5-jupiter-starter-gradle). Copy that revision's `src` and `build.gradle` into an empty Git project, commit once and run `mnm audit --junit5` there. The recorded candidate ID belongs to this disposable project. One ordinary test and four parameter rows ran. There was no parent.
- The [Vintage run](vintage.json) uses the pinned [ByteUnits library](https://github.com/JakeWharton/byteunits/tree/20c623a91051a3ea0e75c218dc6aa44233b3d246). Run `mnm audit --junit5 benchmarks/0a/check-byteunits`. Both versions ran 15 tests without failures. The library uses JUnit 4. Vintage runs these tests through the JUnit Platform.

These controls check discovery and execution. Passing suites do not independently establish intended behavior.

## Assertion and mutation controls

- Run `mnm audit --junit5 --mutate 1` in the same disposable Gradle starter. The [Jupiter report](jupiter-mutation.json) traces a single invocation at one assertion and four at the other. Replacing addition with subtraction produces assertion errors at both sites.
- Run `mnm audit --junit4 --mutate 3 benchmarks/0a/check-byteunits`. The [ByteUnits report](byteunits-mutation.json) traces 153 assertion statements and samples three operators. Changing the inclusive 1024 comparison at BinaryByteUnit.java line 309 to a strict comparison produces additional assertion errors at IDs 32 and 40. Two other mutations cause test failures without an observed assertion error. Inspect those as suite failures only.
- The synthetic `mutation_and_assertion_evidence_are_distinct` integration test combines a killed boundary mutation, a survivor in an unused method and a conditional assertion that never runs. The original files remain unchanged.

These outcomes are development evidence. No historical cases or user-confirmed expectations were scored.

# Test audit controls

These public development examples are separate from the historical gate. Provision the [JUnit Platform jar](../../docs/test-auditing.md#junit-platform-setup) and the image in the root README first.

- The [Jupiter run](jupiter.json) uses the [JUnit team's Gradle starter](https://github.com/junit-team/junit-examples/tree/7e5d4d8701f38e34bb5e870125b4bbf7431ac1e8/junit5-jupiter-starter-gradle). Copy that revision's `src` and `build.gradle` into an empty Git project, commit once and run `mnm audit --junit5` there. The recorded candidate ID belongs to this disposable project. One ordinary test and four parameter rows ran. There was no parent.
- The [Vintage run](vintage.json) uses the pinned [ByteUnits library](https://github.com/JakeWharton/byteunits/tree/20c623a91051a3ea0e75c218dc6aa44233b3d246). Run `mnm audit --junit5 benchmarks/0a/check-byteunits`. Both versions ran 15 tests without failures. The library uses JUnit 4. Vintage runs these tests through the JUnit Platform.

These controls check discovery and execution. Passing suites do not independently establish intended behavior.

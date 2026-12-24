# Code map

Where things are in the pilot and what to watch when changing them. [Commands and reports](commands.md) describes what each command does for a user.

## How a check runs

```mermaid
flowchart TD
    A[main.rs reads the command] --> B[check.rs picks the two revisions]
    B --> C[snapshot.rs reads Java sources from Git and the working copy]
    C --> D[Docker: Build.java compiles, Probe.java lists methods, Outline.java hashes changed ones]
    D --> E[check.rs chooses targets, cases.rs plans inputs]
    E --> F[Docker: Probe.java runs each target twice, in opposite orders]
    F --> G[sandbox.rs parses and rejects unstable results]
    G --> H[check.rs compares and prints JSON]
    C --> I[test_signals.rs and test_methods.rs scan the tests]
    I --> H
```

Each side is compiled and run in its own containers. Rust plans, compares and decides. Java only builds values, calls methods and reports what happened (Q34).

## Files

| File | Responsibility |
|---|---|
| `src/main.rs` | Commands, help, exit codes, and the older `compare` and `demo` route |
| `src/check.rs` | Revision choice, listing, the 128 slots per side, running a batch of targets, comparison, report |
| `src/explore.rs` | `mnm explore`: every method of one version, batch by batch, saved under `.mnm/.local/` |
| `src/questions.rs` | `mnm questions`: groups the saved observations into questions |
| `src/scenario.rs` | Runs the earlier calls a decision names, then the call it is about |
| `src/scenario/generate.rs` | Makes scenarios up, runs them and groups what only they reach into questions |
| `src/questions/branch.rs` | `--changes`: runs both versions on the same inputs and asks about what differs |
| `src/decisions.rs` | Checks answers, saves them under `.mnm/decisions/`, says which questions they settle and checks them against what the code did |
| `src/snapshot.rs` | Reading sources and running Git safely |
| `src/inputs.rs` | Numbers taken from changed lines |
| `src/cases.rs` | Values per type and combinations, up to 400 per method |
| `src/sandbox.rs` | Docker arguments, the script inside the container, parsing results |
| `src/outline.rs` | Which methods and declarations changed, and which changes stayed unverified |
| `src/fetch.rs` | `--fetch`, the only step with network access |
| `src/test_signals.rs`, `src/test_methods.rs` | Test scan without running anything |
| `src/protect.rs` | `--protection`: runs the test a decision names, then requires it to fail on changed copies |
| `src/junit.rs`, `src/experiment.rs` | Running test suites, tracing assertions, small mutations |
| `src/review.rs` | `mnm review`: assertion and document locations, checks on an agent's answers |
| `java/Probe.java` | Listing and calling methods, digests of object state |
| `java/Build.java`, `java/Outline.java` | Compiling modules, hashing parsed members |
| `java/PlatformRun.java`, `java/TestRun.java`, `java/Trace.java` | JUnit 5, JUnit 4 and assertion counting |
| `java/Fetch.gradle` | Lists the libraries a build resolves |
| `tests/pilot.rs` | End-to-end tests. `committed_project` makes a small Gradle repository from strings. |
| `examples/score_0a.rs` | Calculator for the replaced 0A study |
| `examples/reach.rs` | Runs the reach count and adds up `changed_members` |

## Things that surprise people

- Rust and Java talk through plain lines of text. `list` in `check.rs` reads what `inventory` in `Probe.java` prints. Change both together, and keep rejecting anything unexpected.
- `why` lines explain skipped members, for classes in changed files, or for every class under `mnm explore`. A new reason goes in `reasons` in `Probe.java`, `REASONS` in `check.rs` and the table in [commands](commands.md#changed-members). The signature must match what `Outline.java` writes for the same member.
- A project's code can print or write anything. Treat every line from the container as untrusted.
- A failure must never look like “no difference”. When adding a case that cannot be compared, make sure `behavior` in `check.rs` reports it as `inconclusive` or lists it.
- Temporary folders are created in the current directory, because Docker has to mount them. They are ignored by Git.
- The Java files are built into the binary with `include_str!`. Rebuild after editing them.
- `explore` trusts its own saved batches only. It refuses files Git tracks, because a committed one could fake an observation.
- Decisions are the opposite: they are meant to be committed, and they say what somebody wants, never what MNM observed.
- A question ID ending in `:2` can move to other behavior when the code changes. So a decision settles a question only if one of its expected inputs belongs to it.
- String results are hidden in reports, except in the pinned demo. `explore` saves them locally and `mnm questions` shows them (Q69).
- A static method with only the older parameter types (`int`, `long`, `boolean`, `String`, enums) always runs. Everything else competes for the remaining slots, and what does not fit is listed in `not_run`.

## Adding a parameter type

1. In `java/Probe.java`, accept it in `supports` and build it in `parameter` and `decode`. If it can also be a result, accept it in `returns`.
2. Plan values for it in `domain` in `src/cases.rs`, including null and values near numeric hints.
3. Decide how results are compared, and how the value is shown and ranked as the smallest example. If a call can modify the argument, compare it afterwards too, as `bufferDigests` does for byte buffers.
4. Give it a later number in `tier`, so it cannot push out targets that ran before.
5. Pull request [15](https://github.com/TrueJacobG/make-no-mistakes/pull/15) is a complete example. Add Docker tests for a difference, for no difference and for an argument the method modifies.
6. Update [commands](commands.md), [input generation](input-generation.md) and [comparison](comparison.md).

## Running the tests

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

These need no Docker, and most tests are skipped. The skipped ones are the ones that run Java, so run them for any change to `java/`, `check.rs`, `cases.rs`, `sandbox.rs`, `outline.rs`, `fetch.rs`, `junit.rs`, `experiment.rs`, `protect.rs` or `scenario.rs`.

1. Pull the image and clone both ByteUnits copies as in the [pilot setup](commands.md#pilot-setup-and-demo). They are ignored by Git, so a new worktree needs its own.
2. Download the JUnit jar and set `MNM_JUNIT5_JAR` as in the [platform setup](test-auditing.md#junit-platform-setup).
3. Run the tests one at a time. Two of these runs at once can cause timeouts.

```sh
MNM_PRIVATE_SENTINEL=synthetic cargo test --locked -- --ignored --test-threads=1
```

To run a few, add part of a test name before `--ignored`. One test downloads from Maven Central. In the pull request, say which of these ran and which did not.

# The question loop on brigadier

The first run of the [question loop](../../../docs/question-loop.md) on a real library, for [task 2.7](../../../docs/work-plan.md#27-prove-the-loop-end-to-end). It did not reach zero open questions: 33 are still open.

`Mojang/brigadier` at `9ba4f13c0fe82b07c08c2dc2d8043f075ffd0d98`, run on 2026-12-22 on macOS arm64 with MNM `9a4e6c4`.

## Run it again

Use a disposable clone at that revision.

```sh
mnm questions CLONE > report.json
jq -n --slurpfile r report.json --slurpfile a answers.json '{snapshot: $r[0].snapshot, answers: $a[0]}' | mnm questions CLONE --answer
```

[answers.json](answers.json) is the list of answers. The second command adds the report's `snapshot` to it.

## Result

| | Questions |
|---|---|
| Asked | 200, about plain methods of six classes |
| Settled by the project's tests | 50 |
| Answered by the user | 117 |
| Still open | 33 |
| Contradicted by the code | 0 |

The answers made 99 decisions.

## Where the answers came from

**Tests.** None of the six classes has javadoc, so only tests could settle anything. Each of these decisions names the test it rests on.

**The user.** MNM's questions were put to the user in four groups. One answer covered a whole group, so these decisions are coarser than one answer per question.

| Group | Questions | Answer |
|---|---|---|
| `null` in place of a text | 28 | intended |
| Reading or pointing outside the text is refused | 24 | intended |
| Results for everyday input | 65 | intended |
| Nonsense numbers are accepted | 25 | left open |

Eight more are open. They were first saved as the user's answers, but the question put to the user did not describe them: seven calls that work after `null` was accepted, and `skip()` on an empty text. A second check took them back.

The open ones are in [open.json](open.json). In the 25 the user left, a text range may end before it starts, `canRead` accepts a negative length, and the cursor can be set before the start or far past the end. The user called none of them intended. No test or document says they should be refused, so they were not recorded as errors either.

**Correction, 2026-12-22.** The numbers above are what was recorded. Read them with two limits (Q73). A test is evidence and does not decide a behavior by itself, so the 50 questions settled by tests are not decided in the sense of the [question loop](../../../docs/question-loop.md#states). The 117 answers were three answers to three groups, from a user who did not write this library. No question exposed a confirmed bug. This run shows that the loop works, not that it is useful. The [question study](../../questions/README.md) measures that.

## A change that breaks a decision

`cursor + length <= string.length()` in `StringReader.canRead(int)` was changed to `<`. `mnm questions CLONE --base HEAD` reported `violated`, with 11 decisions contradicted. Ten of them are about other methods that use `canRead`. It also asked 11 questions about what changed.

## What was not checked

- 389 methods and constructors were not run. They are in [unchecked.json](unchecked.json). The most common reasons are no supported constructor (235), an abstract owner (92) and a parameter of an unsupported type.
- No decision's test was checked for protection. `brigadier`'s tests use libraries that `--protection` cannot load. Tried on one test, it reported `not_checked` with a reason that does not say so.
- Object state was not compared.
- 12 tests in `StringReaderTest`, one of them cited by a decision, would still pass if nothing were thrown. An open pull request there, [Mojang/brigadier#155](https://github.com/Mojang/brigadier/pull/155), already adds the missing lines, so nothing was sent.

## What the run changed in MNM

The first attempt left 7 methods unchecked because of two bugs: a returned half of a character pair could not be read, and a lambda in a field made a method look unstable. Both are fixed.

# Reach count summary

**Status.** First run only, without fetching libraries, on 2026-12-22. The second run with `--fetch` has not happened, so task 1.3 is not done and step 3 is not reordered yet.

Run with MNM `6b6d842` on macOS arm64, following the [protocol](README.md). Numbers per commit are in [results.json](results.json).

## Result

**7 of 32 changed members were reached (22%). 92 of the 100 commits gave no member list**, so their members are not in the 32 at all. The 22% describes 8 commits of one library.

| Project | Commits with a list | Reached | Why the rest gave no list |
|---|---|---|---|
| `Mojang/brigadier` | 8 of 20 | 7 of 32 | 12 did not compile |
| `auth0/java-jwt` | 0 of 20 | none counted | did not compile |
| `Netflix/concurrency-limits` | 0 of 20 | none counted | did not compile |
| `zeroturnaround/zt-zip` | 0 of 20 | none counted | did not compile |
| `JakeWharton/RxRelay` | 0 of 20 | none counted | no Gradle build file; these commits use Maven |

The 7 reached are 3 compared and 4 new. Of the other 25, 24 were skipped and 1 failed. One more member was removed, which the headline leaves out. The 7 changed declarations are not members and are counted apart.

## What blocks members

All from `brigadier`. A member can have several reasons, so the rows overlap. "Only reason" counts members that would be reached if that one thing were supported.

| Reason | Members | Only reason |
|---|---|---|
| No constructor MNM can use | 10 | 1 |
| `CommandContext` parameter | 6 | 0 |
| `ParseResults` parameter | 5 | 2 |
| `CompletableFuture` result | 5 | 0 |
| `CommandNode` parameter | 4 | 0 |
| `Object` parameter | 4 | 0 |
| `ResultConsumer` parameter | 3 | 0 |
| `SuggestionsBuilder` result | 2 | 2 |

Ten more reasons block one or two members each; `results.json` lists them.

## What surprised me

- **One missing library hides a whole project.** MNM compiles a module as a whole, so nothing is counted when one import cannot be resolved. The build files declare Jackson in `java-jwt`, SLF4J in `concurrency-limits` and `zt-zip`, and Guava in the oldest `brigadier` commit. The run itself only reports that compilation failed.
- **The selection rule let in a Maven history.** `RxRelay` has a Gradle build at the recorded revision, but not at the 20 commits that changed its sources.
- **Few members are one step away.** Only 5 skipped members have a single reason.

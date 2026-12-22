# Reach count summary

Two runs on 2026-12-22 with MNM `6b6d842` on macOS arm64, image `sha256:21bd311ed013`, following the [protocol](README.md). The first did not fetch libraries ([results.json](results.json)). The second repeated the four projects with a Gradle build at the root with `--fetch` ([results-fetch.json](results-fetch.json)). The runs are reported separately.

## Result

| Run | Changed members reached | Commits that gave no member list |
|---|---|---|
| Without fetching | **7 of 32 (22%)** | **92 of 100** |
| With `--fetch` | **3 of 66 (5%)** | **60 of 80** |

A commit without a list has an unknown number of members, so they are not in the totals. The first percentage describes 8 commits of one library, the second 20 commits of another.

| Project | Without fetching | With `--fetch` |
|---|---|---|
| `Mojang/brigadier` | 7 of 32 reached, 12 commits did not compile | nothing: the Gradle build failed on all 20 |
| `zeroturnaround/zt-zip` | nothing: did not compile | 3 of 66 reached, all 20 commits listed |
| `auth0/java-jwt` | nothing: did not compile | nothing: the Gradle build failed on all 20 |
| `Netflix/concurrency-limits` | nothing: did not compile | nothing: the Gradle build failed on all 20 |
| `JakeWharton/RxRelay` | nothing: these commits use Maven | not run |

In `brigadier`, 3 members were compared, 4 were new and ran, 24 were skipped, 1 failed and 1 was removed. In `zt-zip`, 3 were compared, 62 skipped, 1 failed and 2 removed. Removed members are not in the totals. Changed declarations are counted apart: 7 and 3. Of the `zt-zip` members, 26 are private.

## What blocks members

86 members were skipped, in two projects. A member can have several reasons, so the rows overlap. "Only this" counts members with no other kind of reason.

| Kind of blocker | Members blocked | Only this | `brigadier` | `zt-zip` |
|---|---|---|---|---|
| Files, paths and streams | 48 | 1 | 0 | 48 |
| Not public | 41 | 6 | 0 | 41 |
| Another object as parameter or result | 36 | 7 | 23 | 13 |
| No result to look at (`void`) | 24 | 0 | 0 | 24 |
| No object to call it on | 21 | 2 | 10 | 11 |
| Collections, `Optional` and arrays | 12 | 0 | 3 | 9 |
| Futures, function types, parameter count and the rest | 10 | 0 | 7 | 3 |

The single reasons behind these rows, by members blocked:

| Reason | Members |
|---|---|
| `not_public` | 39 |
| `java.io.File` parameter | 34 |
| `void` result | 24 |
| `no_supported_constructor` | 20 |
| `java.io.File` result | 11 |

The full list is in `totals.reasons` of each results file.

## What surprised me

- **Building the projects is the largest blocker.** Three of the five projects gave no member list in either run. One missing library hides a whole module.
- **`--fetch` failed on three of four projects and MNM could not say why.** It throws the Gradle output away. It builds with its own Gradle 8.14.3, while these projects pin other versions. For `brigadier` the likely cause is `testCompile`, which newer Gradle removed. None of this is confirmed.
  - **Later the same day.** MNM learned to report Gradle's error, and one run at each clone's checked-out commit ([fetch-reasons.jsonl](fetch-reasons.jsonl)) showed: `brigadier` (`9ba4f13`) asks for the feature preview `STABLE_PUBLISHING`, which Gradle 8 does not have, so the guess about `testCompile` was not what stopped it. A plugin of `java-jwt` (`34caf1f`) fails on Gradle 8. `concurrency-limits` (`ff90760`) needs `org.ajoberstar.grgit:grgit-core:4.0.2`, which the repositories did not return. Other commits were not checked, and the counts above are unchanged.
  - **With the retry on the pinned Gradle** (`183f78b`, one run each at the same checked-out commits, against `HEAD~1`, 2026-12-22). `java-jwt` now fetches. MNM compared 12 methods, but all 4 members the commit changed were skipped, and the result is `inconclusive`. `concurrency-limits` still fails on the same missing library, now with Gradle 7.5.1. `brigadier` was not tried: it needs the `gradle:4.10.2-jdk8` image. The counts above are unchanged.
- **`--fetch` can make things worse.** Without it 8 `brigadier` commits compiled. With it, the failed build left all 20 without a result.
- **Almost nothing is one change away.** Only 16 of 86 skipped members have a single kind of blocker. Supporting one type at a time will move the headline little until its neighbors are supported too.
- **The selection rule let in a Maven history.** `RxRelay` has a Gradle build at the recorded revision, but not at the 20 commits that changed its sources.
- **The offline run repeats exactly.** A second offline count of `brigadier` gave the same results and reasons.

## Limits of this count

Only two projects produced members, and they are very different: a command parser and a file library. The order below rests on that and can change when more projects build.

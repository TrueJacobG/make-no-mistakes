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

## Repeat after the first fetch fixes

Run on 2026-12-22 with MNM `46b4788` on the same 80 commits of the four projects with a Gradle build, on fresh clones. `RxRelay` was not run again. Two runs, reported separately: [results-repeat.json](results-repeat.json) without fetching and [results-repeat-fetch.json](results-repeat-fetch.json) with `--fetch`. MNM built with Gradle 8.14.3 (`sha256:21bd311ed013`) and had `4.10.2-jdk8` (`742364257f5d`), `6.7.1-jdk11` (`5764c37aec9a`) and `7.5-jdk17` (`deb7b5925619`) to retry with.

| Run | Changed members reached | Commits that gave no member list |
|---|---|---|
| Without fetching | **7 of 32 (22%)**, unchanged | **72 of 80**, unchanged |
| With `--fetch` | **12 of 260 (5%)**, was 3 of 66 | **47 of 80**, was 60 of 80 |

One `java-jwt` commit (`4b64d9ee89`) holds 157 of the 260 members, and MNM reached 2 of them. **Without it, 10 of 103 (10%) were reached.** The protocol keeps it in the total.

| Project, with `--fetch` | Reached | No list | Why there is no list |
|---|---|---|---|
| `brigadier` | 7 of 32 | 12 of 20 | These commits pin Gradle 4.0. MNM retries with 4.9 to 7.x only. |
| `zt-zip` | 3 of 66 | 0 of 20 | |
| `java-jwt` | 2 of 162 | 15 of 20 | They pin Gradle 6.9.2, whose image was not here. MNM named it. |
| `concurrency-limits` | nothing | 20 of 20 | 13 pin Gradle 8.6, which MNM does not retry with. 5 miss a library with Gradle 7.5 too. 2 pin 7.6, whose image was not here. |

`brigadier` went from nothing to its 8 buildable commits because the retry ran their pinned Gradle 4.10.2. **The comparison without libraries added nothing here:** no commit whose fetch failed could be compiled without them.

What blocks the 246 skipped members, and the 91 left without the large commit. Rows overlap.

| Kind of blocker | Members blocked | Only this | Without the large commit | Only this |
|---|---|---|---|---|
| No object to call it on | 147 | 6 | 25 | 2 |
| Another object as parameter or result | 126 | 8 | 37 | 7 |
| Not public | 117 | 6 | 46 | 6 |
| Collections, `Optional` and arrays | 58 | 2 | 14 | 0 |
| Files, paths and streams | 48 | 1 | 48 | 1 |
| Dates and times | 35 | 1 | 0 | 0 |
| No result to look at (`void`) | 27 | 0 | 24 | 0 |
| Futures, function types and the rest | 40 | 3 | 11 | 0 |

- **The order stays: objects first.** With the large commit, objects are the two biggest blockers. Without it, files (48) and members that are not public (46) block more than objects (37), but objects block the most on their own (7, against 6 for not public and 1 for files).
- **`java-jwt` lists members on the 5 commits that pin Gradle 6.7.1,** whose image was here.
- **27 of 246 members have a single kind of blocker.** One type at a time will still move the headline little.
- **Three build fixes remain cheap:** two missing images, and retrying a pinned 8.x.
- **A limit of the counter:** it hides the image name in a `docker pull` hint, because the name looks like a path.

## Repeat after objects and enum methods

Run on 2026-12-22 with MNM `d38f107` on the same 80 commits and the same images, following the [protocol](README.md#repeat-after-objects-and-enum-methods). Two runs: [results-objects.json](results-objects.json) without fetching and [results-objects-fetch.json](results-objects-fetch.json) with `--fetch`.

| Run | Changed members reached | Commits that gave no member list |
|---|---|---|
| Without fetching | **7 of 32 (22%)**, unchanged | **72 of 80**, unchanged |
| With `--fetch` | **12 of 260 (5%)**, unchanged | **47 of 80**, unchanged |

**Returned objects, built object arguments and enum methods reached no more members here.** The protocol expected up to 20 of the 91 skipped members outside the large `java-jwt` commit.

- **Two members moved, both in `brigadier`,** from skipped to run. Both are inconclusive, because that commit changes the fields of the object they return. That is the intended answer.
- **73 more members lost a reason to be skipped and are still skipped for another.** Most also need an object to be called on.
- **The expectation was wrong.** It counted every object type as one MNM could then make. MNM makes one only with a public constructor that takes plain values. 20 could not be reproduced from the reports. A count by the same idea gives 15: 7 are methods of a class without such a constructor, 4 take an object of the project that MNM cannot make, 2 take a JDK object and 2 are the two that now run.
- **Enum methods had nothing to do here.** No member of these commits was skipped for needing a constant.

Commits without a member list did not change, so building the projects is still the largest gap.

## Repeat with three more images

Run on 2026-12-22 on the same 80 commits and clones, after adding `6.9.2-jdk11`, `8.6-jdk21` and `7.6-jdk17`, following the [protocol](README.md#repeat-with-three-more-images). Only the run with `--fetch` was repeated: [results-images-fetch.json](results-images-fetch.json). The MNM code is that of `d38f107`. The file records `573fb23`, which differs in documents only.

| Run with `--fetch` | Changed members reached | Commits that gave no member list |
|---|---|---|
| Before | 12 of 260 (5%) | 47 of 80 |
| With the three images | **12 of 334 (4%)** | **32 of 80** |

**More commits build, and MNM reaches nothing new in them.**

- **All 15 `java-jwt` commits that pin Gradle 6.9.2 now give a member list.** The protocol expected up to 30 commits. They hold 74 members, and none of them was reached. The reasons overlap: the owner is not public (50), a parameter type is not supported (44), no constructor MNM can use (43) and the member is not public (37).
- **`concurrency-limits` still gives no list on any of its 20 commits.** With their image present, 13 fail on Gradle 8.6 while the project is being configured, 5 miss a library on 7.5 and 2 fail to apply a plugin on 7.6.
- **The 12 `brigadier` commits without a list pin Gradle 4.0,** which MNM does not retry with.

Building was a real gap, but closing part of it did not raise the number reached: the members behind it are blocked by the same things as the rest.

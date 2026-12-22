# Reach count protocol

**Status.** Written before any run. The commits are recorded from Git history. Both runs have since happened and were repeated after the first fetch fixes and again after objects and enum methods, and [summary.md](summary.md) reports them. Tasks 1.1 to 1.3 in the [work plan](../../docs/work-plan.md) carry it out.

**Question.** On ordinary code, how many changed methods can MNM compare, and what stops it on the rest?

## Projects

Selected on 2026-12-22 with a fixed rule, so that nobody picks projects MNM happens to handle.

1. Search GitHub for Java repositories with 500 to 15,000 stars, under 4,000 KB, not archived and updated since 2026-06-01. Take the 300 with the most stars.
2. Keep those with an MIT, Apache 2.0 or BSD license and a `build.gradle` or `build.gradle.kts` in the root.
3. Drop those whose root build mentions Android, Spring, Kotlin, Minecraft or an IDE plugin. 37 were left.
4. Go down by stars and keep plain libraries. Skip servers, clients that need a running service, Android tools, security scanners and anything with a native part. This step was a judgment from names and descriptions.

| Project | Revision | License |
|---|---|---|
| [auth0/java-jwt](https://github.com/auth0/java-jwt) | `46c4416d03dc3411fac2db234cd90cba5e5943f5` | MIT |
| [Mojang/brigadier](https://github.com/Mojang/brigadier) | `9ba4f13c0fe82b07c08c2dc2d8043f075ffd0d98` | MIT |
| [Netflix/concurrency-limits](https://github.com/Netflix/concurrency-limits) | `78a74b9878d38c4c048b0304ce12a162ab7b7222` | Apache 2.0 |
| [JakeWharton/RxRelay](https://github.com/JakeWharton/RxRelay) | `c664e5958ba9825ae8d949f2952e01ae20ebe133` | Apache 2.0 |
| [zeroturnaround/zt-zip](https://github.com/zeroturnaround/zt-zip) | `2bce0bc48bc9f7a2773375297c7f5be78356c3ca` | Apache 2.0 |

Reserves, in order: [iluwatar/30-seconds-of-java](https://github.com/iluwatar/30-seconds-of-java) at `f0c0c047aa4702a7457918e93ca7b1861f317504` and [zeroturnaround/zt-exec](https://github.com/zeroturnaround/zt-exec) at `9f1e4e196784ac768dd29c44f0be6b545c554cee`. Use a reserve only if a project turns out not to be a Java library or has no commits that qualify. A project MNM cannot build stays in the results as a zero.

ByteUnits is left out because MNM was built against it.

## Commits

[commits.json](commits.json) lists them. From the recorded revision, walk back through the first parents and compare each commit with its first parent, so a merged pull request counts as one change. Take the 20 most recent that add, change or delete a `.java` file under a `src/main/java` directory. If there are fewer than 20, take all of them. Do not replace a commit because it fails.

## Running

- Read the project's code and build scripts first. Follow the [open source rules](../../docs/open-source.md).
- Use a disposable clone for each project, outside this repository's tracked files. Check out `commit` and run `mnm check CLONE --base PARENT` with its `parent`.
- Run without `--fetch` first. Run again with `--fetch` only for projects whose modules did not compile for lack of a library, and report the two separately. `--fetch` runs the project's build scripts **with network access**. Ask the user before the first use on a project.
- Keep one MNM build for the whole count and record its revision, the image ID and the platform.

The counter does the running and the adding up. Put one clone per project in a folder, named after the repository, such as `brigadier`. Build MNM once, then:

```sh
cargo run --locked --release --example reach -- target/release/mnm CLONES benchmarks/reach/results.json
```

`--project owner/name` limits a run to one project and `--fetch` passes the flag on. Use another output file for a second run. The counter checks out each commit, keeps every full report under the clone's `.git` folder and writes only counts and reasons to the output. It stops on a missing clone, and records a commit it cannot check out or run. Git runs a clone's own hooks on checkout, so use fresh clones, which have none. The counter refuses a clone that sets `core.hooksPath`, because a commit could then bring a hook.

## Repeat after objects and enum methods

Written on 2026-12-22 before the run. It measures what [step 3](../../docs/work-plan.md#step-3-normal-java-code) item 2 changed: returned objects, built object arguments and enum methods.

- MNM `d38f107`, on the same 80 commits of the four projects with a Gradle build.
- The same images as the last repeat: Gradle 8.14.3, `4.10.2-jdk8`, `4.10.2-jdk11`, `6.7.1-jdk11` and `7.5-jdk17`. The missing ones stay missing, so the commits that need them should give no member list again.
- The disposable clones of the last repeat are used again. Nothing is downloaded by hand.
- Two runs, without and with `--fetch`, written to `results-objects.json` and `results-objects-fetch.json`.
- Expectation: the skip reasons of the last repeat say that building objects and comparing object results together unblock 20 of the 91 members skipped outside the large `java-jwt` commit. That is an upper bound, because a member that runs can still fail or be inconclusive. Enum methods were not estimated.

## Repeat with three more images

Written on 2026-12-22 before the run. The user pulled `6.9.2-jdk11`, `8.6-jdk21` and `7.6-jdk17`.

- The same MNM code as the repeat above, the same 80 commits and the same clones. Only `--fetch` uses these images, so only that run is repeated, into `results-images-fetch.json`.
- Expectation: up to 30 of the 47 commits without a member list wait for one of these images (15 of `java-jwt` for 6.9.2, 13 of `concurrency-limits` for 8.6 and 2 for 7.6). That is an upper bound. A commit can have the image and still not build.

## Counting

One unit is a method or constructor that a commit added, changed or removed. Leave out members the compiler writes. Count changes to fields and other declarations separately, because MNM never compares those directly.

| Result | Meaning |
|---|---|
| Compared | Ran on both sides, and the result covers the change |
| New, explored | Exists only after the commit and ran |
| Removed | Exists only before the commit |
| Failed | Was run, with an error or an unstable or incomplete result |
| Not run | Left out by a limit |
| Skipped | Unsupported. Count each reason from task 1.1. |
| Not compiled | Its module did not build |

Every unit has exactly one result, so the totals must add up. The headline number is compared plus new and explored, divided by all units except removed ones. Report private methods inside that total and also on their own, as `private_skipped`. It leaves out private methods MNM cannot tell are private: in a module that did not compile, or among overloads it cannot tell apart. MNM can only reach private methods through a public method.

A commit whose run gives no member list has an unknown number of units. It adds nothing to the headline, so state the number of such commits wherever the headline is stated, including `summary.md`.

## Files to produce

| File | Content |
|---|---|
| `results.json` | One entry per commit with counts, reasons, exit code, duration and any error |
| `summary.md` | Totals per project, reasons ranked by blocked units, and what surprised you |

Keep full reports local. They contain names and numbers from other people's code that nobody needs here. A difference MNM finds along the way may be a real bug. Handle it with the [open source rules](../../docs/open-source.md) and keep it out of the count.

There is no passing score. The ranking orders [step 3](../../docs/work-plan.md#step-3-normal-java-code), and a repeat on the same commits shows whether step 3 helped.

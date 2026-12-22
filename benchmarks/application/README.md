# Application count protocol

**Status.** Written on 2026-12-22 before any project was chosen. Nothing has run. This is task 2.10 in the [work plan](../../docs/work-plan.md#210-count-methods-in-real-applications).

**Question.** In real Spring applications, how much of the changed code is plain logic that MNM could call directly, and how much needs the application running?

The [reach count](../reach/README.md) used libraries and left out Spring on purpose. MNM is meant for application code. This count tells us whether Spring should wait until step 4. It reads source only. **Nothing is built or run**, so it needs no Docker, no Gradle and no network after cloning.

## Projects

Write down every project looked at, including the rejected ones and why.

1. Search GitHub for Java repositories with 100 to 15,000 stars, not archived and updated since 2026-06-01. Sort by stars.
2. Keep those with an MIT, Apache 2.0 or BSD license, a `build.gradle` or `build.gradle.kts` in the root and a class with `@SpringBootApplication` under `src/main/java`.
3. Drop frameworks, starters, templates, tutorials and samples. Keep programs somebody runs.
4. Take the first five.

For each, take the 20 most recent first-parent commits that touch a `.java` file under `src/main/java`, as in the [reach protocol](../reach/README.md#commits). Record the revision and the commits before labeling anything.

## Labels

One unit is a method or constructor that a commit added or changed. Give each exactly one label. Use the first that fits.

| Label | Meaning |
|---|---|
| Trivial | A getter, setter, field-only constructor, generated method or configuration with no decision in it |
| Needs the application | Reaches an injected component, database, network, message queue, file or request, directly or through what its class is built from |
| Plain, supported | Can be called on its own, and every type is one that `mnm questions` accepts today |
| Plain, unsupported | Can be called on its own once MNM supports a type or shape it uses. Name each blocker. |

A private method takes the label of the easiest public method that reaches it. Note how many are private.

One agent labels everything. A second agent, without seeing the labels, repeats 50 units picked with a recorded random seed. Report how often they agree. Below 80%, fix the rules and label again.

## What the result decides

The share is both plain labels divided by all units except trivial ones. Give it per project and in total, and repeat the total without the largest commit, because one commit distorted the reach count.

| Plain share | What happens |
|---|---|
| 30% or more | Spring stays at step 4 |
| 10% to 30% | Show the user the numbers and let them choose |
| Under 10% | Propose moving a small part of step 4 ahead of step 3: one controller with one table |

If the total and the total without the largest commit fall in different rows, treat it as the middle row. The blockers named under “Plain, unsupported” are a better guide to step 3 than the reach count, because they come from applications.

## Files to produce

`projects.json` with the choices and rejections, `results.json` with counts per commit and label, and `summary.md`. Keep source code and method names from other people's projects out of them. Follow the [open source rules](../../docs/open-source.md).

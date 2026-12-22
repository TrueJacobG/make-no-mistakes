# Application count results

Counted on 2026-12-22 under the [protocol](README.md), against MNM at `73f9121`. The [projects and commits](projects.json) were recorded before anything was labeled. The [counts](results.json) are given per commit and label. Nothing from the five projects was built or run.

## Answer

**Plain code is 17.6% of the changed units that are not trivial** (184 of 1,043). Without the largest commit it is 19.7% (169 of 858).

Both fall in the **middle row** of the [decision table](README.md#what-the-result-decides), 10–30%. The user chooses what happens. While they were away overnight, the agent [kept the roadmap order for now](../../docs/work-plan.md#210-count-methods-in-real-applications). The user can change that.

Only 27 units, 2.6%, are ones `mnm questions` accepts today. So supporting every Java type and shape would raise that to 17.6% at most. The rest needs the application running.

## Per project

| Project | Units | Trivial | Needs the application | Plain, supported | Plain, unsupported | Plain share |
|---|---|---|---|---|---|---|
| `apereo/cas`, single sign-on server | 412 | 60 | 324 | 10 | 18 | 8.0% |
| `spinnaker/spinnaker`, deployment platform | 492 | 231 | 237 | 3 | 21 | 9.2% |
| `Netflix/maestro`, workflow engine | 278 | 46 | 139 | 4 | 89 | 40.1% |
| `dromara/MaxKey`, identity and sign-on product | 112 | 6 | 71 | 8 | 27 | 33.0% |
| `Netflix/genie`, job running service | 127 | 35 | 88 | 2 | 2 | 4.3% |
| **Total** | **1,421** | **378** | **859** | **27** | **157** | **17.6%** |
| Total without the largest commit | 1,020 | 162 | 689 | 25 | 144 | 19.7% |

The largest commit is `b8914c3f50` in `spinnaker`, with 401 of the units.

**The projects differ a lot.** Three are under 10% and two are over 30%. None of them is near the total. Which row a project falls in depends on what kind of code it has.

## Why code needs the application

Each unit has one reason, the first that fits.

| Reason | Units |
|---|---|
| `database` | 443 |
| `component` | 203 |
| `network` | 121 |
| `request` | 29 |
| `built` | 28 |
| `file` | 27 |
| `process` | 8 |
| `queue` | 0 |

## What blocks the plain code

A unit can have several blockers. These are for the 157 unsupported units.

| Blocker | Units |
|---|---|
| `object_parameter` | 105 |
| `object_return` | 50 |
| `collection_parameter` | 35 |
| `no_constructor` | 34 |
| `collection_return` | 23 |
| `too_many_parameters` | 11 |
| `enum_method`, `function_parameter`, `generic_type`, `optional`, `value_type` | 3 each |
| `abstract_class`, `static_no_parameters`, `static_void` | 2 each |
| `array_return`, `constructor_no_parameters` | 1 each |

## Methods that are not public

343 units are private. 45 of them are plain. Counting protected, package-private and members of classes that are not public, 663 units are not public and 53 of those are plain.

## How the projects were found

848 repositories were looked at, in order of stars, until five passed. [The list](projects.json) has each rejected one.

| Rejected because | Repositories |
|---|---|
| No `build.gradle` or `build.gradle.kts` in the root | 350 |
| License not recognized as MIT, Apache 2.0 or BSD | 325 |
| No class with `@SpringBootApplication` under `src/main/java` | 154 |
| A framework, starter, template, tutorial or sample (by hand) | 10 |
| No Java under `src/main/java` | 4 |

## How it was counted

- A parser (`javac` from OpenJDK 27, parse only) compared each commit with its first parent and listed the changed methods and constructors. There were no parse errors.
- The first labeler read a short outline of every unit: signature, class, constructors, fields and calls. It opened the source where the outline did not settle the label. It did not read every body in full.
- For plain units, a script decided supported or unsupported and named the blockers. It used the signature and the public constructors of the class. It found the project's enums by name and knew a few library enums.
- Labeling and checking ran on macOS. The scripts are not published, because their inputs are the projects' source.

### Choices made while applying the rules

- A repository, data access object or ticket store is a `database`. A call to a hosted queue is `network`, which comes first.
- A private method takes the label and blockers of the public method that reaches it.
- A bean method with no condition and no loop is trivial.
- A constructor that registers a metric needs the application (`component`). So does a method that reads bound configuration properties.
- A constructor with a condition, such as a default for a missing value, is plain.

Two points were settled **after** labeling, while the script was checked:

- Constructors that Lombok or a `record` generates count as declared, because MNM reads constructors from the compiled class. A class built only by a Lombok builder has no public constructor. This moved 13 units from supported to unsupported. It does not change the plain share.
- A class nested in an annotation type is public, as Java says.

## Agreement between the labelers

**The labelers agreed on 46 of 50 units, 92%.** That is above the 80% the protocol asks for, so nothing was labeled again. The 50 units were picked from all 1,421 with Python's `random.Random(20261222).sample`. The second labeler was a separate agent. It had the protocol and the source, not the first labels.

Of the 30 units both put under “needs the application”, 27 also got the same reason. Of the 4 both called plain and unsupported, all 4 got the same blockers. The counts above are the first labeler's.

| Differences | First labeler | Second labeler |
|---|---|---|
| 2 methods that only build a result from their arguments | needs the application, after the method that calls them | trivial |
| 1 method that passes its argument back after setting it up | trivial | needs the application (`built`) |
| 1 constructor with a default for a missing value | plain, unsupported | trivial |

The rules the second labeler found unclear:

- whether a method that only builds a new object from its arguments is trivial;
- whether a constructor with a null default is trivial;
- whose reason a method that is not public takes;
- where `database` ends and `component` begins for an injected registry or manager;
- where `built` ends and `component` begins.

The sample checks the large groups better than the small one. It holds 5 units the first labeler called plain, and none it called plain and supported. So **no second reader checked the 27 supported units**. Without help, the second labeler also read a class with only a Lombok builder as having no public constructor.

## Limits

- Five projects, the most starred that passed. All are infrastructure products: sign-on, deployment, workflows and job running. A typical business application may look different.
- One commit holds 401 of the 1,421 units.
- Nothing was compiled. “Supported” is about the method, not about whether MNM can build the project. In the [reach count](../reach/summary.md), building was often the first blocker.
- A unit is a changed member. A new annotation counts, even when behavior is the same.
- Both labelers were AI agents. Two people might agree less.
- This says how much code MNM could call. It does not say whether the questions about that code are worth answering. The [question study](../questions/README.md) measures that.

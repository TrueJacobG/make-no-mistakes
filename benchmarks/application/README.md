# Application count protocol

**Status.** Written on 2026-12-22 before any project was chosen. It ran the same day: see the [summary](summary.md). This is task 2.10 in the [work plan](../../docs/work-plan.md#210-count-methods-in-real-applications).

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

## How the rules are applied

Written on 2026-12-22, after the protocol and before any unit was labeled. Both labelers work from the protocol and this section.

**Selection.** The search is `gh search repos` with `pushed:>=2026-06-01` for “updated since”. A license counts when GitHub recognizes it as `mit`, `apache-2.0`, `bsd-2-clause` or `bsd-3-clause`. A repository is checked on its default branch at the time of the screen. The reason recorded for a rejection is the first rule it failed.

**Units.** A unit is a method or constructor written in a `.java` file under `src/main/java`, present after the commit, that is new or whose modifiers, annotations, signature or body differ from the first parent. Comments and formatting do not count. A changed parameter list makes a new member. A member moved to another file counts as added. Lambdas and members of local and anonymous classes belong to the method around them.

**Declarations without a body** are trivial, because there is nothing to call. The exception is one that a framework implements and that reaches a database, network or queue, such as a repository, mapper or HTTP client method. It needs the application.

**Trivial** also covers: returning a field or constant, assigning parameters to fields, a constructor that only assigns fields or passes its arguments on, an empty body, `equals`, `hashCode` and `toString` written field by field, generated code, and a configuration or bean method with no condition and no loop.

**Needs the application.** Any of these:

- The unit, or anything it calls, reaches a database, network, queue, file, external process, or an HTTP request, response or session.
- It calls an injected component, or reads a value the framework fills in, such as an `@Value` field.
- The object it is called on can only be built by passing it an injected component or value. This holds even when the method itself touches none of them.

With field injection and a public constructor without parameters, the object can be built, so only what the method reads counts. A request mapping annotation alone does not count. Logging does not count. Reading the clock or making random numbers does not count.

Each such unit gets one reason, the first that fits: `database`, `network`, `queue`, `file`, `process`, `request`, `component` (calls an injected component or reads a filled value), `built` (only its object needs one).

**Supported** means all of this, as `mnm questions` works at `73f9121`:

- The method and its classes are public. For a constructor or instance method the class is concrete.
- An instance method is not on an enum, and its class has a public constructor with at most four parameters of supported types, or no declared constructor.
- There are at most four parameters. Supported types are the primitives and their boxes, `String`, enums, `byte[]` and `ByteBuffer`.
- A method returns a supported type or nothing. A static method returning nothing needs a `byte[]` or `ByteBuffer` parameter.
- A static method and a constructor have at least one parameter.

`mnm questions` leaves out built objects, returned objects and enum constants, so those are unsupported. Whether MNM could compile the project (libraries, annotation processors) is not part of a label and is reported separately.

**Blockers.** Name every one that applies, from this list: `object_parameter`, `object_return`, `collection_parameter`, `collection_return`, `array_parameter`, `array_return`, `optional`, `value_type` (`BigDecimal`, `BigInteger`, `UUID`, dates and times), `stream_or_path`, `function_parameter`, `generic_type`, `future_or_reactive`, `enum_method`, `no_constructor`, `abstract_class`, `static_no_parameters`, `constructor_no_parameters`, `static_void`, `too_many_parameters`. A value type, optional or collection gets its own name, not `object_parameter` or `object_return`.

**Methods that are not public** (private, protected and package-private, and members of classes that are not public) follow the protocol's rule for private methods. Easiest first: plain supported, plain unsupported, needs the application. A trivial one stays trivial. One that only a framework or reflection calls needs the application. One that nothing calls is judged as if it were public. An abstract class's method is judged through a concrete subclass when there is one.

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

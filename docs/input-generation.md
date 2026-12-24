# Input generation

Generate cases for both sides of a comparison from a shared logical input domain. For a new operation use the same generator on one side. Prefer reproducible synthetic inputs. Avoid treating a passing fixture as an authoritative rule.

## Implemented automatic pilot

The [check command](commands.md#check-a-change) handles one to four supported arguments for static methods and one to eight for public constructors (including Java records and compact constructors), and zero to four supported arguments for instance methods (including `void`) on public concrete classes with a supported public 0–8 argument constructor (zero-argument methods run a single empty tuple; parameterized constructors combine up to 8 constructor and 4 method parameters). The Rust planner uses a bounded product of generated values. Candidate strings include empty, case variants, repeated letters, a decimal pattern, non-ASCII text, line break, NUL and lengths around changed numeric hints up to 256. They also include the names of the project's enum constants, such as `SPRING10`, since a code a user types is often one: the first 16 by the alphabet (Q80). Text literals are not read, because they can hold secrets. String and enum references also include null. Use only approved public or synthetic inputs. In a public class, the protected and package-private methods and constructors are run too, and a public constructor comes first for a receiver. Private members are reached only through their callers. These are exploratory invocation examples, never evidence of application reachability.

Parameters are the eight primitives, their boxed types, `String`, enums and the [dates and amounts](#dates-and-amounts) below. `byte` takes all 256 values. `short` takes the `int` candidates that fit, the others wrapped into range, and its own ends. `char` takes all of ASCII, a few other range ends and the code points of numeric hints, but not non-ASCII character literals. `float` and `double` take zero with both signs, one, a few ordinary values, the extremes, NaN, both infinities, and each numeric or decimal literal with its two neighboring values. NaN and the infinities appear as text in reports. Boxed types add null. Decimal literals need a digit before the point.

`byte[]` and `ByteBuffer` take null, empty and short contents, every byte value, and lengths near numeric hints up to 1024, and each hint that fits a byte, alone and repeated 8 times. Hex literals are hints too, but character literals are not. Some buffers start at position 1 or end before their last byte. Buffers are heap, writable and big-endian. When a call changes the contents, position, limit, mark or byte order of one, `argument_differences` lists its position, counting constructor arguments first from 0. A field that holds an argument itself differs from one that holds a copy, but a read-only view of an argument is not told apart from a view of a copy. A `void` method with no fields to compare, static or not, is covered only when some sampled call changes a buffer or the two versions differ, since a matching throw says nothing about what it does otherwise. What calls write to files or output is not observed. Writes to static fields are described in [comparison](comparison.md).

A `List`, `Set` or `Collection` parameter whose type argument is a supported value or a buildable class is passed as a mutable list or insertion-ordered set: empty, null, one value, the same value twice, two, three, and lengths around numbers from 2 to 8 in the code, using up to 24 values of the element. Elements are never null, a list inside a list is not built, and the result always sets `truncated`. What a call writes into it is compared like a built object.

A class of the project or a library is built when it is public, is not abstract, is not an enum, is not an inner class, and has a public constructor with at most eight parameters that are primitives, boxed types, `String`, enums, dates, amounts or classes built the same way. Records qualify this way. MNM picks one constructor, in the same order as for receivers, and plans its arguments like a method's, with null added. Objects go up to three deep, such as a loan that holds a book. A constructor that needs fewer levels comes first, so a class that can hold itself is built without doing so. Planning more than 400 argument sets for one object is cut short and sets `truncated`. A call with an object whose constructor throws is left out when it throws on both sides. When it throws on one side only, the call counts as unmatched. A method that never got a built object in any compared call is `inconclusive`. After each call MNM digests the object's fields without calling its methods, and `argument_differences` lists the position when the two sides differ. An object that cannot be read makes the method `inconclusive`, and so does one that both sides change while its classes declare other fields than before, because the digests cannot be compared. A witness shows the class and the constructor arguments, not the object's fields. `explore` and `questions` run methods that take such objects, lists or sets, and an answer states an input the same way, but protecting tests cannot be checked for it yet. They still leave out a method that returns an object or a collection.

An instance method of a public enum runs on each constant, never on null. The constants are shared by the calls to one method. When a call changes a field of any constant, later calls start from that change, so the method is `inconclusive`. A field that cannot be read cannot be watched this way. `explore` and `questions` leave these methods out.

Targets that need one of the types other than `int`, `long`, `boolean`, `String` and enums, or return a boxed type, run after the others, those with `byte[]` or `ByteBuffer` next to last and those with built objects last, and are listed in `not_run` when the 128 slots, time or output run out. A constructor with such a type builds a receiver only when no other constructor can.

For at most 400 tuples, execute all. For larger sets, first reserve up to a third of the limit for combinations of predicate neighbors, Boolean and enum modes and a small set of string values. Sweep single coordinates, then rotate pairs until the limit. No claim of exhaustive pair coverage. Report truncation per method and any limit on numeric hints. Revisions compare identical typed tuples, including enum names. Cases present on one side only make the result partial. Constructor validation throws are compared directly on the constructor target; on instance methods using a parameterized constructor, inputs that throw at construction on both sides are skipped, one-sided throws count as unmatched, and witnesses/samples include `constructor_input`. An unstable run or output over 512 UTF-16 units invalidates the affected target. Constructors, instance methods and static methods with a later type (see above) whose descriptor exceeds the planner limits or that exceed the per-side 128-method budget, 8 MB plan, 60-second soft time cap, or 1.8 MB output cap are deferred to `not_run` and block `no_difference_observed`. A batch output limit can invalidate a side.

The smallest observed witness prefers an input where the result differs over one where only state or a buffer does. Then it uses lexicographic argument ranks, favoring lower absolute integers, false, shorter text, enum names or buffers, and placing null last. Ties, including those between `float` or `double` values, follow deterministic plan order. This is sample selection, not iterative shrinking. The longer-term scheduler below is still proposed.

### Dates and amounts

`BigDecimal`, `LocalDate`, `LocalDateTime`, `Instant` and `YearMonth` are built from text, and all take null. An amount takes zero, one and minus one, a few others, and each number in the code with a hundredth less and more, including one written as `new BigDecimal("500")`. A date takes days at the ends of a month, a year and February, the days around 2026-01-15 that are as far off as the code counts, and a day or month the code names. A month takes the ones around January 2026, a February, the months that are as far off as the code counts, and a month of the year the code names. A time takes midday, midnight and their neighbors, offsets from midday of as many minutes, hours or days as the code counts, and an hour the code names. Code that reads the clock changes between runs, so it shows as `inconclusive`. Time zones, `ZonedDateTime`, `Duration` and `LocalTime` are not built.

## Proposed scheduling order

The ordering is a starting heuristic. Evaluate it in the [question study](experiments.md#question-study). Preserve deterministic replay and targeted cases before adaptive exploration.

| Priority | Candidate source | Example and purpose |
|---|---|---|
| P0 | Confirmed regressions | Replay a previously missed age of 18 when related code changes |
| P1 | Changed predicates | For a change from ≥ 47329 to > 47329 include 47328, 47329 and 47330 |
| P2 | Existing tests, fixtures and factories | Reuse a realistic synthetic customer and vary one field |
| P3 | Enforced boundaries | Exercise accepted quantity 1–100 and rejection of 0 and 101 at the enforcing boundary |
| P4 | Implementation literals | Inspect thresholds, string prefixes, enum alternatives and both sides of edited conditions |
| P5 | Type edges | Signed extrema, zero, empty collections, nullable values and relevant string categories |
| P6 | Predicate relationships | Cross a VIP condition with promotional status and amount |
| P7 | Pairwise coverage | Cover feasible pairs among remaining categories without a full Cartesian product |
| P8 | Seeded random generation | Explore additional valid combinations and shapes |
| P9 | Feedback-directed candidates | Refine a newly observed boundary or reach an unvisited outcome family |

Deduplicate logical cases per compatible context. Preserve every selection reason. Distinguish values when scale, aliasing, order, receiver state or profile can affect behavior. One execution may satisfy multiple candidates. Record actual coverage of planned combinations, including infeasible pairs and unresolved feasibility.

## Change-aware examples

For a threshold moving from 100 to 150 at two-decimal precision, include 99.99, 100, 100.01, 125, 149.99, 150 and 150.01. Derive granularity from the domain. Do not assume every decimal amount is currency. For a string limit moving from 255 to 128, sample lengths around both limits plus empty and single-character cases. For an enum comparison replacing “paid” with “not cancelled,” include all supported statuses.

Extract predicates from both versions when available. For entirely new methods derive candidates from the new predicates. Retain type-specific semantics, prevent generator arithmetic from wrapping at extrema, and distinguish enforceable validation from annotations merely present in source.

## Object construction and fixtures

Discover supported constructors, records, builders and test factories. Use a valid base instance where possible. Construct nested values in dependency order, preserving correlated fields, receiver state, shared references and immutable objects. Bound recursion and record unresolved cycles. Use a fresh independent instance for each execution.

A valid test customer can reveal field combinations a naive generator would miss. Inspect fixture requirements and [isolate](execution-isolation.md) initialization and execution. If it depends on an unavailable database or private configuration, skip that recipe with a reason. Keep synthetic approved observations only. Do not persist arbitrary serialized domain objects.

For a type whose constructor enforces age 0–120, try −1 and 121 at construction. Do not fabricate an invalid Age instance for downstream code. A known current deserialization path bypassing validation is a separate scenario requiring supporting evidence and a suitable execution environment. Constructor errors are findings about construction only.

## Replay data

Capture generator revision, seed, case ordinal, deterministic ordering, strategy, source predicate, type and scale, fixture identity, mutation steps, applicable constraints and snapshot. For adaptive cases retain the realized synthetic input or recipe and relevant prior decisions. A seed alone cannot reconstruct a changed fixture or runtime. See [shrinking](later/shrinking.md).

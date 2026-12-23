# Application models

[Roadmap](../roadmap.md) steps 4–6 run the real application (Q64) and observe responses, rows and messages. The models below describe later static analysis and list what those runs should exercise. Until step 4, MNM can only inspect source and invoke [supported methods](../mvp-architecture.md) in Spring repositories. Treat annotations as candidate evidence until enforcement is established.

These are intended model capabilities. Each implementation must declare supported versions, operations and assumptions. Start with common, documented operations. An unknown library result or possible effect should propagate into dependent claims. Inspect dependency implementations selectively when evidence is available.

## Java and Spring

Discover current entry points from controllers, scheduled jobs, message listeners, importers, application startup and other supported registrations. Distinguish application callers from tests. A public modifier alone cannot prove external use or exclude it. Record gaps for reflection, custom registries, dynamic configuration or separately deployed clients.

| Area | Facts to extract | Checks before using them |
|---|---|---|
| Injection | Interfaces, candidates, qualifiers, profiles and conditions | Which targets can be selected in this configuration? |
| Request binding | Required parameters, missing fields, defaults, deserialization | Can malformed or missing input reach application code? |
| Validation | Null, blank, numeric, size, pattern and nested constraints | Is validation invoked, in which group and before which operation? |
| Transactions and AOP | Proxy boundaries, propagation, exception and rollback policy | Does this invocation cross the relevant proxy? What effects escape rollback? |
| Configuration | Effective settings, overrides, feature flags, dependencies | Do multiple profiles permit different domains? |
| Security | Enforced access conditions and identity assumptions | Is the check on this actual entry path? |
| Persistence | Entity mapping, queries and database guarantees | Does the actual schema enforce the declaration? |

An annotated request body may establish a string length bound for an HTTP path. A scheduled import calling the same service directly needs separate evidence. A maximum amount changed in configuration alone can make multiplication overflow. Treat sensitive settings symbolically. Never ingest credentials into reports.

## Persistence as data flow across time

**1. Schema.** Extract types, lengths, signed ranges, nullability, unique and foreign keys, defaults, checks, migrations and dialect semantics. Distinguish mapped intent from the deployed or reproducible schema. Track which migration state a conclusion assumes.

**2. Queries.** Understand derived repository methods, JPQL and native SQL progressively. Propagate predicates, parameters, projections, joins, filtering, grouping, aggregate semantics, ordering and cardinality. A left join can introduce nulls even for a non-null base column. An age check of 0–120 and a query selecting at least 18 imply 18–120 for preserved values, subject to mapping and later mutation.

**3. Lifecycle.** Connect inserts, updates, imports, bulk operations, migrations, deletes and other writers to later readers. Include initial data and older schema versions. Validation on all discovered Java writes does not rule out legacy rows or another application. State explicitly whether the system is closed. Without enforcement or sufficient initial-state evidence, label the constraint conditional.

**4. Database-side behavior.** Start by tracking defaults, generated columns, foreign-key effects and cascades. Discover affected triggers, procedures and custom functions. Mark relevant effects unknown until supported. A trigger uppercasing a name can change the count after persistence. Advanced procedural interpretation is deferred.

Full coverage of schema, query and lifecycle reasoning is a product goal. Dialect selection, supported query constructs and the first integration environment remain open.

## State transitions and observable effects

For each entity, identify starting state, operation, guard, next state, writes, emitted events and possible exceptions. Compare implemented transitions with independently established expectations. A missing transition requires an expected transition to be a defect. Examine illegal transitions, repeated operations, unreachable states and missing tests.

Consider a service that charges an unpaid order, marks it paid and saves it. Record effects in order, even when the final return is identical.

| Path | External effect | Local outcome | Obligation |
|---|---|---|---|
| Already paid | No further charge expected | Remains paid | Verify idempotent return and absence of duplicate calls |
| Success | Charge accepted | Paid and committed | Verify saved state and response |
| Declined | Charge rejected | Unpaid | Verify failure mapping and recovery |
| Timeout | Completion unknown | May remain unpaid | Verify reconciliation or idempotent retry |
| Save fails after charge | Charge may persist | Transaction may roll back | Check compensation and recovery |
| Two requests overlap | Duplicate possible | One final paid state | Examine atomicity and provider deduplication |

Include empty or unexpected responses, connection failure, partial completion, duplicates, retries and constraint failures when feasible under the dependency contract. Use controlled synthetic failures. A database rollback alone does not establish reversal of a remote operation.

## Concurrency

Start with check-then-insert, read-modify-write, mutable singleton state, unsafe collections, non-atomic counters, missing uniqueness or idempotency and questionable transaction assumptions. Verify relevant database constraints, synchronization, locking and actual sharing before escalating. Report possible races with their necessary interleaving. Separate a demonstrated failure from a pattern match.

Defer systematic thread scheduling, deadlock analysis, happens-before reasoning, general transaction isolation proofs and distributed interleavings. Do not imply those properties were checked.

## Performance and resource use

Track repeated queries and external calls, nested traversal, redundant sorting, excessive allocations, unbounded collections, missing pagination, retries, recursion, resource closure, network calls inside transactions and cache growth. Derive operation counts from feasible cardinalities. A query per customer means up to five additional calls for five customers and up to 100,000 for a 100,000-row export, assuming one uncached execution per row. Unknown cardinality is not a measured latency.

Report assumptions, workload, likely impact, proposed measurement and effects of a change. Treat optimization as advisory unless a contract is violated or a failure is established.

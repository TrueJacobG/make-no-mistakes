# Architecture proposal

This is the long-term design. Start with the [MVP architecture](../mvp-architecture.md) for executable observations and the thin Java helper. The full graph, IR, solver and compiler indexing stack are candidates for later stages.

Keep first-party implementation in Rust, apart from a thin Java helper that runs application methods and reports results ([Q34](../decisions/index.md)). Reuse existing compilers, build tools, native libraries and test infrastructure. Maintain one behavioral model for both human explanations and machine consumers. No library choice has been validated yet. See [research](technical-research.md) and [experiments](../experiments.md).

## Data flow

```mermaid
flowchart TD
    Snapshot[Target and current snapshots] --> Discovery[Gradle project discovery]
    Discovery --> Source[Source trees and changed declarations]
    Discovery --> Symbols[Compiler symbols and references]
    Discovery --> Classes[Matching bytecode and generated methods]
    Source --> Link[Java identity and provenance]
    Symbols --> Link
    Classes --> Link
    Link --> IR[Language-aware behavioral representation]
    Models[Spring, configuration and persistence models] --> Graph[Program and dependency graphs]
    IR --> Graph
    Graph --> Summaries[Intrinsic and contextual summaries]
    Summaries --> Obligations[Scenarios and verification obligations]
    Contracts[Independent expectations] --> Obligations
    Tests[Test audits and isolated executions] --> Verdict[Evidence assessment]
    Obligations --> Verdict
    Verdict --> Knowledge[Versioned records and findings]
    Knowledge --> Reports[Human and structured reports]
```

The graph is a dependency model. Recursive calls, repeated state transitions and persisted values introduce cycles. Execution need not proceed in a single pass.

## Component boundaries

| Component | Owns | Must expose |
|---|---|---|
| Snapshot and discovery | Build identity, source sets, target, toolchain, classpath, profiles and generated outputs | Missing modules, untrusted execution and source changes during analysis |
| Language frontend | Syntax, references, type and method identities, compiled instructions | Provenance, ambiguities, missing mappings and source locations |
| Semantic models | Library contracts, entry points, injection, validation, database and external effects | Supported versions, assumptions and unknown effects |
| Analysis core | Flow graphs, abstract values, path refinement, summaries, dependency invalidation | Precision loss, boundaries and derivations |
| Test adapters | Selected executions, coverage, mutations and reproductions | Attribution, environment, skips and failures |
| Execution helper (Java) | Running previous and changed code with the same inputs | Inputs tried, results, exceptions, nondeterminism and blocked execution |
| Verification | Match expectations to scenarios and evidence | Uncovered obligations, contradictions and dispositions |
| Knowledge and reporting | Persisted records, comparison, explanations and queries | Freshness, missing sources and separate health summaries |

## Java frontend

**Source** preserves explanatory structure, local names, annotations, test assertions, inlined constant references and the locations of unfinished edits. Syntax resolution alone cannot disambiguate overloads or generated members.

**Compiler semantics** supply symbol identities and declared targets using the actual project classpath. Evaluate SCIP Java first. Preserve the difference between overload selection at compile time and virtual dispatch at runtime.

**Class files** supply executable instructions, exception tables, descriptors and generated behavior. Source-only annotations and original expression structure may be absent. Debug information may be missing. Generated bridge methods and lambdas can map several methods to one source region.

Link by build, module, source set, binary owner, method name and JVM descriptor, with source occurrences and compiler identities attached. Line number alone is insufficient. Track source and generated origins separately. Distinguish overloaded methods, constructors, nested classes, overrides, generics erasure and synthetic bridges. A one-to-many relationship can be correct. Leave unmatched or ambiguous links explicit.

**Build freshness** requires production and relevant test outputs for the same inputs. Include compiler options, toolchain, classpath, processors, generated sources and relevant configuration in provenance. A compatible prior successful build may supply evidence only when identity is demonstrable. After a failed build, preserve partial source analysis and isolate old outputs. A stale green verdict cannot survive.

## Shared intermediate representation

Normalize blocks, operands, literal values, assignments, arithmetic, conversions, comparisons, branches, joins, calls, field and collection operations, returns, throws, allocation and effects. Each operation retains source origin, language semantics, type, exceptional successors and any lowering assumptions. Preserve evaluation order and short-circuiting. Convert operand-stack behavior into explicit values before attempting interprocedural reasoning.

For an age comparison, represent the input, comparison, two successor conditions and respective outcomes. Preserve Java integer width and unboxing behavior. Future Ruby and TypeScript frontends must retain their own numeric, truthiness, coercion and dispatch semantics. A shared operator name cannot by itself justify identical reasoning.

## Graphs and computation

Maintain related views for call edges, control flow, value provenance, state transitions, writes and reads, test protection, expectations and invalidation. An edge carries its origin, applicability and confidence. Static possibilities, observed calls and confirmed guarantees must remain distinguishable.

Cache independently at syntax, compiler, class, summary, test, mutation and record levels. Track reverse dependencies and invalidation reasons. Evaluate Salsa for in-process computation and SQLite for restartable local data. Version model semantics and cache formats. Use stable logical identities for portability and separate content fingerprints for freshness. See [incremental analysis](incremental-analysis.md).

## Failures and distribution

Missing compiler, unsupported instruction, ambiguous generated origin, graph cycle, absent test tooling and solver timeout are distinct outcomes. Preserve successful independent work and flag affected claims. Never run arbitrary repository build logic just to display an existing report. Surface external tool prerequisites before execution. Evaluate licensing, native linkage, reproducibility, offline capability and host platform support before choosing distribution formats.

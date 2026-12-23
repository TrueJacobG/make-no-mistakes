# Technical research and candidate choices

The [MVP](../mvp-architecture.md) tests usefulness before committing to this stack. Q34 permits a thin first-party Java execution helper. Q57 prefers documented external prerequisites. Q58 sets no performance gate. Validate candidates only when the chosen product path requires them.

This chapter preserves the discovery research and its primary references. It is a design comparison. The pilot has since adopted Tree-sitter. No other candidate below was qualified against a real MNM fixture. Recheck upstream versions and compatibility before adoption.

## Java representation decision

| Criterion | Source trees | Compiler symbols | Class files |
|---|---|---|---|
| Unfinished edits and source ranges | Strong | May be incomplete | Available only for built inputs |
| Named references and declared types | Syntax available | Strong for supported compilation | Original references may be erased or inlined |
| Overloads and generics | Requires semantic resolution | Compiler-selected declarations | JVM descriptors and erased types |
| Generated behavior | Depends on generated sources | Depends on compiler integration | Compiled methods present |
| Execution semantics | Requires lowering | Partial | Explicit instructions and exception tables |
| Explaining a proposed change | Original structure and names | Precise symbol navigation | Requires mapping back to source |

Use all three. The Java language specification describes [compile-time constant substitution](https://docs.oracle.com/javase/specs/jls/se21/html/jls-13.html#jls-13.1). An untouched test referencing a maximum age constant may contain only its old literal after compilation. Preserve the source dependency. Conversely, generated methods may be missing from handwritten source. Consult the [JVM class-file specification](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html) and compare candidate decoders with [javap](https://docs.oracle.com/en/java/javase/21/docs/specs/man/javap.html).

A compiler-selected target does not prove which injected object receives a call. A transaction annotation does not prove actual interception. See [Spring proxy and self-invocation semantics](https://docs.spring.io/spring-framework/reference/data-access/transaction/declarative/annotations.html).

## Reuse candidates

| Component and source | Proposed role | Adoption risk or alternative |
|---|---|---|
| [Tree-sitter Rust bindings](https://docs.rs/tree-sitter/latest/tree_sitter/) and [Java grammar](https://docs.rs/tree-sitter-java/latest/tree_sitter_java/) | Incremental syntax, declarations, assertions and changes | Validate Java 21 features, error recovery and [native runtime](https://github.com/tree-sitter/tree-sitter/blob/master/docs/src/5-implementation.md) |
| [SCIP Java design](https://github.com/scip-code/scip-java/blob/main/docs/design.md), [build integration](https://github.com/scip-code/scip-java/blob/main/docs/getting-started.md) and [Rust reader](https://docs.rs/scip/latest/scip/) | Compiler-backed definitions and references | Verify Gradle test source sets, symbol completeness, generated origins and mapping to JVM descriptors |
| [JavacTask](https://docs.oracle.com/en/java/javase/21/docs/api/jdk.compiler/com/sun/source/util/JavacTask.html) and [Trees](https://docs.oracle.com/en/java/javase/21/docs/api/jdk.compiler/com/sun/source/util/Trees.html) | Alternative source of types and elements if indexing is insufficient | Evaluate existing adapters first. Q34 allows first-party Java only for a thin execution helper. Using these APIs in first-party analysis code would need a new decision. |
| [Ristretto class files](https://docs.rs/ristretto_classfile/latest/ristretto_classfile/) and [cafebabe](https://github.com/staktrace/cafebabe) | Decode class structures, instructions and metadata in Rust | Compare supported versions, missing attributes, failure behavior, memory and distribution |
| [petgraph](https://docs.rs/petgraph/latest/petgraph/graph/struct.Graph.html) | Graph operations | Measure memory, stable identity needs and update costs before custom storage |
| [Salsa](https://github.com/salsa-rs/salsa) | Dependency-aware incremental computation | Validate cycles and restart costs. Keep portable evidence independent. |
| [rusqlite](https://docs.rs/rusqlite/latest/rusqlite/) | Local persistent analysis index | Test migrations, crash recovery and concurrent readers |
| [Z3](https://github.com/Z3Prover/z3) and [Rust bindings](https://github.com/prove-rs/z3.rs) | Selected relational constraints and counterexamples | Check native linkage, bit widths, model fidelity, timeout handling and replay |
| [JaCoCo counters](https://www.jacoco.org/jacoco/trunk/doc/counters.html) | JVM execution evidence | Compiler-generated code, debug information and exception handling limit interpretation. Aggregate data lacks per-test attribution. |
| [PIT](https://pitest.org/quickstart/basic_concepts/) | Java mutation execution | Validate mapping, equivalent mutants, survivors and integration costs |

Additional candidates discussed include clap for CLI parsing, serde for serialization, rayon for parallel work, ignore for discovery, tracing for diagnostics and miette or ariadne for source reports. These are preliminary suggestions only.

## Existing work to study

| Research area | References | Lesson for MNM |
|---|---|---|
| Program relationships | [CodeQL](https://codeql.github.com/), [Infer](https://github.com/facebook/infer), [SootUp](https://github.com/soot-oss/SootUp) | Study queries, compositional summaries, Jimple, call graphs and lowering |
| Java models | [Spoon](https://github.com/INRIA/spoon), [Eclipse JDT](https://github.com/eclipse-jdt/eclipse.jdt.core), [Checker Framework](https://github.com/typetools/checker-framework), [SpotBugs](https://github.com/spotbugs/spotbugs) | Compare semantic coverage, type refinements and defect rules |
| Verification | [OpenJML](https://www.openjml.org/), [Dafny](https://github.com/dafny-lang/dafny), [JBMC](https://github.com/diffblue/cbmc) | Study specifications, proof obligations and bounded counterexamples |
| Test discovery | [UnitTestBot](https://github.com/UnitTestBot/UTBotJava), [DSpot](https://github.com/STAMP-project/dspot), [Diffblue](https://docs.diffblue.com/) | Explore generated examples and assertion amplification while preserving independent intent |
| Regression selection | [Ekstazi research](https://users.ece.utexas.edu/~gligoric/papers/GligoricETAL15Ekstazi.pdf), [STARTS](https://github.com/TestingResearchIllinois/starts) | Combine observed and static dependency ideas. Neither alone settles behavioral relevance. |

Reference projects do not become dependencies by appearing here. Existing tool build assumptions do not expand Gradle-only scope.

## What MNM owns

Build the correspondence among representations, behavioral IR, abstract domains, application models, scenario and obligation graph, evidence lifecycle, bidirectional audits, impact comparison and agent-facing explanations. Avoid rebuilding a compiler, general solver, JVM, mutation runner or database engine without evidence that reuse fails.

Before distribution evaluate direct and transitive licenses, notices, native linkage, external invocation versus bundling, platform compatibility and offline operation. See upstream [Ristretto](https://github.com/theseus-rs/ristretto), [SCIP Java](https://github.com/scip-code/scip-java) and [Salsa](https://github.com/salsa-rs/salsa) for candidate terms. MNM itself uses the [MIT license](../../LICENSE). Redistribution of third-party components has not been reviewed.

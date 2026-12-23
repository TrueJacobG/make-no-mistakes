# Observable behavior, comparison and grouping

Keep the original permitted observation, the comparison policy and the business interpretation separate. A policy can explain why a difference is irrelevant within one context. It must not silently erase the underlying evidence.

## What to compare

| Channel | Initial comparison | Guardrail |
|---|---|---|
| Normal return | Typed values and supported structural content | Preserve null, empty, absent and unsupported as distinct states |
| Exception | Normal versus thrown and exception type | Message is supporting evidence. Review independently if explicitly contractual. |
| Mutated inputs | Per-argument state before and after each invocation | Account for shared references and in-place changes |
| Receiver | Observable instance state before and after | Avoid invoking arbitrary getters or leaking private fields during capture |

A method returning nothing may still mutate an input. An exception can occur after partial mutation. Compare supported state on exceptional exits where possible. Record unavailable channels. Output streams, timing and dependency interaction traces are outside the default equality decision. A helper crash is not a domain exception.

Today `check` compares a returned object, and a built object passed as an argument, by a digest of all its instance fields, private ones included, without calling its methods. Equal digests mean equal field contents. An object whose fields cannot all be read, or whose classes declare other fields than before, is not compared, and the method is `inconclusive`.

A returned `List`, `Set`, `Map`, `Collection` or `Optional` is compared the same way, by what it holds and by the kind of container, so a list a caller can no longer add to is a difference. Handing out a collection the object keeps differs from handing out a copy of it. This does not hold for a collection kept in a static field.

`check` also looks at what each call leaves in the static fields of the method's class and its superclasses, constants aside. A write that differs between the versions is a difference, reported as `static_state_differs`. A write that depends on the calls before it, such as adding to a running total, cannot be compared, so the method is `inconclusive`. A final field that cannot be read, such as a compiled pattern, is not observed, and one that is not final is only seen when it is given another object. Static fields of other classes, files and output are not observed, and `mnm questions` does not ask about static fields.

## Comparison rules

| Observation | Default question |
|---|---|
| Lists with the same elements in different order | Is iteration order part of this contract? A set and ordered list need different treatment. |
| Decimal 1.0 versus 1.00 | Does scale affect serialization, display or later equality? |
| Timestamps or UUIDs vary | Is identity or a relation between values important? Can inputs be controlled? |
| Floating-point results differ | Is a domain-specific tolerance justified? Preserve special values and signed zero where relevant. |
| Different concrete classes with similar fields | Does the caller rely on type, equality or observable methods? |
| Exception message changes | Is the message a supported output or unstable diagnostic text? |

Store a confirmed comparison rule with scope, affected field or channel, authority, rationale, version and review triggers. Examples include an order-insensitive collection with multiplicities preserved or a monetary comparison requiring equal scale. Avoid global ignore rules. Show raw synthetic differences and normalized conclusions separately. Redact sensitive details before any persistence.

Repeat suspicious cases within each revision. If the same version disagrees with itself, report instability or an inconclusive comparison. Check reference stability too. A single retry cannot prove determinism. Never filter a meaningful identity or ordering change solely because values vary.

## Grouping

Group by logical operation, changed condition or source origin, affected channel, outcome family, invocation context and likely cause. Keep exceptions from different failure points separate. Confidence in a shared cause must be visible. Allow splitting an incorrect group and expanding it to individual witnesses. Preserve counts and input provenance.

For a threshold change from 100 to 150, thousands of sampled differences can support one actionable finding. Show the smallest reproducible example, sample count, observed extrema, suspected condition, affected tests and gaps. Do not claim every value in the interval differs without proof. Disjoint observed ranges and unsampled interiors need separate explanation.

Use stable group IDs for triage. The benchmark scores distinct actionable findings after consistent grouping. Keep raw witness counts and a record of what grouping or agent filtering removed. See [methodology](benchmark-methodology.md).

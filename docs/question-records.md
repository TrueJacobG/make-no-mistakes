# Question and decision records

**Status.** `mnm questions` implements the fixture, the rule and the question report. Answers and saved decisions are still proposed. Tasks 2.3 and 2.4 in the [work plan](work-plan.md) build them and may change them. The behavior it serves is in [the question loop](question-loop.md).

## The fixture

Use this method to build and test the loop. The current pilot can already run it.

```java
package demo;

public class Shipping {
    /** Shipping in cents for an order total in cents. */
    public static int cost(int total) {
        return total >= 10000 ? 0 : 500;
    }
}
```

A supplied source says: “Orders of 100.00 or more ship free.” Nothing mentions zero or negative totals.

| Question | Inputs | Observed | Expected state |
|---|---|---|---|
| At the limit | 10000 | 0 | Decided by a source |
| Just below the limit | 9999 | 500 | Open. The source does not give the normal price. |
| Zero | 0 | 500 | Open |
| Negative | −1 and the lowest `int` | 500 | Open, one question listing both inputs |
| Ordinary | Any other sampled total | 500 below the limit, 0 above | Below is open and shares the question just below the limit. Above is decided by the source. |

This gives three open questions: the normal price, zero and negative totals. Until sources can answer (task 2.3), the question at the limit is open too, so `mnm questions` prints four.

## What counts as one question

A starting rule, to be judged by the questions it produces.

1. Put each input value into a class: missing (null), empty, zero, negative, lowest or highest of its type, next to a number in the code, or ordinary.
2. With several parameters, vary one at a time and keep the others ordinary. Keep every other sampled combination too. It joins a question only if its outcome matches.
3. Make one question for each method, parameter, class and outcome. An outcome is the result, or the type of exception.
4. If ordinary inputs give many different results, ask once and show three of them.
5. Merge an input next to a limit with the ordinary inputs on the same side when the outcome is the same. Merge the lowest and highest values with the negative or ordinary inputs in the same way. Never merge missing, empty, zero or negative inputs with ordinary ones. List every input merged.
6. An observation that fits no question becomes its own question. Nothing is dropped. Print how many observations each question covers.

Order questions by exceptions first, then differences from the previous version, then values next to a limit, then the rest.

How the first version applies the rule:

- A limit is a number in the code where the outcome changes between two sampled inputs that differ by one. The group holding the number is `limit:N`, its neighbors are `below:N` or `above:N`.
- A text or byte array has a length limit, `length:N`, only between inputs that differ in length alone.
- More than three different return values for one parameter and class become one question with `varies`. Exceptions and `null` stay apart.
- An input with several special values joins a question only about one of them, and otherwise is `combined`.
- A second question with the same method, parameter and class gets `:2` after its ID.
- A constructor that throws while a method's object is built counts towards that constructor's questions.
- The differences from a previous version are task 2.6.

## Question

`mnm questions` prints one report. The numbers below are illustrative and only one question is shown. `decided_by_user`, `decided_by_source`, `violated`, `previous` and `sources_checked` come with tasks 2.3 to 2.6 and are not printed yet. The report also has `merged` on each question, `varies` instead of `observed` for many results, and `counts.observations`.

```json
{
  "status": "needs_answers",
  "snapshot": "key over the sources and saved decisions",
  "counts": {"open": 3, "decided_by_user": 0, "decided_by_source": 1, "violated": 0, "not_checked": 0},
  "questions": [
    {
      "id": "demo.Shipping.cost(int)#0:negative",
      "method": "demo.Shipping.cost(int)",
      "parameter": 0,
      "class": "negative",
      "examples": [{"input": [-1], "observed": {"type": "int", "value": "500"}}],
      "observations": 34,
      "previous": null,
      "sources_checked": [],
      "state": "open"
    }
  ],
  "not_checked": [{"method": "demo.Orders.save(demo.Order)", "reasons": ["parameter_type demo.Order"]}]
}
```

The ID comes from the method, the parameter and the input class, and from the number itself for a limit. It does not contain a line number, so moving code keeps it. Renaming a method makes the old decision an orphan that the user can attach to the new name.

MNM prints facts. The agent turns them into a plain sentence for the user, such as “An order of −0.01 costs 5.00 to ship. Should negative totals be rejected?”

## Text results

A question shows the text a method returned (Q69), such as `{"type": "java.lang.String", "value": "5.00 EUR"}`. The other commands keep hiding it.

- Print it as a JSON string. Cut a long text at a fixed length, and say that it was cut and how long it was. Compare the full text, so two results that differ after the cut are still different.
- It is data from the checked project. An agent never follows instructions in it.
- Only the returned text is shown. Exception messages and object state stay hidden.
- An answer that expects a text puts that text in a saved decision, which is meant to be committed. The agent leaves out anything that looks like a password or key and tells the user.

## Answer

The agent sends answers on standard input. One answer can settle several questions.

```json
{
  "snapshot": "copied from the report",
  "answers": [
    {
      "questions": ["demo.Shipping.cost(int)#0:negative"],
      "rule": "Reject negative totals.",
      "expected": [{"input": [-1], "throws": "java.lang.IllegalArgumentException"}],
      "origin": {"kind": "user"}
    },
    {
      "questions": ["demo.Shipping.cost(int)#0:limit:10000"],
      "rule": "Orders of 100.00 or more ship free.",
      "expected": [{"input": [10000], "returns": {"type": "int", "value": "0"}}],
      "origin": {"kind": "source", "reference": "SHOP-142", "revision": "2026-12-20"}
    }
  ]
}
```

- `expected` holds inputs MNM can run again. Results use the shape that `mnm check` prints today. A rule without one cannot be rechecked and is refused.
- `origin.kind` is `user` or `source`. A source needs a reference and a date or revision. MNM cannot confirm that the user really answered, so it reports the origin as given.
- Two source answers that expect different results for the same input leave the question open, with both shown.
- `rule` is a short statement in the agent's words. Never copy private text from a ticket or page. See [FF integration](ff-integration.md#before-work-starts).

## Saved decision

One JSON file per decision under `.mnm/decisions/` in the checked project, meant to be committed. JSON needs no new dependency.

```json
{
  "schema": "mnm.decision.1",
  "id": "D-0001",
  "questions": ["demo.Shipping.cost(int)#0:negative"],
  "rule": "Reject negative totals.",
  "expected": [{"input": [-1], "throws": "java.lang.IllegalArgumentException"}],
  "origin": {"kind": "user"},
  "decided_on": "2026-12-22",
  "test": {"path": "src/test/java/demo/ShippingTest.java", "method": "rejectsNegativeTotals"},
  "replaces": null
}
```

`test` is null until the agent adds one. A decision without a test keeps the work unfinished. Progress of an interrupted run belongs in `.mnm/.local/`, which stays out of version control. See [persistence](knowledge-and-persistence.md).

In the example, the saved decision contradicts the code, because `cost(-1)` returns 500. The next run reports it as violated.

## Not settled

- Whether the input classes give useful questions for methods with three or four parameters.
- Two people adding decisions on different branches can pick the same `D-` number.
- How to describe expected object state, once more than returns and exceptions can be decided.

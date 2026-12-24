# Question and decision records

**Status.** `mnm questions` implements the fixture, the rule, the question report, answers and saved decisions. Each run also checks the decisions against the code. `--protection` checks the test a decision names, and `--changes` asks about a branch. The behavior it serves is in [the question loop](question-loop.md).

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

This gives three open questions: the normal price, zero and negative totals. `mnm questions` does not read sources itself, so it prints four until the agent answers the question at the limit from the source.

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
- An object argument is written as its class and what its constructor got: `{"object":"demo.Money","arguments":[100]}`. A call whose argument could not be built is left out, because the method never ran.
- A returned object is one outcome for each different value. Many different values for one class of input become one question with `varies`.
- Differences from a previous version are asked about only with [`--changes`](#questions-for-a-branch).

## Question

`mnm questions` prints one report. The numbers below are illustrative and only one question is shown. The report also has `merged` on each question, `varies` instead of `observed` for many results, and `counts.observations`.

`questions` holds the open ones. Settled ones move to `decided_by_user` or `decided_by_source`, each with the IDs in `decisions`, and `decisions` lists every decision in force. Each decision in `decisions` has a `check` with a state, which is `satisfied`, `violated` or `not_checked`. A decision that is overruled is not checked. `violated` lists the decisions the code contradicts, each with its examples: the input, what was expected and what was observed. `decisions_not_checked` lists the ones MNM could not run again, each with a reason: the method was not observed (gone, renamed or not run), it takes other parameter types, or the input was not produced in this run. A question whose decision is in either list is not in `decided_by_user` or `decided_by_source`, because it is not decided. `status` is `violated` if any decision is, otherwise `needs_answers` while a question is open, otherwise `decisions_not_checked` if any could not be run, otherwise `decisions_hold`. A plain example is only checked on inputs the exploration observed. An example with [earlier calls](#earlier-calls) is run as written.

```json
{
  "status": "needs_answers",
  "snapshot": "key over the sources and saved decisions",
  "counts": {"open": 3, "decided_by_user": 0, "decided_by_source": 1, "violated": 0, "decisions_not_checked": 0, "not_checked": 0},
  "questions": [
    {
      "id": "demo.Shipping.cost(int)#0:negative",
      "method": "demo.Shipping.cost(int)",
      "parameter": 0,
      "class": "negative",
      "examples": [{"input": [-1], "observed": {"type": "int", "value": "500"}}],
      "observations": 34,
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
- Only returned values are shown. Exception messages and the state a call leaves in an object stay hidden.
- An answer that expects a text puts that text in a saved decision, which is meant to be committed. The agent leaves out anything that looks like a password or key and tells the user.

## Returned values

A question about a method that returns an object, list, set or optional shows what the value holds (Q78). Its type is `object`, whatever it is:

```json
{"type":"object","value":{"object":"demo.Claim","fields":{"status":"PENDING","cents":50000}}}
```

- An object is its class and every field, private ones included, read without calling its methods. A list is `{"list":[...]}`, a set is `{"set":[...]}` and an optional is `{"optional":...}`, with `null` when it is empty. Numbers and true or false are written as they are. Text, enum constants, `BigDecimal`, dates, `NaN` and the infinities are JSON strings.
- A set has no order. A field that is a whole floating point number is written without its fraction.
- Two calls that hold the same are the same result here. A difference in kind alone, such as a list that can no longer be added to, is not asked about. `mnm check` sees it.
- Not stated: maps, arrays, a JDK class other than those above, a lambda, an inner class, a value that holds itself, and anything whose text is over 512 characters. The method is then listed in `not_checked`. When only some calls return such a value, the other calls are still asked about.
- The text rules above apply. The values are data from the checked project, and `mnm check` does not write them out.

## Answer

The agent sends answers on standard input to `mnm questions --answer`. One answer can settle several questions of one method.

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

- `expected` holds inputs MNM can run again. An input lists every value, the constructor's first. Results use the shape the report shows: `returns` has the type and the value, and `throws` is the full class name. An [object's value](#returned-values) is the whole value, every field of it. MNM refuses a type or text Java could not print, a class name without its package, and an enum constant the type does not have. A text the report cut must be given whole. A result holding half of a character pair shows a stand-in sign and its code units in `utf16`; copy both. A rule without an input cannot be rechecked and is refused.
- Each question an answer settles needs at least one of its own inputs in `expected`. An example about one input says nothing about another question, and an ID ending in `:2` can move to other behavior when the code changes.
- `origin.kind` is `user` or `source`. A source needs a `reference` and a `revision`, which can be a date. MNM cannot confirm that the user really answered, so it reports the origin as given.
- Decisions that expect different results for the same input are compared, input by input. The user wins over a source, and the source decision is marked `overruled`. Two sources that differ on an input the user did not decide, or two user answers, are both shown as `disputed`. Every question covering that input stays open until one of them is replaced.
- A decision settles a question only while the method takes the same types. Adding an enum constant changes nothing.
- `replaces` names an earlier decision, which stays on disk and stops counting. Only a user answer replaces a user decision. The new decision is about the same method. The user may also move a decision of a method that no longer has questions, for example after a rename.
- A bad answer, an unknown key, or a `snapshot` from before a change to the code or the decisions saves nothing. The reply names the reason.
- `rule` is a short statement in the agent's words. Never copy private text from a ticket or page. See [FF integration](later/ff-integration.md#before-work-starts).

## Earlier calls

Some behavior needs a few calls first: there is nothing to delete in a new comment thread (Q79). An example can say which.

```json
{
  "method": "demo.Comments.delete(demo.Comments$User,java.lang.String)",
  "rule": "A member deletes only their own comments.",
  "expected": [{
    "before": [{"method": "post", "input": [{"object": "demo.Comments$User", "arguments": ["a", "MEMBER"]}, "hi"]}],
    "input": [{"object": "demo.Comments$User", "arguments": ["b", "MEMBER"]}, {"from": 0, "field": "id"}],
    "returns": {"type": "enum", "value": "demo.Comments$Answer.FORBIDDEN"}
  }],
  "origin": {"kind": "user"}
}
```

- The method must be an instance method MNM can call. An enum constant cannot have earlier calls.
- `before` lists up to 32 public methods, called in order on the same new object. `"on": 0` calls one on the object given as the constructor's first argument instead, and `"on": {"from": 0}` on what the first earlier call returned (Q80). A method name is enough unless two methods take the values; then give the types, as in `"add(demo.Dinner)"`.
- `{"from": 0}` is what the first earlier call returned, and `{"from": 0, "field": "id"}` is a field of it. An `Optional` is opened. Only values after the constructor's can use them.
- An answer that names no question gives a `method` instead, and every example in it has `before`. An answer to a question can add such examples, and still needs one plain input of each question it names.
- Each scenario is run twice, in two orders. A new one that cannot be run is refused with the reason, so a mistake is not saved. A saved one that cannot be run any more, for example because an earlier call now throws or it answers differently each time, is listed in `decisions_not_checked`.
- [MNM also makes scenarios up](#questions-mnm-makes-up) and asks about them. `--protection` does not judge a decision with earlier calls.

### What a call changed

A scenario also sees what the call it is about changed, so a method that returns nothing can be decided. An example states it with `changes`:

```json
{"before": [{"method": "add", "input": ["b1"]}], "input": ["b1"], "returns": {"type": "void", "value": ""},
 "changes": [{"field": "books[\"b1\"].lent", "from": false, "to": true}]}
```

- A change is in a field of the object the call goes to, or in an argument, named `@0`, `@1` and so on by its place in `input`. `cents["a"]` is a map entry and `loans[0]` a place in a list or array. A value that appeared has no `from`, and one that went away has no `to`. A list whose length changed, or a set, is shown whole.
- Values are written as [returned values](#returned-values) are, and here also maps, as `{"map":[[key,value]]}`, arrays and atomic numbers. What earlier calls changed is not included.
- `changes` is the whole list: the decision is violated by one more, one less or another value. `[]` says the call changes nothing. Without `changes`, only the result is decided. With it, `before` may be empty, for a call on a new object.
- `unread` names the fields and arguments that hold something MNM cannot write, such as a lambda or a JDK object, or that changed too much to show. A change inside them is not seen. Static fields are not shown.

### Questions MNM makes up

`mnm questions` also makes scenarios itself, for instance methods. A question about one has the class `after_calls`:

```json
{"id": "demo.Comments.delete(demo.Comments$User,java.lang.String)#calls:1f0c9a2b7d3e4c51",
 "method": "demo.Comments.delete(demo.Comments$User,java.lang.String)",
 "class": "after_calls",
 "examples": [{
   "before": [{"method": "post", "input": [{"object": "demo.Comments$User", "arguments": ["a", "MEMBER"]}, "b"]}],
   "input": [{"object": "demo.Comments$User", "arguments": ["b", "MODERATOR"]}, {"from": 0, "field": "id"}],
   "returns": {"type": "enum", "value": "demo.Comments$Answer.DELETED"},
   "changes": [{"field": "all", "from": {"list": [{"object": "demo.Comments$Comment", "fields": {"id": "c1", "author": "a"}}]}, "to": {"list": []}}]
 }],
 "observations": 10, "state": "open"}
```

An example is what an answer needs: copy it into `expected`, without `unread`.

- Each method gets up to 96 scenarios, some with no earlier call and the rest with one to four. Earlier calls are public methods of the same class, of a class its constructor takes, or of a class that one of those returns, called on what it returned. MNM must be able to construct that class too. `equals`, `hashCode` and `toString` are left out.
- Values come from a small pool, so that they meet: two texts, now and then the name of an enum constant of the project, a few numbers including those in the code, the enum constants and times close together. Often a value is one an earlier call returned, or a field of it.
- An earlier call that changed no field is taken out, unless something uses what it returned, and the shorter scenario is run again. Every scenario shown was run exactly as written.
- One question covers one method and one outcome: what the call returns or throws, and which fields change and how. Numbers count by their sign, a text as empty or not, a list, set or map by whether it grew or shrank, and constants and true or false as they are. It shows up to four examples whose values relate differently, shortest first.
- An outcome that a call on a new object also reaches is not asked about again, except what a method that returns nothing changes.
- One method of each class is tried first. When no earlier call changes anything for it, as in a value class, the rest of the class is not tried.

The report's `scenarios` says how many ran, how many never reached the call because the constructor, a value or an earlier call threw, how many answered differently in the other order and how many returned a value that cannot be written. It names the methods only asked about on a new object, and under `failed` the ones whose scenarios could not be run. Random calls miss long paths, so a state that no scenario reached was not looked at. A branch [compares scenarios](#scenarios-on-a-branch) too.

## Saved decision

One JSON file per decision under `.mnm/decisions/` in the checked project, meant to be committed. JSON needs no new dependency.

```json
{
  "schema": "mnm.decision.1",
  "id": "D-0001",
  "method": "demo.Shipping.cost(int)",
  "parameters": ["int"],
  "constructor_parameters": 0,
  "questions": ["demo.Shipping.cost(int)#0:negative"],
  "rule": "Reject negative totals.",
  "expected": [{"input": [-1], "throws": "java.lang.IllegalArgumentException"}],
  "origin": {"kind": "user"},
  "decided_on": "2026-12-22",
  "test": {"path": "src/test/java/demo/ShippingTest.java", "method": "rejectsNegativeTotals"},
  "replaces": null
}
```

`decided_on` is the date in UTC. `test` is null until the agent adds one by hand. A decision without a test keeps the work unfinished. A file in the folder that MNM cannot read stops the run, so no decision goes unnoticed. So does an unknown key, or a `replaces` that names no earlier decision or one it may not replace. There is room for 1,024 decisions. A decision that matches no current question is listed as `orphaned`, unless it names none. Such a decision has an empty `questions`. `--fetch` leaves `.mnm` out of the copy of the project, so saving an answer does not start the exploration again.

In the example, the saved decision contradicts the code, because `cost(-1)` returns 500. The next run reports it as violated, with 500 as the observed result.

## Protecting tests

The agent writes the test, then names it in the saved decision as `"test": {"path": ..., "method": ...}`. The path is under `src/test/java/`. `mnm questions --protection` checks each decision that the code satisfies:

1. Run the named JUnit method alone on the code as it is. It has to run once and pass.
2. Change one comparison or arithmetic operator in the decided method, in a disposable copy of the project. At most 8 operators, comparisons first.
3. Explore the copy, to see whether the change alters what the decision expects.
4. If it does, the named test has to fail on that copy.
5. An operator can change many results at once. So for each expected input, the method is also changed to give another result at that input only, and the test has to fail on each. This is how a test that asserts only at 50 is told from one that asserts at 100.

Every run of the test is done twice, and both have to agree.

Each decision gets `protection`, and the report counts them by state. The working copy and the tests are never edited.

| State | Means |
|---|---|
| `protecting` | Every change was judged, and the test failed on each that altered a decided result, including one for each expected input alone. |
| `not_protecting` | A change altered a decided result and the test still passed. |
| `unconfirmed` | No operator change alters the decided result, the method has no operator to change, or MNM cannot change one expected input alone. That happens with constructor arguments, `ByteBuffer` parameters, `void` returns and returned objects. |
| `failing` | The test does not pass on the code as it is. |
| `not_checked` | MNM could not run it, with a reason. The decision may also not be satisfied by the code. |
| `no_test` | The decision names no test. |

An overruled or disputed decision is left out. MNM does not check why the test failed, so a test can be reported for failing on a part of the change it did not mean to assert. Only the decided method is changed, not constants and not other methods it calls. The copies are made in the system's temporary folder, without files that look like secrets. Each operator change explores the whole project again, so this is slow. It needs a single root module with no outside libraries, and `MNM_JUNIT5_JAR` for JUnit 5.

## Questions for a branch

`mnm questions --changes` asks about what the branch changed. It picks the reference the way [`mnm check`](commands.md#how-mnm-check-works) does, and `--base REF` names one. Both versions run on the same inputs, built around every number in either, so behavior that hung on a removed number is still seen.

- A method that answers differently gets a question with `"class": "changed"`. Its id ends with a digest of what moved, so an answer never covers a later change. It shows what each example gave `before` and gives now, and asks whether that was intended. Values that changed make one question for the method. Starting or stopping to throw, or to return nothing, makes a question of its own for each way.
- A caller nobody edited is asked about like any other method, in any module.
- A new method gets the same questions as in a full run.
- Questions the branch did not raise are listed in `older_questions` and counted in `counts.older_open`. They do not change the status.

### Scenarios on a branch

The [scenarios MNM makes up](#questions-mnm-makes-up) run on both versions too, as `--changes` comes to them: every one that reached its call on the current version, also the longer ones that would be shortened for a question. One that answers or changes something else on the reference gets a `changed` question. Its examples state what the current version does, with `was` for what the reference did:

```json
{"before": [{"method": "post", "input": [{"object": "demo.Comments$User", "arguments": ["b", "MEMBER"]}, "b"]}],
 "input": [{"object": "demo.Comments$User", "arguments": ["a", "MEMBER"]}, {"from": 0, "field": "id"}],
 "returns": {"type": "enum", "value": "demo.Comments$Answer.DELETED"},
 "changes": [],
 "was": {"returns": {"type": "enum", "value": "demo.Comments$Answer.FORBIDDEN"}, "changes": []}}
```

An answer leaves `was` out. A change to one method also shows through the calls after it, so a `post` after a `delete` can be asked about as well. Questions seen after fewer calls come first. When the branch adds or removes a number, both versions' numbers are used, so an example can differ from a full run's. Classes where no earlier call changes anything are tried here too.

`scenarios.not_compared` counts the ones that could not be set side by side, for example because an earlier call is new or throws on the reference. Any of those makes the status at best `inconclusive`.

The status is `no_change_observed` or `decisions_hold` only when nothing went unseen. Otherwise it is `inconclusive`, and `unseen` says why:

- no target branch is known, because there is no `--base` and no `origin/HEAD`
- there is no reference, or no method could be compared
- changed code was not observed (`unverified_changes`, `unverified_files`, `unverified_modules`)
- a method could not be compared (`not_compared`), or was removed (`removed`)
- a changed instance method or constructor has object state that is not all looked at here (`state_not_compared`), only what scenarios changed; use `mnm check` for that
- some calls after earlier calls could not be compared
- some code did not compile or run, or numbers were left out (`uncompiled_on_reference`, `not_checked`)

A branch runs the code up to three times, and keeps each run's progress apart. A change question has its own id, so after the merge a full run lists that decision as `orphaned`, and still checks it. An example whose input a full run does not make is reported there as not checked.

## Not settled

- Whether the input classes give useful questions for methods with three or four parameters.
- Two people adding decisions on different branches can pick the same `D-` number.
- How to describe expected object state, once more than returns and exceptions can be decided.

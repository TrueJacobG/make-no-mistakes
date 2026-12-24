# Calls before the question

**Status.** Accepted on 2026-12-23 (Q79). All four [steps](#steps) are built: an answer can [state earlier calls](question-records.md#earlier-calls) and [what the last one changes](question-records.md#what-a-call-changed), a saved decision runs them again, `mnm questions` [makes scenarios up](question-records.md#questions-mnm-makes-up), and a branch [compares them](question-records.md#scenarios-on-a-branch). The [stop rule](#what-it-means-for-the-study) is not checked yet.

## The problem

`mnm questions` calls one method on a new object. A new comment thread is empty, so `delete` can only answer `NOT_FOUND`. A new ticket was never resolved, so `reopen` shows nothing.

In a [dry run](work-plan.md#29-run-the-question-study), the ten study builds got questions on the ticket's method in nine cases. In most of them those questions cannot show the ticket's rule, mostly because the object is empty.

## What a question would show

```text
Before   post(User("a", MEMBER), "hi", 12:00)       returned a comment with id "c1"
Call     delete(User("b", MEMBER), "c1", 12:05)
Gives    DELETED
Changes  comments[0].removed: false → true
```

The agent turns that into: “A member can delete another member's comment. Is that intended?”

## How it works

A **scenario** is an object, a few earlier calls and then the call that is asked about.

1. **Earlier calls** go to the object, or to an object it was given, such as the book of dinners a bill splitter reads. At most four, using public methods of those classes.
2. **Values meet.** One scenario draws from a small pool: two ids, every enum constant, a few times close together, and numbers from the code. What an earlier call returned, or a field of it, can be an argument, such as the id of the comment just posted.
3. **Only calls that matter are kept.** An earlier call that changes no field is dropped. MNM already takes the digests this needs. A scenario whose earlier call throws is dropped and counted.
4. **What is observed** is the result or exception, and the fields that changed. This needs maps in written values, which [returned values](question-records.md#returned-values) do not have yet.
5. **One question** covers a method and the outcome: the result, and which fields change and how. It shows the shortest scenarios that give it. The design first grouped by the names of the earlier calls too, which would have asked the same thing once for every order of calls.
6. **A branch** runs the same scenarios on both versions and asks where they differ. This is what the study needs most.
7. **An answer** names the calls and the expected result and changes. A saved decision runs exactly that scenario again, so it no longer depends on what was sampled.

A saved example extends today's `expected` entry:

```json
{
  "before": [{"method": "post", "input": [{"object": "demo.User", "arguments": ["a", "MEMBER"]}, "hi", "2026-01-15T12:00:00Z"]}],
  "input": [{"object": "demo.User", "arguments": ["b", "MEMBER"]}, {"from": 0, "field": "id"}, "2026-01-15T12:05:00Z"],
  "returns": {"type": "enum", "value": "demo.DeleteResult.DELETED"}
}
```

## What stays the same

- No new types. Rust plans the scenarios, and Java only runs a list of calls (Q34).
- The same [isolation](execution-isolation.md). An earlier call is a public method of the project, like the ones MNM already runs.
- Every scenario is run twice in opposite orders. One that answers differently, for example through a random id, is left out and counted.
- `mnm check` does not change. `--protection` cannot judge a decision with earlier calls, and says so.

## What the report must admit

It says how many scenarios ran and how many were dropped. It lists a method that was only asked about on a new object. States that no scenario reached were not looked at.

## Limits

- Random calls miss long paths. A small pool keeps paths short: a class with room for two fills after two calls, one with room for twenty does not.
- There will be more questions, and every open one is shown (Q62). The number per method has to be measured.
- A program that reads the clock or draws random numbers gives scenarios that are left out.

## Not solved by this

- Values that do not differ where a rule needs them to. In the dry run every date in the late fee build was the same day, so the fee was always zero. Earlier calls help only when a call creates the object, such as `lend` before `giveBack`.
- Text the program recognizes, such as a promo code. MNM does not try text from the code. That is a separate small change.
- A method with more than four parameters. Also separate.

## The other way

The agent has read the ticket and the code, so it could write the scenarios, and MNM would only run and vary them. That is much less to build and it reaches long paths. But then whoever wrote the code chooses what gets looked at, which is the blind spot MNM exists for.

MNM generates scenarios. The first step below also takes hand-written ones, so both are possible.

## Steps

Each is one pull request.

1. Run a list of calls. An answer can state it, and a saved decision runs it again.
2. Show the fields that changed, including maps.
3. Generate scenarios and group them into questions.
4. Compare the same scenarios across a branch.

Together this is more work than the object, list and returned value changes combined.

## What it means for the study

- It is another exception to Q75, which stops new support before the study. It would be recorded as a new decision.
- MNM would be shaped by what the ten built cases showed, so they become examples to develop against. The study gets new cases, which the user approves and fresh sessions build.
- A stop rule, checked without the answer key: on the ten old builds, the questions show the ticket's rule at work in at least six. If they do not, report that and do not write new cases.

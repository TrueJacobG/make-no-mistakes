# Calls before the question

**Status.** Accepted on 2026-12-23 (Q79). All four [steps](#steps) are built: an answer can [state earlier calls](question-records.md#earlier-calls) and [what the last one changes](question-records.md#what-a-call-changed), a saved decision runs them again, `mnm questions` [makes scenarios up](question-records.md#questions-mnm-makes-up), and a branch [compares them](question-records.md#scenarios-on-a-branch). The [stop rule was checked](#the-stop-rule-checked) and **failed**: five of ten, not six. After [three additions](#after-the-stop-rule) (Q80) the [second check](#the-second-check) **passed**: seven of ten. MNM was changed against these builds in between, so this is weaker evidence than a first pass.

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

1. **Earlier calls** go to the object, to an object it was given, such as the book of dinners a bill splitter reads, or to an object an earlier call returned (Q80). At most four, using public methods of those classes.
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
- Text the program recognizes, such as a promo code. MNM does not try text from the code. That is a separate small change. Names of enum constants are now tried (Q80), text literals still are not.
- A method with more than four parameters. Also separate. Up to eight are now run (Q80).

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

## The stop rule, checked

Checked on 2026-12-24 at commit `ffcbc8a`, with a release build of `mnm questions --changes` on a copy of each build. It took 45 seconds to 5.5 minutes a build. What counts for each ticket was written down before any report was read. The answer key was not opened. One agent did the judging.

| Build | Rule shown | What a question shows, or why none does |
| --- | --- | --- |
| `bill-split` | Yes | A dinner split into shares, and one refused because nobody is on it. |
| `class-waitlist` | Yes, barely | A waitlist joined, only in a class with no spots at all. No cancellation moves anyone up. |
| `comment-removal` | Yes | A comment deleted by a moderator, and refused deletes. |
| `late-fees` | Yes | A fee above 0, also capped at the book's price. |
| `plan-change` | Yes, once | One downgrade that waits for renewal. No upgrade is charged. |
| `expense-limits` | No | `ClaimBook.file` takes five values, more than MNM runs. |
| `promo-codes` | No | No discount. The codes are enum constant names, and MNM takes no text from the source. |
| `ticket-reopen` | No | No reply to a resolved ticket. Resolving needs a call on a returned ticket, and MNM calls only the object and what its constructor takes. |
| `leaderboard` | No | Never two players or a sum. Random calls did not line up. |
| `offboarding` | No | No document moves. The accounts, roles and owner did not line up. |

The reports hold 56 to 276 questions each, so a rule that shows is also easy to miss. The reports are not committed.

## After the stop rule

The user chose to add three things and to check the same ten builds once more (Q80):

- Names of enum constants as text, so that a promo code can be typed. Built.
- Calls on an object that an earlier call returned, so that a ticket just opened can be resolved. Built.
- Methods of up to eight values, so that a claim with five can be filed. Built.

A pass would be weaker evidence, since MNM is now changed against these builds.

## The second check

Checked on 2026-12-24 at commit `376d3e0`, with the same command, the same builds and the same rules for what counts. It took 1 to 4 minutes a build. The answer key was not opened. The same agent did the judging.

| Build | First | Second | What a question shows, or why none does |
| --- | --- | --- | --- |
| `bill-split` | Yes | Yes | A dinner split into shares. |
| `class-waitlist` | Yes, barely | Yes, barely | As before, a waitlist joined only in a class with no spots. |
| `comment-removal` | Yes | Yes | A comment deleted by a moderator, and refused deletes. |
| `late-fees` | Yes | Yes | A fee above 0, capped at the book's price. |
| `plan-change` | Yes, once | Yes, once | One downgrade that waits for renewal. No upgrade is charged. |
| `expense-limits` | No | Yes | A claim of 1,000,000 that now waits instead of being approved. |
| `ticket-reopen` | No | Yes | A customer's reply to a resolved ticket opens it again. |
| `promo-codes` | No | No | The codes are typed, but no question shows a discount. |
| `leaderboard` | No | No | Never two players or a sum. |
| `offboarding` | No | No | No document moves. |

Seven of ten, so the rule is met. It would still be met, with six, without the barest of them. It would not be met without both `class-waitlist` and `plan-change`.

The reports hold 56 to 353 questions each, more than before at the top. A rule that shows is still easy to miss, and the stop rule does not measure that.

In `promo-codes` a likely reason is that a discount reached with no earlier call is left to the single calls, and those never paired a code with a cart that costs something. This has not been verified.

New study cases are the next step, and the user approves them first (Q79).

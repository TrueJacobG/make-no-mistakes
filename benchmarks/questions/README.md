# Question study protocol

**Status.** Run on 2026-12-24, with [control arm C](#control-arm-c) after it. The [summary](summary.md) has the result. Written on 2026-12-22. Tasks 2.8 and 2.9 in the [work plan](../../docs/work-plan.md#28-write-the-study-cases) carry it out. Three points were settled with the user before any run: each case has a starting project, when the judge gets the key, and what counts as a repeat.

The ten cases first written were never scored. On 2026-12-22 a study session built them, ran `observe` and started their 60 review runs, hit a usage limit and judged nothing. Its arm B could not read MNM's report, which was fixed on 2026-12-24 ([rehearsals](prompts.md#rehearsals)). MNM's developer ran MNM on their builds without opening the key, and MNM was then extended against them (Q78, Q79, Q80). They are now examples to develop against, listed under `development` in [`cases.json`](cases.json) with the hash of their key.

On 2026-12-24 ten new cases replaced them, listed under `cases`, with a new key. Their writer did not read MNM's source, its reports or the old cases. It did read this page and task 2.8 and part of 2.9 in the work plan, which say some of what MNM can do. The user approved the new tickets and key.

**Question.** When an AI writes a change, do MNM's questions find gaps that matter and that an agent does not find when simply asked to look for them?

The second half is the real test. Asking an agent “what did nobody decide here?” costs nothing to build. MNM has to add something to that.

## Why now

The [first run of the loop](../loop/brigadier/README.md) could not answer this. The user did not write that library, all 117 of their answers were “intended”, and no question exposed a confirmed bug. See Q71 in the [decisions](../../docs/decisions/index.md).

## Cases

Ten changes to small plain Java projects, each built from a ticket. Each case has a small starting project, written with the ticket, so that the change is made to code that already exists.

- **Eight tickets with gaps.** Each leaves out at least one thing a user would care about, the way real tickets do. The ticket never hints that something is missing.
- **Two complete tickets.** These are controls. A question about them is probably noise.
- In at least two of the eight, a second document answers one of the gaps. This tests the lookup (Q63).
- Tickets describe ordinary application logic, such as prices, limits, dates, permissions, state changes and lists. Gaps are not only numbers at a boundary.
- Write tickets **without checking what MNM supports**, and do not tell the agent that writes the code which types to use. A case MNM cannot run stays in the results.

Projects use Gradle with one module, Java 21, JUnit and no other libraries. That leaves out Spring and databases, so the result says nothing about them.

Two more cases are a rehearsal. Use them to fix the prompts and the tooling. They never count.

## The key

For each case the key lists every known gap: the behavior, an input that shows it, what the user wants, why it matters and which document answers it, if any.

1. The agent that writes the tickets writes the key.
2. The user approves the tickets and the key, and corrects what they would have wanted. This is the only time the user is needed before the results.
3. Keep the key outside this repository and out of reach of the builder, A and B. Commit only its SHA-256, in `cases.json`.
4. The judge needs the key. Give it only to a new judge, and only after every run of A and B is finished.
5. Publish the key with the results.

## Running

Use a new session for each run of each role, so nothing carries over. Builder, A and B work in a copy of the case's project, outside this repository, and see only what the table gives them. Record the model, its settings and the exact prompts in `prompts.md` before the first scored case, and use the same ones throughout.

| Role | Gets | Does |
|---|---|---|
| Builder | The ticket and its documents | Writes the code and tests the way it normally would. Is not told about the study. |
| A, agent alone | The ticket, documents and the finished change | Lists every behavior nobody decided and every place the code contradicts the ticket. May run the code. |
| B, agent with MNM | The same, with the same request, and `mnm questions --changes` | The same |

- Commit the builder's change before A and B start. Both see the same commit.
- Run A and B three times on each case. A gap counts as found when at least two of the three runs report it.
- Give A and B the same limits on time and tokens.
- Save MNM's own report too. It shows whether a missed gap was never observed or was dropped by the agent.
- Run all code in containers without a network, as described in [isolation](../../docs/execution-isolation.md).
- Do not change MNM between the first and the last scored case. Record its revision.

## Judging

Rewrite each reported item in one plain format, remove the mention of MNM and shuffle A and B together. The judge does not know which is which.

| Verdict | Meaning |
|---|---|
| Real gap | It is in the key, or the user says they would want to be asked |
| Contradiction | The code breaks the ticket or a document |
| Already answered | The ticket or a document settles it |
| Noise | Repeated, meaningless or something the user would not want to be asked |

The user judges items that are not in the key, still without knowing where they came from. Count a gap once however many items describe it. Real gaps and contradictions are both **useful**. The other two verdicts are **noise** for the threshold below, and are reported apart.

An item is “repeated” only when the same run reports it twice. The same finding in another of the three runs is not noise. B's share of noise is counted over the items of all its runs.

## What the result decides

Set before any case was written. One change since: on 2026-12-22, before any scored review run, the user moved the row about what MNM observed from third to first. Where it was, three B only items would have counted for MNM even if it had observed almost none of the changes, because B also reads the code itself.

“B only” means useful items that B found and A did not, over all ten cases. Noise is the share of B's items that are noise. Read the table from the top and use the first row that fits.

| Result | What happens |
|---|---|
| MNM observed the changed code in fewer than 6 of 10 cases | Not an answer about usefulness. Support what blocked these cases, nothing else, and repeat with new cases. |
| At least 3 B only, more than A only, and noise at most 20% | The loop is useful. [Step 3](../../docs/work-plan.md#step-3-normal-java-code) continues, ordered by what blocked MNM in these cases. |
| At least 3 B only, but one of the other two conditions fails | The loop finds things but costs too much. Improve the questions and repeat with ten new cases. |
| 2 B only | Too close. Add ten new cases once and require at least 5 B only over the twenty, with the same other conditions. Otherwise treat it as the last row. |
| 0 or 1 B only | Stop building on the loop as it is. Bring the user the evidence and the choices, such as MNM only checking saved decisions and tests. |

Ten cases show whether to go on. They do not show how well MNM works in general.

## Control arm C

Added on 2026-12-24, after the results of A and B were known, with the user's yes. It asks whether B's lead came from MNM, or from being asked to take a second pass.

- C gets what A gets, and B's second pass [without MNM](prompts.md#prompt-second-pass-without-mnm). Three runs a case on the same builder commits, with the same model, settings and limits.
- C also cannot read the folders of the earlier runs, which hold the key.
- A new judge sorts the findings of all nine runs of a case together, without knowing the arms. A and B keep their published verdicts. The new judging gives C's findings their verdicts and matches them to the published gaps.
- A gap counts as found as before, by two of three runs, and useful means as before. A decision the user already answered keeps that answer. A new decision of C that the key does not cover is not judged: it is listed apart, and C's noise share is given as a range.
- Read, fixed before the first run of C: MNM is shown to add something if B finds at least 3 useful gaps that C does not, and more than C finds that B does not. Otherwise the lead is not shown to come from MNM.

## Narrowing what is asked

Added on 2026-12-24, after the results. Most of B's noise is in code MNM asked nothing about, so it comes from what the agent decides to ask. B's three runs a case are repeated with one more [section of the prompt](prompts.md#prompt-what-to-ask), on the same builder commits and reports, and judged together with the earlier A and B runs as C was.

Fixed before the first such run: the section is adopted if noise is at most 20%, counting every decision the user has not judged as noise, and at least 28 useful gaps are still found (B found 31). A second wording is tried once, under the same mark, and no third. This is tuning on cases already seen. It does not count as a study result: the repeat with ten new cases does.

## Files to produce

| File | Content |
|---|---|
| `cases.json` | One entry per case with the ticket's path and the commits, and the hash of the key. Which cases are controls stays in the key until the results are published. |
| `cases/` | Tickets, documents and starting projects |
| `prompts.md` | Exact prompts, model and settings |
| `run.py` | Runs each role with those prompts |
| `results.json` | Every item with its case, arm, run and verdict, and whether MNM observed the code |
| `summary.md` | The totals, the row of the table that applies, every missed gap and what surprised you |

Report misses, failed runs and cases that MNM could not run. Never replace a case because of its result.

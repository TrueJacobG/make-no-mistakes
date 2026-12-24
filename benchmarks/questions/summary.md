# Question study results

**Status.** Run and judged on 2026-12-24, on the ten [cases](cases.json) under `cases`. The row of the [decision table](README.md#what-the-result-decides) that applies:

> At least 3 B only, but one of the other two conditions fails. **The loop finds things but costs too much. Improve the questions and repeat with ten new cases.**

B found 12 gaps that A did not, and A found none that B did not. But 29% of B's items were noise, and the limit is 20%.

Read the lead with care: about half of it points to methods MNM [never ran](#how-much-of-the-lead-is-mnm).

## Totals

A gap counts as found when at least two of an arm's three runs report it. Useful means in the [key](key.md), a contradiction, or something the user said they want to be asked about.

| Useful gaps found by | Number |
| --- | --- |
| Both arms | 19 |
| B only (agent with MNM) | 12 |
| A only (agent alone) | 0 |
| Neither, but reported once | 1 |

| Over all 30 runs of an arm | A | B |
| --- | --- | --- |
| Items reported | 80 | 132 |
| Noise | 18 (23%) | 38 (29%) |
| Of them, asked about something the user does not want to be asked | 16 | 34 |
| Mean time of a run | 34 s | 49 s |
| Cost, as the client counts it | 5.92 USD | 10.38 USD |

Builders and judges cost 4.78 USD more. Every item, with its case, arm, run and verdict, is in [results.json](results.json). The [key](key.md) matches the hash in `cases.json`.

Noise is over the limit by 12 items. At least 4 of the 15 answers that rejected one of B's decisions would have to change for it to pass. A would not have passed that limit either.

## Missed gaps

| Key entry | What it is | Found by |
| --- | --- | --- |
| 3.5 | Mail to one person fails and nobody else gets the digest | No run |
| 10.4 | A manager moves an offered shift to someone else | No run |
| 6.2 | The bank declines and the gift card has already lost money | One run of B |

MNM ran none of the code these three are about. No run raised 1.1, 6.1 or 7.1 either, but a document answers those, so a reviewer should not.

## What MNM observed

It ran the main behavior the ticket added in 7 cases, part of it in 2 (`gift-cards`, `order-cancel`) and none of it in 1 (`daily-digest`). The table's first row needs fewer than 6, so it does not apply. The count is by the developer's reading of each report.

## How much of the lead is MNM

The study cannot say. B got MNM's report, and also a prompt that asked for a second pass: go through the questions, then add what you find yourself. B reported more and ran longer.

Of B's 12, about half are in methods MNM ran. The rest point to `Checkout.pay`, `Shop.cancel`, `Shift.overlaps` and the digest, which it did not run. In `daily-digest` MNM asked nothing about the new code and B still led. So part of the lead comes from the second pass or the extra effort.

A third arm with the same second pass and no MNM would separate the two. This is a proposal and nobody has agreed to it. Adding it now would change the protocol after the results are known.

## Surprises

- The user wanted to be asked about 3 of the 18 findings that the key did not cover.
- Neither arm reported anything on the two control cases.
- A reported no useful gap that B missed.

## How it ran

| Item | Value |
| --- | --- |
| Client | Claude Code 2.1.355, headless |
| Model and effort | `claude-opus-5-6`, `high` |
| MNM | commit `834d637`, release build |
| Machine | macOS, Docker 29.5.2 |
| Settings | The user's own settings, hooks and global instructions stayed on |

The roles had the same permission rules as in the [rehearsals](prompts.md#rehearsals). One command their global instructions ask for was refused in some forms, in both arms alike. No scored run failed or was repeated.

## What a reader should know

- **The developer ran the study.** The session that builds MNM started the runs and counted them. It had not seen the key before judging ended, and it was never the builder, A, B or the judge.
- **The runner was fixed before the first scored run.** B could not read MNM's report, because long output is saved in a folder closed to every role. The runner now gives B the report as a file.
- **How the user judged.** The developer reworded the 18 findings into short plain questions, without saying which arm found them. It had already seen the totals. The first two needed the ticket as context. After the last answer the user wrote that they leave such choices in these applications to the agent. The 18 answers given were kept. Had the three yes answers been no, the row would be the same.
- **The reviews waited** for a usage limit to reset, between `observe` and the first review.
- **Older runs.** On 2026-12-22 a session built the first ten cases and started their reviews. Nothing was judged. The developer later ran MNM on those builds and extended it against them, so they were replaced. The ten scored cases are newer.
- **Reach.** Small plain Java projects, one model, one user. It says nothing about Spring or databases.

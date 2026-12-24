# Question study results

**Status.** Run and judged on 2026-12-24, on the ten [cases](cases.json) under `cases`. The row of the [decision table](README.md#what-the-result-decides) that applies:

> At least 3 B only, but one of the other two conditions fails. **The loop finds things but costs too much. Improve the questions and repeat with ten new cases.**

B found 12 gaps that A did not, and A found none that B did not. But 29% of B's items were noise, and the limit is 20%.

A [control run afterwards](#how-much-of-the-lead-is-mnm) says most of the lead is MNM's: the same second pass without MNM found 23 useful gaps, against 31 with it.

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

Most of it, but not all. B got MNM's report, and also a prompt that asked for a second pass. So [arm C](README.md#control-arm-c) was run afterwards: the same second pass without MNM. It was added after the results above were known, with its rule written down before its first run.

| | A: agent alone | C: second pass, no MNM | B: agent with MNM |
| --- | --- | --- | --- |
| Useful gaps found | 19 | 23 | 31 |
| Items reported | 80 | 104 | 132 |
| Noise | 23% | 27% | 29% |
| Mean time of a run | 34 s | 49 s | 49 s |
| Cost of 30 runs, as the client counts it | 5.92 USD | 8.41 USD | 10.38 USD |

B found 8 useful gaps that C did not, and C found none that B did not. By the rule fixed beforehand, MNM adds something. The second pass alone accounts for 4 of the 12 gaps in B's lead over A. B and C took the same time, so time does not explain the other 8.

The 8 are `cart-merge` 2.3, `document-sharing` 5.3, `gift-cards` 6.5 and `concurrent-use`, `leave-request` 7.2, `order-cancel` 8.1, and `shift-swap` 10.2 and `overlapping-trade`.

Four of them (6.5, `concurrent-use`, 8.1 and 10.2) are in methods MNM never ran. Its report names those methods as not checked, which may be what sent B to them. The study did not test this, so how MNM helps is not settled.

A new judge sorted the findings of all nine runs of a case together. It gave all 212 findings of A and B the same verdict as the first judge. C's findings and verdicts are in [control.json](control.json). Every decision C raised outside the key was one the user had already answered. No run of C read outside its project, except the workflow rules that the user's global instructions ask for, open to A and B too. C did not find 3.5 or 10.4 either.

## Trying to lower the noise

Most of B's noise is in code MNM asked nothing about: of its 38 noise items, 24 are in methods MNM had no question on. So it comes from what the agent decides to ask, and changing MNM's code cannot bring it under the limit. Two rules for [what to ask](prompts.md#prompt-what-to-ask) were tried instead, each repeating B's 30 runs on the same cases, [as fixed beforehand](README.md#narrowing-what-is-asked). **Neither passed, so neither is adopted.**

| | B as scored | [First rule](narrowing-1.json) | [Second rule](narrowing-2.json) |
| --- | --- | --- | --- |
| Useful gaps found | 31 | 20 | 32 |
| Items reported | 132 | 68 | 164 |
| Noise, new decisions counted as noise | 29% | 10% | 40% |
| Noise, new decisions counted as wanted | 29% | 9% | 15% |
| Mean time of a run | 49 s | 38 s | 49 s |
| Cost of 30 runs, as the client counts it | 10.38 USD | 9.18 USD | 11.13 USD |

The mark was noise at most 20% with new decisions counted as noise, and at least 28 useful gaps.

- **The first rule** said to ask only where something is lost, doubled or wrongly allowed, and to leave out what is in doubt. It dropped the unusual inputs with the noise, and found about as much as A did (19).
- **The second rule** said to always keep unusual inputs and failures halfway. It found more than before, including 6.2 and 10.4, which were missed, but the agent asked more too: 18 decisions the user has never judged.

This is tuning on cases already seen, and there was no control without MNM under either rule. No run read outside its project, except the workflow rules. The new judges agreed with the first ones on 207 and 201 of the 212 earlier findings, so judging varies a little. A judge sometimes wrote a key label with its title, and the scoring script reads only the number.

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

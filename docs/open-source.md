# Testing on open source and giving back

MNM is tested on small open source Java projects (Q68). They are real code, anyone can reproduce the result, and a confirmed problem can be fixed where it lives.

## Choosing projects

Pick small Java projects that build with Gradle, have a clear license and can run in the [isolated environment](execution-isolation.md). Move to small Spring applications when the [roadmap](roadmap.md) reaches them. Read the code before running it. Record the project, the exact revision and why it was chosen. Keep the projects MNM cannot handle in the record. The first five are chosen in the [reach protocol](../benchmarks/reach/README.md).

## From finding to contribution

1. Reproduce the problem on the project's current default branch, without MNM if possible.
2. Find what the project itself says should happen in its documentation, tests, issues or specification. Without that evidence, it is a question for the maintainers and must not be reported as a bug.
3. Search existing issues and pull requests. Read the contributing guide, including any rules on AI-assisted work, and follow them.
4. Report a suspected security problem privately through the project's security policy. Never open a public issue or pull request for it.
5. Prepare one small change with a test that fails before the fix and passes after it. Run the project's own checks.
6. Show the user the finding, the evidence and the exact text. The user approves each issue, comment or pull request before it is sent.
7. Record the outcome, including rejected reports and what they teach about MNM's questions.

Contribute only what helps the project. A finding that only shows a limit of MNM stays in MNM's own records. The number of pull requests is not a goal.

## Outcomes

A first scan ran on 2026-12-23. It used code checks and reading, not MNM questions, so it says nothing about whether MNM's questions are worth answering.

| Project | Finding | Outcome |
| --- | --- | --- |
| Netflix/concurrency-limits | The servlet filters keep a permit forever when a request fails with an `Error` | [Pull request 262](https://github.com/Netflix/concurrency-limits/pull/262) opened, waiting for review. The new test fails without the fix in both servlet modules |
| datafaker | A bug in the Turkish data | Real, but the open pull request 2103 already covers it. Nothing sent |
| Mojang/brigadier | A known bug | Pull request 81 already covers it. Nothing sent |
| zt-zip | Suspicious behavior | Deliberate. Nothing sent |
| java-jwt, RxRelay | Nothing found | |
| byteunits | Not checked further | The repository is archived |

Two of the three real bugs had a pull request already, so search the existing ones before writing a fix.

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

No upstream contribution has been made yet.

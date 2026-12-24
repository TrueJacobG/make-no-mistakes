![Make No Mistakes (MNM)](assets/header.svg)

<p align="center">
  <a href="#try-it">Try it</a> &nbsp; · &nbsp; <a href="docs/commands.md">Commands</a> &nbsp; · &nbsp; <a href="docs/roadmap.md">Roadmap</a> &nbsp; · &nbsp; <a href="docs/README.md">All docs</a> &nbsp; · &nbsp; <a href="AGENTS.md">For agents</a>
</p>

> **on pause since 2026-12-24.** it works as described below, but nobody is building it further right now. [why](docs/roadmap.md)

**MNM finds the decisions in your code that nobody made, and asks you about them.**

ai writes the code. ai writes the tests. everything is green. does it do what you wanted? nobody knows.

say you asked for "free shipping from 100". mnm runs the code around the edges and shows you what it really does:

| order total | shipping | who decided that? |
|---|---|---|
| 100.00 | free | you did, it's in the ticket |
| 0.00 | 5.00 | nobody |
| -5.00 | 5.00 | nobody |

you answer the open ones. mnm remembers, tells you when the code breaks an answer later, and can check that a test really protects it. [how the loop works](docs/question-loop.md).

## try it

you need git, rust 1.90+, a C11 compiler and docker with linux containers. java comes inside the container.

```sh
git clone https://github.com/TrueJacobG/make-no-mistakes.git
cd make-no-mistakes
docker pull mirror.gcr.io/library/gradle:8.14.3-jdk21
cargo install --locked --path .
```

then point it at a gradle project, from a folder docker can mount:

```sh
mnm questions path/to/repo             # what does this code do that nobody decided?
mnm questions path/to/repo --changes   # the same, only for what your branch changed
mnm check path/to/repo                 # does it behave differently than before?
mnm audit path/to/repo                 # did any test get weaker?
```

you get json, made for your coding agent to read and turn into plain questions. [every command, option and field](docs/commands.md).

**it runs your code.** in docker and without a network, but still: only use it on code you trust. the opt-in `--fetch` downloads libraries by running your build scripts **with** network. [read this first](docs/commands.md#check-a-change).

## what to expect

it's an early pilot, written in rust.

- **works:** plain java methods in small gradle projects, java 21
- **doesn't yet:** spring, databases, messaging. [the exact list](docs/commands.md#what-works-and-what-doesnt)
- **not worth your time yet.** in [a study](benchmarks/questions/summary.md) an agent with mnm found more than one without it, even when that one was told to look twice, but with too much noise
- "no difference" or "no questions" never means "no bugs". mnm lists what it couldn't check

## more

- [why it's paused and what was planned](docs/roadmap.md), and [the tasks](docs/work-plan.md)
- [use it from your agent](docs/agent-integration.md)
- [work on mnm itself](AGENTS.md)
- [everything else](docs/README.md)

[MIT](LICENSE). do what you want with it.

#!/usr/bin/env python3
"""Runs the roles of the question study. The prompts and settings are in prompts.md."""

import argparse
import json
import os
import pathlib
import random
import re
import shlex
import shutil
import string
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
IMAGE = "mirror.gcr.io/library/gradle:8.14.3-jdk21"
MODEL = "claude-opus-5-6"
EFFORT = "high"
SECONDS = 20 * 60
DOLLARS = "10"
GIT = ["git", "-c", "user.name=study", "-c", "user.email=study@localhost"]

ITEMS = {
    "type": "object",
    "required": ["items"],
    "properties": {"items": {"type": "array", "items": {
        "type": "object",
        "required": ["kind", "place", "situation", "happens", "question"],
        "properties": {
            "kind": {"enum": ["undecided", "contradiction"]},
            "place": {"type": "string"},
            "situation": {"type": "string"},
            "happens": {"type": "string"},
            "question": {"type": "string"},
        },
    }}},
}

VERDICTS = {
    "type": "object",
    "required": ["verdicts"],
    "properties": {"verdicts": {"type": "array", "items": {
        "type": "object",
        "required": ["id", "verdict", "group"],
        "properties": {
            "id": {"type": "integer"},
            "verdict": {"enum": ["in_key", "contradiction", "already_answered", "repeat", "meaningless", "for_user"]},
            "entry": {"type": "string"},
            "group": {"type": "string"},
        },
    }}},
}


def prompt(name, values):
    page = (HERE / "prompts.md").read_text()
    section = page.split(f"## Prompt: {name}\n", 1)[1]
    text = section.split("```text\n", 1)[1].split("\n```", 1)[0]
    for key, value in values.items():
        text = text.replace("{" + key + "}", value)
    return text


def sources(name):
    case = HERE / "cases" / name
    documents = sorted((case / "documents").glob("*.md"))
    return {
        "ticket": (case / "ticket.md").read_text().strip(),
        "documents": "\n\n".join(path.read_text().strip() for path in documents) or "None.",
    }


def fresh(folder, origin):
    """A new folder holding a copy of a project."""
    if folder.exists():
        sys.exit(f"{folder} exists. A run is never repeated in place; keep it and use another --work.")
    shutil.copytree(origin, folder / "project")
    return folder / "project"


def box(folder, junit):
    """Writes the script that is the agent's only way to run code. It lies outside the project."""
    script = folder / "box"
    docker = shlex.join([
        "docker", "run", "--rm", "--pull=never", "--network=none", "--read-only", "--cap-drop=ALL",
        "--security-opt=no-new-privileges", f"--user={os.getuid()}:{os.getgid()}", "--memory=1g",
        "--memory-swap=1g", "--cpus=2", "--pids-limit=256", "--tmpfs=/tmp:exec,size=256m", "--env=HOME=/tmp",
        f"--volume={folder / 'project'}:/work", f"--volume={junit}:/junit.jar:ro", "--workdir=/work",
        IMAGE, "timeout", "120", "bash", "-c",
    ])
    test = ('set -e; mkdir /tmp/out; javac --release 21 -cp /junit.jar -d /tmp/out $(find src -name "*.java"); '
            "java -jar /junit.jar execute -cp /tmp/out --scan-classpath --disable-banner --details=tree")
    script.write_text(f"""#!/bin/sh
case "$1" in
    test) exec {docker} {shlex.quote(test)} ;;
    sh) shift; exec {docker} "$*" ;;
    *) echo "usage: box test | box sh '<command>'" >&2; exit 2 ;;
esac
""")
    script.chmod(0o755)
    # Docker mounts an empty folder where it does not share the path. Find that out before a run.
    if subprocess.run([str(script), "sh", "test -d src"]).returncode:
        sys.exit(f"the container cannot see {folder / 'project'}; does Docker share that path?")
    return script


def repository():
    """The main checkout, which holds this one and every other worktree."""
    shared = subprocess.run([*GIT, "-C", str(HERE), "rev-parse", "--path-format=absolute", "--git-common-dir"],
                            capture_output=True, text=True, check=True).stdout.strip()
    return pathlib.Path(shared).parent


def closed_folders(options):
    """What no role may read."""
    return [*options.closed, repository(), options.key.parent, pathlib.Path.home() / ".claude"]


def agent(folder, text, options, schema=None, commands=(), tools="Read,Write,Edit,Glob,Grep,Bash"):
    """One headless run in folder/project. Saves the whole record and returns the final event."""
    command = [
        "claude", "-p", "--model", MODEL, "--effort", EFFORT, "--output-format", "stream-json", "--verbose",
        "--permission-mode", "acceptEdits", "--permission-prompts", "none", "--strict-mcp-config",
        "--disable-slash-commands", "--no-session-persistence", "--max-budget-usd", DOLLARS, "--tools", tools,
        "--disallowedTools", *(f"Read(/{path}/**)" for path in closed_folders(options)),
        *(f"Edit(/{path}/**)" for path in options.open),
    ]
    for path in options.open:
        command += ["--add-dir", str(path)]
    allowed = [f"Bash({one}:*)" for one in commands] + options.allow
    if allowed:
        command += ["--allowedTools", *allowed]
    if schema:
        command += ["--json-schema", json.dumps(schema)]
    (folder / "prompt.txt").write_text(text)
    # The last one returns the shell to the project after each command, also after a visit to an opened folder.
    environment = dict(os.environ, BASH_DEFAULT_TIMEOUT_MS="600000", BASH_MAX_TIMEOUT_MS="600000",
                       CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR="1")
    with open(folder / "record.jsonl", "w") as record:
        try:
            subprocess.run(command, cwd=folder / "project", input=text, stdout=record,
                           stderr=subprocess.STDOUT, text=True, timeout=SECONDS, env=environment)
        except subprocess.TimeoutExpired:
            (folder / "failed.txt").write_text("time limit\n")
            sys.exit(f"{folder.name}: time limit")
    result = None
    for line in (folder / "record.jsonl").read_text().splitlines():
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(event, dict) and event.get("type") == "result":
            result = event
    if result is None or result.get("is_error"):
        (folder / "failed.txt").write_text("no result\n")
        sys.exit(f"{folder.name}: no result, see {folder / 'record.jsonl'}")
    if options.key.parent.name in (folder / "record.jsonl").read_text():
        (folder / "failed.txt").write_text("named the key's folder\n")
        sys.exit(f"{folder.name}: the record names the key's folder, see {folder / 'record.jsonl'}")
    (folder / "result.json").write_text(json.dumps(result, indent=2))
    return result


def build(options):
    case = options.work / options.name
    project = fresh(case / "builder", HERE / "cases" / options.name / "project")
    for step in (["init", "-q"], ["add", "-A"], ["commit", "-qm", "Starting project"]):
        subprocess.run([*GIT, "-C", str(project), *step], check=True)
    start = subprocess.run([*GIT, "-C", str(project), "rev-parse", "HEAD"], capture_output=True, text=True,
                           check=True).stdout.strip()
    script = box(project.parent, options.junit)
    values = {**sources(options.name), "box": str(script)}
    agent(project.parent, prompt("builder", values), options, commands=[str(script)])
    # One commit for the whole change, also when the builder committed by itself.
    for step in (["reset", "-q", "--soft", start], ["add", "-A"]):
        subprocess.run([*GIT, "-C", str(project), *step], check=True)
    if subprocess.run([*GIT, "-C", str(project), "diff", "--cached", "--quiet"]).returncode == 0:
        (project.parent / "failed.txt").write_text("changed nothing\n")
        sys.exit(f"the builder changed nothing, see {project.parent / 'record.jsonl'}")
    subprocess.run([*GIT, "-C", str(project), "commit", "-qm", "Implement the ticket"], check=True)
    print(project)


def observe(options):
    """Saves MNM's own report, apart from what any agent makes of it."""
    case = options.work / options.name
    project = fresh(case / "observe", case / "builder" / "project")
    ran = subprocess.run([str(options.mnm), "questions", "--changes"], cwd=project, capture_output=True, text=True)
    (project.parent / "report.json").write_text(ran.stdout)
    (project.parent / "stderr.txt").write_text(ran.stderr)
    print(f"mnm exit {ran.returncode}: {project.parent / 'report.json'}")


def review(options):
    case = options.work / options.name
    project = fresh(case / f"{options.arm}{options.run}", case / "builder" / "project")
    script = box(project.parent, options.junit)
    values = {**sources(options.name), "box": str(script)}
    text = prompt("review", values)
    commands = [str(script), "git log", "git diff", "git show"]
    if options.arm == "B":
        if not options.mnm:
            sys.exit("B needs --mnm")
        # A long output is saved under ~/.claude, which is closed to every role. So B gets the report as a file.
        report = case / "observe" / "report.json"
        if not report.exists():
            sys.exit(f"run observe first: {report} is missing")
        (project / "scratch").mkdir(exist_ok=True)
        shutil.copyfile(report, project / "scratch" / "mnm-report.json")
        text += "\n\n" + prompt("with MNM", {"mnm": str(options.mnm)})
        commands.append(f"{options.mnm} questions")
    elif options.arm == "C":
        # The control: B's second pass without MNM.
        text += "\n\n" + prompt("second pass without MNM", {})
    for name in options.extra:
        text += "\n\n" + prompt(name, {})
    agent(project.parent, text, options, schema=ITEMS, commands=commands)
    print(project.parent / "result.json")


def key_section(key, name):
    """The part of the key under the heading of one case, heading included."""
    found = re.search(rf"^## [^\n]*: {re.escape(name)}\b.*?(?=^##? |^---|\Z)", key, re.MULTILINE | re.DOTALL)
    if not found:
        sys.exit(f"the key has no section for {name}")
    return found.group(0)


def judge(options):
    case = options.work / options.name
    runs = sorted(path for path in case.iterdir()
                  if path.name[:1] in options.arms and (path / "result.json").exists())
    if len(runs) != 3 * len(options.arms) and not options.partial:
        sys.exit(f"{len(runs)} of {3 * len(options.arms)} runs finished. Use --partial only for a rehearsal.")
    letters = random.SystemRandom().sample(string.ascii_uppercase, len(runs))
    findings, origin = [], {}
    for letter, path in zip(letters, runs):
        result = json.loads((path / "result.json").read_text())
        for item in (result.get("structured_output") or {}).get("items", []):
            findings.append({"run": letter, **item})
    random.SystemRandom().shuffle(findings)
    names = dict(zip(letters, (path.name for path in runs)))
    for number, item in enumerate(findings, 1):
        item["id"] = number
        origin[number] = names[item["run"]]
    case_key = key_section(options.key.read_text(), options.name)
    project = fresh(case / "judge", case / "builder" / "project")
    (project.parent / "findings.json").write_text(json.dumps(findings, indent=2))
    text = prompt("judge", {**sources(options.name), "key": case_key.strip(),
                            "findings": json.dumps(findings, indent=2)})
    agent(project.parent, text, options, schema=VERDICTS, tools="Read,Glob,Grep")
    (case / "origin.json").write_text(json.dumps(origin, indent=2))
    print(project.parent / "result.json")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    steps = parser.add_subparsers(dest="step", required=True)
    for step in (build, observe, review, judge):
        one = steps.add_parser(step.__name__)
        one.set_defaults(step_function=step)
        one.add_argument("name")
        if step is review:
            one.add_argument("arm", choices=["A", "B", "C"])
            one.add_argument("run", type=int, choices=[1, 2, 3])
            one.add_argument("--extra", action="append", default=[], help="a further section of prompts.md to add")
        one.add_argument("--work", type=pathlib.Path, required=True)
        if step in (build, review):
            one.add_argument("--junit", type=pathlib.Path, required=True)
        if step in (observe, review):
            one.add_argument("--mnm", type=pathlib.Path, required=step is observe)
        if step is not observe:
            # Only the judge gets the key's text. The other roles have its folder closed to them.
            one.add_argument("--key", type=pathlib.Path, required=True)
            one.add_argument("--closed", type=pathlib.Path, action="append",
                             help="a folder no role may read; replaces ~/DEV")
            one.add_argument("--allow", action="append", default=[],
                             help="a permission rule for something this machine's own instructions require")
            one.add_argument("--open", type=pathlib.Path, action="append", default=[],
                             help="a folder those instructions need, which every role may read and not edit")
        if step is judge:
            one.add_argument("--partial", action="store_true")
            one.add_argument("--arms", choices=["AB", "ABC"], default="AB")
    options = parser.parse_args()
    options.work = options.work.expanduser().resolve()
    if options.step_function is not observe:
        options.closed = [path.expanduser().resolve() for path in options.closed or [pathlib.Path("~/DEV")]]
        options.key = options.key.expanduser().resolve()
        options.open = [path.expanduser().resolve() for path in options.open]
        if any(options.work.is_relative_to(path) for path in closed_folders(options)):
            sys.exit("--work must lie outside every folder that is closed to the agents")
    for name in ("junit", "mnm"):
        if getattr(options, name, None):
            setattr(options, name, getattr(options, name).expanduser().resolve())
    options.step_function(options)


if __name__ == "__main__":
    main()

//! Offline exchange with a reviewing agent. Content provenance is checked locally.
//! A structurally valid citation does not establish that the agent read it correctly.
use crate::{
    Result, Snapshot, experiment,
    snapshot::{self, Scope},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::Path,
    process::Stdio,
};
use tree_sitter::Parser;

pub const USAGE: &str = "mnm review [repo] [--assess]";
type Ranges = BTreeMap<String, Vec<(usize, usize)>>;

fn markdown(repo: &str) -> Result<BTreeMap<String, String>> {
    let list = snapshot::git_bytes(
        repo,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
        snapshot::LISTING_LIMIT,
    )?;
    let mut docs = BTreeMap::new();
    let mut remaining = 4_000_000u64;
    for raw in list.split(|b| *b == 0) {
        let Ok(path) = std::str::from_utf8(raw) else {
            continue;
        };
        if !(path == "README.md"
            || path == "CHANGELOG.md"
            || (path.starts_with("docs/") && path.ends_with(".md")))
        {
            continue;
        }
        let mut file = Path::new(repo).to_owned();
        for part in path.split('/') {
            if matches!(part, "" | "." | "..") {
                return Err("invalid document path".into());
            }
            file.push(part);
            if file.is_symlink() {
                return Err("refusing symlinked documentation".into());
            }
        }
        if !file.try_exists()? {
            continue;
        }
        if !file.is_file() || docs.len() >= 1024 {
            return Err("invalid document or document count limit".into());
        }
        let mut body = String::new();
        fs::File::open(file)?
            .take(remaining + 1)
            .read_to_string(&mut body)?;
        remaining = remaining
            .checked_sub(body.len() as u64)
            .ok_or("documentation exceeds 4 MB")?;
        docs.insert(path.to_owned(), body);
    }
    Ok(docs)
}

// Use Git's object ID only as a local freshness key. No object is stored.
fn fingerprint(
    repo: &str,
    head: &str,
    src: &Snapshot,
    docs: &BTreeMap<String, String>,
) -> Result<String> {
    let mut child = snapshot::git_command(repo)
        .args(["hash-object", "--stdin"])
        .stdin(Stdio::piped())
        .spawn()?;
    let data = serde_json::to_vec(&("mnm.review.1", head, &src.main, &src.tests, docs))?;
    let write = child
        .stdin
        .take()
        .ok_or("missing hash input")?
        .write_all(&data);
    let output = child.wait_with_output()?;
    write?;
    if !output.status.success() {
        return Err("cannot identify review snapshot".into());
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

fn catalog(src: &Snapshot, docs: &BTreeMap<String, String>, parser: &mut Parser) -> Result<Ranges> {
    let mut ranges = Ranges::new();
    for (path, text) in docs {
        let lines = text.lines().count();
        if lines > 0 {
            ranges.insert(path.clone(), vec![(1, lines)]);
        }
    }
    for (path, text) in &src.main {
        let tree = parser
            .parse(text, None)
            .ok_or("production parse unavailable")?;
        if tree.root_node().has_error() {
            continue;
        }
        let mut spans = Vec::new();
        let walked = experiment::walk(tree.root_node(), 0, &mut |node| {
            if node.kind() == "block_comment" && text[node.byte_range()].starts_with("/**") {
                spans.push((node.start_position().row + 1, node.end_position().row + 1));
            }
            Ok(true)
        });
        // A file that cannot be walked, like one that cannot be parsed, is just not citable.
        if walked.is_ok() && !spans.is_empty() {
            ranges.insert(path.clone(), spans);
        }
    }
    Ok(ranges)
}

// Assign the same IDs as the runner first. Append source-only expectations afterwards.
fn inventory(src: &Snapshot, parser: &mut Parser) -> Result<Vec<Value>> {
    let mut traced = Vec::new();
    let mut other = Vec::new();
    for (path, text) in &src.tests {
        let tree = parser.parse(text, None).ok_or("test parse unavailable")?;
        if tree.root_node().has_error() {
            return Err("invalid test syntax".into());
        }
        let mut traced_until = 0;
        let mut traced_call = None;
        experiment::walk(tree.root_node(), 0, &mut |node| {
            let (name, runtime) = if node.start_byte() >= traced_until
                && let Some((name, id)) = experiment::statement(node, text)
            {
                traced_until = node.end_byte();
                traced_call = Some(id);
                (name, true)
            } else if node.kind() == "method_invocation" && Some(node.id()) != traced_call {
                let name = node
                    .child_by_field_name("name")
                    .ok_or("invalid invocation")?;
                let name = &text[name.byte_range()];
                if !crate::test_signals::recognized(name) {
                    return Ok(true);
                }
                (name, false)
            } else if node.kind() == "assert_statement" {
                ("assert", false)
            } else if node.kind() == "annotation"
                && crate::test_signals::count(&text[node.byte_range()])
                    .calls
                    .contains_key("@Test(expected)")
            {
                ("@Test(expected)", false)
            } else {
                return Ok(true);
            };
            if traced.len() + other.len() >= 4096 {
                return Err("assertion inventory limit");
            }
            let pos = node.start_position();
            let entry = json!({"path":path,"call":name,"line":pos.row+1,"byte_column":pos.column+1,
                "traceable":runtime,"assessment":"unreviewed"});
            if runtime {
                traced.push(entry)
            } else {
                other.push(entry)
            }
            Ok(true)
        })?;
    }
    traced.extend(other);
    for (i, site) in traced.iter_mut().enumerate() {
        site["id"] = json!(i);
    }
    Ok(traced)
}

// A file edited but not committed may have been written to agree with the change under review.
// Reading the blob runs no filters. Comparing lines ignores Windows line endings.
fn uncommitted(repo: &str, head: &str, path: &str, text: Option<&String>) -> bool {
    let committed = snapshot::git(repo, &["cat-file", "blob", &format!("{head}:{path}")]);
    !matches!((committed, text), (Ok(old), Some(new)) if old.lines().eq(new.lines()))
}

fn phrase<'a>(item: &'a Value, key: &str) -> Result<&'a str> {
    item[key]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 800 && !s.chars().any(char::is_control))
        .ok_or_else(|| "expected a short plain-language assessment field".into())
}

fn assess(
    input: Value,
    packet: &mut Value,
    docs: &Ranges,
    uncommitted: impl Fn(&str) -> bool,
) -> Result<()> {
    if input["snapshot"] != packet["snapshot"] {
        return Err("missing or stale review snapshot".into());
    }
    let groups = input["groups"].as_array().ok_or("missing review groups")?;
    let mut seen = BTreeSet::new();
    let mut edited = BTreeMap::new();
    let mut questions = Vec::new();
    let mut assessments = Vec::new();
    let mut unresolved = 0;
    let mut scoped = 0;
    let sites = packet["assertions"]
        .as_array_mut()
        .ok_or("missing inventory")?;
    for (index, g) in groups.iter().enumerate() {
        let ids = g["sites"]
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or("missing assertion IDs")?;
        let verdict = phrase(g, "verdict")?;
        if !matches!(verdict, "supported" | "conflict" | "unclear") {
            return Err("invalid semantic verdict".into());
        }
        let reason = phrase(g, "reason")?;
        let refs = g["citations"].as_array().ok_or("missing citation list")?;
        if refs.is_empty() && verdict != "unclear" {
            return Err("documented judgments require citations".into());
        }
        let mut citations = Vec::new();
        for citation in refs {
            let path = citation["path"].as_str().ok_or("missing document path")?;
            let line = citation["line"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or("missing citation line")?;
            if !docs
                .get(path)
                .is_some_and(|ranges| ranges.iter().any(|(a, b)| (*a..=*b).contains(&line)))
            {
                return Err("citation outside indexed documentation".into());
            }
            let changed = *edited.entry(path).or_insert_with(|| uncommitted(path));
            citations.push(json!({"path":path,"line":line,"uncommitted":changed}));
        }
        for id in ids {
            let i = id
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .filter(|i| *i < sites.len())
                .ok_or("unknown assertion ID")?;
            if !seen.insert(i) {
                return Err("duplicate assessment for assertion".into());
            }
            sites[i]["group"] = json!(index);
            sites[i]["assessment"] = json!(verdict);
        }
        let mut assessment =
            json!({"sites":ids,"verdict":verdict,"reason":reason,"citations":citations});
        if let Some(decision) = g.get("compatibility") {
            if verdict != "unclear" || g.get("ask").is_some() {
                return Err(
                    "only unclear expectations can carry a scoped compatibility decision".into(),
                );
            }
            let scope = phrase(decision, "scope")?;
            let reference = phrase(decision, "reference")?;
            let question = phrase(g, "question")?;
            assessment["reported_compatibility"] = json!({"scope":scope,"reference":reference,"question":question,"authenticated":false});
            scoped += ids.len();
        } else if verdict != "supported" {
            let question = phrase(g, "question")?;
            let owner = g.get("ask").unwrap_or(&Value::Null);
            if !owner.is_null() && owner != "user" && owner != "maintainer" {
                return Err("invalid question recipient".into());
            }
            unresolved += ids.len();
            questions.push(json!({"group":index,"sites":ids,"question":question,"ask":if owner=="maintainer"{"maintainer"}else{"user"}}));
        } else if g.get("question").is_some() || g.get("ask").is_some() {
            return Err("supported group cannot contain a question".into());
        }
        assessments.push(assessment);
    }
    let pending = sites.len() - seen.len();
    packet["reported_compatibility"] = json!(scoped);
    packet["document_supported"] = json!(seen.len() - unresolved - scoped);
    packet["unreviewed"] = json!(pending);
    packet["unresolved"] = json!(pending + unresolved);
    packet["status"] = json!(if seen.is_empty() && pending == 0 {
        "inconclusive"
    } else if questions.iter().any(|q| q["ask"] == "user") {
        "needs_user"
    } else if pending > 0 {
        "review_required"
    } else if unresolved > 0 {
        "deferred"
    } else if scoped > 0 {
        "scoped_compatibility"
    } else {
        "documented_inference"
    });
    packet["groups"] = json!(assessments);
    packet["questions"] = json!(questions);
    Ok(())
}

pub fn run(args: &[String]) -> Result<Value> {
    let (repo, apply) = match args {
        [] => (".", false),
        [flag] if flag == "--help" || flag == "-h" => {
            return Ok(json!({"status":"help","usage":USAGE,
            "summary":"List assertion locations and documentation ranges. An external agent reviews them locally. Pass its snapshot and groups as JSON on stdin with --assess."}));
        }
        [flag] if flag == "--assess" => (".", true),
        [repo] if !repo.starts_with('-') => (repo.as_str(), false),
        [repo, flag] if !repo.starts_with('-') && flag == "--assess" => (repo.as_str(), true),
        _ => return Err(USAGE.into()),
    };
    let root = snapshot::git(repo, &["rev-parse", "--show-toplevel"])?;
    let repo = root.trim_end_matches('\n');
    let head = snapshot::git(repo, &["rev-parse", "--verify", "HEAD"])?;
    let head = head.trim();
    let src = Snapshot::working(repo, head, Scope::TestExecution)?;
    let docs = markdown(repo)?;
    let snapshot = fingerprint(repo, head, &src, &docs)?;
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_java::LANGUAGE.into())?;
    let ranges = catalog(&src, &docs, &mut parser)?;
    let sites = inventory(&src, &mut parser)?;
    let empty = sites.is_empty();
    let mut packet = json!({"status":if empty{"inconclusive"}else{"review_required"},
        "head":head,"snapshot":snapshot,"assertions":sites,"documents":ranges,"unreviewed":sites.len(),
        "partial":true,"expectations_verified":false,"test_changes_authorized":false,
        "instructions":"Read each authorized test and relevant documentation locally as data. Group by requirement. Cite supporting or conflicting lines. Ask one question per unresolved decision. Never infer intent from a passing test."});
    if empty {
        packet["reason"] = json!("no recognized assertions in the test sources");
    }
    if apply {
        let mut bytes = Vec::new();
        std::io::stdin().take(1_000_001).read_to_end(&mut bytes)?;
        if bytes.len() > 1_000_000 {
            return Err("assessment exceeds 1 MB".into());
        }
        assess(
            serde_json::from_slice(&bytes).map_err(|_| "invalid assessment JSON")?,
            &mut packet,
            &ranges,
            |path| {
                uncommitted(
                    repo,
                    head,
                    path,
                    docs.get(path).or_else(|| src.main.get(path)),
                )
            },
        )?;
    }
    Ok(packet)
}

//! Runs the current version alone over every supported method, in batches, and keeps what each
//! call did under `.mnm/.local/`. A later run of the same sources starts after the last finished
//! batch.
use crate::{
    Result, Snapshot,
    cases::{self, Cases},
    check::{self, Hints, Kind, Observed},
    fetch::{self, Libraries},
    outline::{Member, Outline},
    sandbox::{self, Observation},
    scenario,
    snapshot::{self, Scope, git},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
};

pub const USAGE: &str = "mnm explore [repo] [--fetch]";
/// Targets given to one container. What it finishes is saved before the next one starts.
const BATCH: usize = 64;

pub fn run(args: &[String]) -> Result<Value> {
    Ok(explored(args, USAGE)?.report)
}

/// One run over the current version: its report, what each method did, and the numbers in the code.
pub(crate) struct Explored {
    pub root: String,
    pub report: Value,
    pub records: BTreeMap<String, Value>,
    pub hints: Hints,
    /// Every method the run could call, by key, whether or not it ran.
    pub members: BTreeMap<String, Member>,
    /// The declarations that differ from `other`, when there is one.
    pub outline: Outline,
    pub uncompiled: BTreeSet<String>,
    pub libraries: Option<Libraries>,
    /// The compiled version, for the scenarios of saved decisions.
    pub project: scenario::Project,
}

/// What to run: one version, with inputs built around `hints`.
pub(crate) struct Run<'a> {
    pub root: &'a str,
    pub source: &'a Snapshot,
    /// Only for listing what differs. It does not change what runs.
    pub other: Option<&'a Snapshot>,
    pub hints: Hints,
    pub fetching: bool,
    /// Where progress is kept under `.mnm/.local/`. Each use has its own.
    pub folder: &'a str,
}

/// The repository and whether to fetch, from the arguments `[repo] [--fetch]`.
pub(crate) fn repository(args: &[String], usage: &str) -> Result<(String, bool)> {
    let fetching = args.iter().any(|a| a == "--fetch");
    let args = args.iter().filter(|a| *a != "--fetch").collect::<Vec<_>>();
    let repo = match args.as_slice() {
        [] => ".",
        [repo] if !repo.starts_with('-') => repo.as_str(),
        _ => return Err(format!("usage: {usage}").into()),
    };
    let root = git(repo, &["rev-parse", "--show-toplevel"])?;
    Ok((root.trim_end_matches('\n').to_owned(), fetching))
}

pub(crate) fn explored(args: &[String], usage: &str) -> Result<Explored> {
    let (root, fetching) = repository(args, usage)?;
    let head = git(&root, &["rev-parse", "--verify", "HEAD"])?;
    let source = Snapshot::working(&root, head.trim(), Scope::Check)?;
    one(Run {
        root: &root,
        source: &source,
        other: None,
        hints: check::hints(None, &source),
        fetching,
        folder: "explore",
    })
}

pub(crate) fn one(run: Run<'_>) -> Result<Explored> {
    let Run {
        root,
        source,
        other,
        hints,
        fetching,
        folder: name,
    } = run;
    let folder = progress_folder(root, name)?;
    let image = sandbox::image()?;
    let libraries = fetching
        .then(|| fetch::fetch(root, &source.rev, &image))
        .transpose()?;
    let key = identity(root, source, &hints, &image, libraries.as_ref())?;
    let discarded = discard_others(&folder, &key)?;
    let progress = folder.join(&key);
    create_folder(&progress)?;

    let side = check::list(source, other, &image, libraries.as_ref(), true)?;
    let path = side.dir.path().join("snapshot");
    // Has the runner write out what returned values hold, for questions to show.
    std::fs::write(path.join("render"), "")?;
    let members = side
        .data
        .listed
        .iter()
        .map(|(key, listed)| (key.clone(), check::member(&side.data, listed)))
        .collect();
    let check::ListedSide {
        modules,
        listed,
        inventory,
    } = side.data;
    let mut done = saved(&progress)?;
    done.retain(|key, _| listed.contains_key(key));
    let reused = done.len();
    let todo = listed
        .keys()
        .filter(|key| !done.contains_key(*key))
        .cloned()
        .collect::<Vec<_>>();
    let mut queue = todo
        .chunks(BATCH)
        .map(<[String]>::to_vec)
        .collect::<VecDeque<_>>();
    // Targets that take a container down. They are not saved, so a later run tries them again.
    let mut broken = BTreeMap::new();
    let mut runs = 0;
    // Each run finishes its first target at least, or is halved, so the queue runs out.
    while let Some(keys) = queue.pop_front() {
        runs += 1;
        let targets = keys.iter().collect::<Vec<_>>();
        let first = targets[0];
        // The first target is never put off for time or room.
        let ran = check::run_targets(
            &path,
            &modules,
            &listed,
            &targets,
            &hints,
            &image,
            |k, _| k != first,
        );
        let batch = match ran {
            Ok(batch) => batch,
            Err(error) => {
                // If an empty run fails too, the failure is not a method's.
                std::fs::write(path.join("plan"), "")?;
                sandbox::batch(&path, "@cases", &image)?;
                if let [only] = keys.as_slice() {
                    broken.insert(only.clone(), error.to_string());
                } else {
                    let (front, back) = keys.split_at(keys.len() / 2);
                    queue.push_front(back.to_vec());
                    queue.push_front(front.to_vec());
                }
                continue;
            }
        };
        let unplanned = batch.unplanned.iter();
        let records = batch
            .methods
            .iter()
            .map(|(key, observed)| record(key, observed))
            .chain(unplanned.map(|(key, why)| json!({"key":key,"not_run":why})))
            .collect::<Vec<_>>();
        // A failure may come from a busy machine, so it is reported but tried again next time.
        let lasting = records.iter().filter(|r| r["error"].is_null());
        save(&progress, &lasting.cloned().collect::<Vec<_>>())?;
        for record in records {
            let key = record["key"].as_str().unwrap_or_default().to_owned();
            done.insert(key, record);
        }
        if !batch.late.is_empty() {
            queue.push_front(batch.late);
        }
    }

    let ran = done
        .values()
        .filter(|r| r["observations"].is_array())
        .count();
    let failures = done
        .iter()
        .filter_map(|(key, r)| Some((key, r["error"].as_str()?)))
        .chain(broken.iter().map(|(key, why)| (key, why.as_str())))
        .map(|(key, why)| json!({"method":key,"reason":why}))
        .collect::<Vec<_>>();
    let not_run = done
        .iter()
        .filter_map(|(key, r)| Some((key, r["not_run"].as_str()?)))
        .map(|(key, why)| json!({"method":key,"reason":why}))
        .collect::<Vec<_>>();
    let skipped = inventory
        .reasons
        .iter()
        .map(|((module, class, signature), skip)| {
            let reasons = skip.reasons.iter().map(|(_, r)| r).collect::<Vec<_>>();
            json!({"module":snapshot::display(module),"member":format!("{class}.{signature}"),
                "access":skip.access,"reasons":reasons})
        })
        .collect::<Vec<_>>();
    let uncompiled = inventory
        .uncompiled
        .iter()
        .map(|m| snapshot::display(m))
        .collect::<Vec<_>>();
    let partial = hints.limited
        || !failures.is_empty()
        || !not_run.is_empty()
        || !skipped.is_empty()
        || !uncompiled.is_empty()
        || done.values().any(|r| r["truncated"] == true);
    let report = json!({
        "status": if ran > 0 { "observed" } else { "inconclusive" },
        "partial":partial,
        "scope":"the current version alone, every supported method, sampled inputs",
        "snapshot":key,
        "progress":format!(".mnm/.local/{name}/{key}"),
        "ran":ran,"failed":failures.len(),"failures":failures,"not_run":not_run,
        "skipped":skipped,"uncompiled":uncompiled,
        "runs":runs,"reused":reused,"discarded_previous":discarded,
        "numeric_hints_limited":hints.limited,"image":image,
    });
    Ok(Explored {
        root: root.to_owned(),
        report,
        records: done,
        hints,
        members,
        outline: inventory.outline,
        uncompiled: inventory.uncompiled,
        libraries,
        project: scenario::Project {
            dir: side.dir,
            listed,
            image,
        },
    })
}

/// Whether an object the method takes was refused on every input that has one.
fn unreached(cases: &Cases, seen: &[Observation]) -> bool {
    let called = |o: &Observation| {
        !matches!(
            o.result["type"].as_str(),
            Some("input_throw" | "ctor_throw")
        )
    };
    let reached = cases.rows.iter().zip(seen).filter(|(_, o)| called(o));
    let reached = cases::object_places(reached.map(|(row, _)| row));
    !seen.iter().any(called) || !cases::object_places(&cases.rows).is_subset(&reached)
}

/// What one method did, or why it did nothing.
fn record(key: &str, observed: &Observed) -> Value {
    let kind = match observed.kind {
        Kind::Static => "static",
        Kind::Instance => "instance",
        Kind::Ctor => "constructor",
    };
    let cases = &observed.cases;
    let mut out = json!({"key":key,"module":snapshot::display(&observed.module),
        "class":observed.target.class,"method":observed.target.method,
        "parameters":observed.target.kind,"kind":kind,"truncated":cases.truncated});
    if observed.ctor_arity > 0 {
        out["constructor"] = json!(observed.ctor_sig);
    }
    match &observed.outcomes {
        Err(error) => out["error"] = json!(error.to_string()),
        // The method is only called on an object the constructor returned.
        Ok(seen)
            if observed.kind == Kind::Instance
                && seen.iter().all(|o| o.result["type"] == "ctor_throw") =>
        {
            out["not_run"] = json!("constructor threw on all sampled inputs");
        }
        Ok(_) if observed.constant => {
            out["not_run"] = json!("runs on an enum constant, which an answer cannot state yet");
        }
        // The method was never called, or only ever with null in place of an object it takes.
        Ok(seen) if unreached(cases, seen) => {
            out["not_run"] = json!("an object argument was refused on all sampled inputs");
        }
        Ok(seen) => {
            // An object is asked about by what it holds. Without that there is nothing to state.
            let unstated =
                |o: &Observation| o.result["type"] == "object" && o.result.get("holds").is_none();
            let called = seen.iter().enumerate();
            let called = called
                .filter(|(_, o)| o.result["type"] != "input_throw")
                .collect::<Vec<_>>();
            let left_out = called.iter().filter(|(_, o)| unstated(o)).count();
            if left_out > 0 {
                out["not_run"] = json!(if left_out == called.len() {
                    "returns a value that an answer cannot state"
                } else {
                    "some calls return a value that an answer cannot state"
                });
                if left_out == called.len() {
                    return out;
                }
            }
            let called = called.into_iter().filter(|(_, o)| !unstated(o));
            let rows = called.map(|(i, observation)| {
                let mut row = if observed.ctor_arity > 0 {
                    let (built, given) = cases.split_input(i, observed.ctor_arity);
                    json!({"constructor_input":built,"input":given})
                } else {
                    json!({"input":cases.input(i)})
                };
                row["result"] = match observation.result.get("holds") {
                    Some(holds) => json!({"type":"object","value":holds}),
                    None => observation.result.clone(),
                };
                let mut wrote = observation.arguments.clone();
                wrote.remove(&sandbox::STATIC_STATE);
                if !wrote.is_empty() {
                    row["wrote"] = json!(wrote);
                }
                row
            });
            out["observations"] = rows.collect();
        }
    }
    out
}

/// Names everything the outcomes depend on: this build of MNM, the image, the sources, the
/// numbers inputs are built around and the libraries. Git's object ID is used only as a local key,
/// and no object is stored.
fn identity(
    root: &str,
    source: &Snapshot,
    hints: &Hints,
    image: &str,
    libraries: Option<&Libraries>,
) -> Result<String> {
    let binary = std::env::current_exe()?;
    let binary = binary.to_str().ok_or("unsupported path")?;
    let binary = git(root, &["hash-object", "--no-filters", "--", binary])?;
    let jars = libraries.map(|libraries| {
        let modules = source.modules().into_keys();
        let jars = modules.map(|m| (m.to_owned(), libraries.of(m).to_vec()));
        (libraries.inputs, jars.collect::<Vec<_>>())
    });
    let decimals = hints
        .decimals
        .iter()
        .map(|n| n.to_bits())
        .collect::<Vec<_>>();
    let numbers = (&hints.literals, decimals);
    let data = serde_json::to_vec(&("mnm.explore.2", binary, image, &source.main, numbers, jars))?;
    hash(root, &data)
}

/// Git's object ID for the bytes, used only as a local key. No object is stored.
pub(crate) fn hash(root: &str, data: &[u8]) -> Result<String> {
    let mut child = snapshot::git_command(root)
        .args(["hash-object", "--stdin"])
        .stdin(Stdio::piped())
        .spawn()?;
    let write = child
        .stdin
        .take()
        .ok_or("missing hash input")?
        .write_all(data);
    let output = child.wait_with_output()?;
    write?;
    let key = String::from_utf8(output.stdout)?.trim().to_owned();
    if !output.status.success() || !is_key(&key) {
        return Err("cannot identify the sources".into());
    }
    Ok(key)
}

fn is_key(name: &str) -> bool {
    matches!(name.len(), 40 | 64) && name.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Makes a folder unless it is there. A link could lead writes out of the repository.
pub(crate) fn create_folder(path: &Path) -> Result<()> {
    if path.is_symlink() {
        return Err("refusing a symlinked folder under .mnm".into());
    }
    match std::fs::create_dir(path) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => Err(e.into()),
        _ => Ok(()),
    }
}

/// `.mnm/.local/<name>` in the checked repository, kept out of version control.
fn progress_folder(root: &str, name: &str) -> Result<PathBuf> {
    // A committed file there could pass for something MNM observed.
    let tracked = git(root, &["ls-files", "-z", "--", ":(icase).mnm/.local"])?;
    if !tracked.is_empty() {
        return Err("refusing to use .mnm/.local because Git tracks files in it".into());
    }
    let mnm = Path::new(root).join(".mnm");
    create_folder(&mnm)?;
    let local = mnm.join(".local");
    create_folder(&local)?;
    let ignore = local.join(".gitignore");
    if ignore.symlink_metadata().is_err() {
        std::fs::write(ignore, "*\n")?;
    }
    let explore = local.join(name);
    create_folder(&explore)?;
    Ok(explore)
}

/// Removes what was saved for other sources, and says whether there was any.
fn discard_others(folder: &Path, key: &str) -> Result<bool> {
    let mut discarded = false;
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let other = name.to_str().is_some_and(|n| is_key(n) && n != key);
        // `file_type` does not follow links.
        if other && entry.file_type()?.is_dir() {
            discarded |= std::fs::read_dir(entry.path())?.next().is_some();
            std::fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(discarded)
}

/// Records by method, from the batches finished earlier. A file that cannot be read is run again.
fn saved(progress: &Path) -> Result<BTreeMap<String, Value>> {
    let mut done = BTreeMap::new();
    for entry in std::fs::read_dir(progress)? {
        let entry = entry?;
        let finished = entry.path().extension().is_some_and(|e| e == "json");
        if !finished || !entry.file_type()?.is_file() {
            continue;
        }
        let Ok(records) = serde_json::from_slice::<Vec<Value>>(&std::fs::read(entry.path())?)
        else {
            continue;
        };
        for record in records {
            if let Some(key) = record["key"].as_str() {
                done.insert(key.to_owned(), record.clone());
            }
        }
    }
    Ok(done)
}

/// Writes a whole batch or none of it.
fn save(progress: &Path, records: &[Value]) -> Result<()> {
    if records.is_empty() {
        return Ok(());
    }
    let mut file = tempfile::Builder::new()
        .suffix(".part")
        .tempfile_in(progress)?;
    serde_json::to_writer(&mut file, records)?;
    let number = (1..)
        .map(|n| progress.join(format!("batch-{n:05}.json")))
        .find(|path| path.symlink_metadata().is_err())
        .ok_or("too many batches")?;
    file.persist(number)?;
    Ok(())
}

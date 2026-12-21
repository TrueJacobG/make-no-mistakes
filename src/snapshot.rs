use crate::{Result, Target, inputs};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::Path,
    process::{Command, Stdio},
};

pub struct Snapshot {
    pub rev: String,
    pub main: BTreeMap<String, String>,
    pub tests: BTreeMap<String, String>,
}
pub fn git(repo: &str, args: &[&str]) -> Result<String> {
    let mut child = Command::new("git")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .arg("-C")
        .arg(repo)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut data = Vec::new();
    child
        .stdout
        .take()
        .ok_or("missing git output")?
        .take(8_000_001)
        .read_to_end(&mut data)?;
    if !child.wait()?.success() || data.len() > 8_000_000 {
        return Err("cannot read bounded Git snapshot or revision".into());
    }
    Ok(String::from_utf8(data)?)
}
impl Snapshot {
    pub fn working(repo: &str, head: &str) -> Result<Self> {
        let paths = git(
            repo,
            &[
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
                "--",
                "src/main/java",
                "src/test/java",
            ],
        )?;
        let root = Path::new(repo);
        if !["build.gradle", "build.gradle.kts"]
            .iter()
            .any(|name| root.join(name).is_file())
        {
            return Err("no Gradle build file at repository root".into());
        }
        let mut main = BTreeMap::new();
        let mut tests = BTreeMap::new();
        let mut remaining = 8_000_000;
        for path in paths
            .split_terminator('\0')
            .filter(|p| p.ends_with(".java"))
        {
            let mut file = root.to_owned();
            for component in path.split('/') {
                if matches!(component, "" | "." | "..") {
                    return Err("invalid working source path".into());
                }
                file.push(component);
                if file.is_symlink() {
                    return Err("refusing symlinked Java source".into());
                }
            }
            if !file.try_exists()? {
                continue;
            }
            if !file.is_file() {
                return Err("invalid working source".into());
            }
            let mut src = String::new();
            fs::File::open(&file)?
                .take(remaining + 1)
                .read_to_string(&mut src)?;
            if src.len() as u64 > remaining {
                return Err("source subset exceeds pilot limit".into());
            }
            remaining -= src.len() as u64;
            if let Some(name) = path.strip_prefix("src/main/java/") {
                main.insert(name.into(), src);
            } else {
                tests.insert(path.into(), src);
            }
        }
        if main.is_empty() {
            return Err("expected Java sources in src/main/java".into());
        }
        Ok(Self {
            rev: format!("{head}+worktree"),
            main,
            tests,
        })
    }

    pub fn read(repo: &str, reference: &str) -> Result<Self> {
        Self::optional(repo, reference)?
            .ok_or_else(|| "expected single-module Gradle project with src/main/java".into())
    }
    pub fn optional(repo: &str, reference: &str) -> Result<Option<Self>> {
        let rev = git(
            repo,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{reference}^{{commit}}"),
            ],
        )?
        .trim()
        .to_owned();
        let entries = git(
            repo,
            &[
                "ls-tree",
                "-l",
                "-r",
                "-z",
                &rev,
                "--",
                "build.gradle",
                "build.gradle.kts",
                "src/main/java",
                "src/test/java",
            ],
        )?;
        let mut main = BTreeMap::new();
        let mut tests = BTreeMap::new();
        let mut gradle = false;
        let mut size = 0usize;
        for entry in entries.split_terminator('\0') {
            let (meta, path) = entry.split_once('\t').ok_or("invalid git entry")?;
            if !meta.starts_with("100") {
                continue;
            }
            if path.starts_with("build.gradle") {
                gradle = true;
                continue;
            }
            if !path.ends_with(".java") {
                continue;
            }
            if path.split('/').any(|p| matches!(p, "" | "." | "..")) {
                return Err("unsafe source path".into());
            }
            let mut columns = meta.split_whitespace();
            let oid = columns.nth(2).ok_or("missing object")?;
            let bytes: usize = columns.next().ok_or("missing size")?.parse()?;
            if bytes > 8_000_000 - size {
                return Err("source subset exceeds pilot limit".into());
            }
            size += bytes;
            let source = git(repo, &["cat-file", "blob", oid])?;
            if source.len() != bytes {
                return Err("unexpected object size".into());
            }
            if let Some(name) = path.strip_prefix("src/main/java/") {
                main.insert(name.into(), source);
            } else {
                tests.insert(path.into(), source);
            }
        }
        if main.is_empty() {
            return Ok(None);
        }
        if !gradle {
            return Err("expected single-module Gradle project with src/main/java".into());
        }
        Ok(Some(Self { rev, main, tests }))
    }
    pub fn stage(&self, dir: &Path) -> Result<()> {
        for (name, src) in &self.main {
            let path = dir.join("main").join(name);
            fs::create_dir_all(path.parent().ok_or("missing parent")?)?;
            fs::write(path, src)?;
        }
        fs::write(dir.join("Probe.java"), include_str!("../java/Probe.java"))?;
        Ok(())
    }
    pub fn demo(&mut self) -> Result<()> {
        let src = self
            .main
            .get_mut("com/jakewharton/byteunits/BinaryByteUnit.java")
            .ok_or("wrong demo project")?;
        if src.matches("count >= 1024d").count() != 1 {
            return Err("wrong demo revision".into());
        }
        *src = src.replace("count >= 1024d", "count > 1024d");
        self.rev.push_str("+synthetic-threshold");
        Ok(())
    }
    pub fn test_links(&self, target: &Target) -> Vec<String> {
        let simple = target.class.rsplit('.').next().unwrap_or_default();
        self.tests
            .iter()
            .filter(|(p, s)| {
                p.contains(simple) || (s.contains(simple) && s.contains(&target.method))
            })
            .map(|(p, _)| p.clone())
            .collect()
    }
}
pub fn changed(a: &Snapshot, b: &Snapshot) -> Vec<i64> {
    let mut out = Vec::new();
    for (x, y) in [(a, b), (b, a)] {
        for (name, src) in &x.main {
            let other = y.main.get(name).map(String::as_str).unwrap_or("");
            if other == src {
                continue;
            }
            let previous = inputs::code_only(other);
            let mut old = previous.lines();
            for line in inputs::code_only(src).lines() {
                if old.next() != Some(line) {
                    out.extend(inputs::numbers(line));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

#[test]
fn moved_lines_are_candidates() {
    let source = |text: &str| Snapshot {
        rev: "test".into(),
        main: BTreeMap::from([("A.java".into(), text.into())]),
        tests: BTreeMap::new(),
    };
    assert_eq!(
        changed(
            &source("return 3;\nreturn 9;"),
            &source("return 9;\nreturn 3;")
        ),
        [3, 9]
    );
}

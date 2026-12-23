use crate::{Result, Target, inputs};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::Path,
    process::{Command, Stdio},
};

const BUILD_FILES: [&str; 4] = [
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
];

/// Splits a repository path into its module directory, source set and Java path.
/// Only the first `src` directory counts, so projects nested under tests stay out.
pub fn source_set(path: &str) -> Option<(&str, &str, &str)> {
    let (module, rest) = match path.strip_prefix("src/") {
        Some(rest) => ("", rest),
        None => path.split_once("/src/")?,
    };
    let (set, rest) = rest.split_once('/')?;
    let file = rest.strip_prefix("java/")?;
    (matches!(set, "main" | "test")
        && file.ends_with(".java")
        && !module.split('/').any(|part| part == "buildSrc"))
    .then_some((module, set, file))
}

/// Main sources are keyed by repository path, as are test sources.
#[derive(Clone)]
pub struct Snapshot {
    pub rev: String,
    pub main: BTreeMap<String, String>,
    pub tests: BTreeMap<String, String>,
}
pub fn git(repo: &str, args: &[&str]) -> Result<String> {
    Ok(String::from_utf8(git_bytes(repo, args, 8_000_000)?)?)
}
/// A whole-tree listing is far larger than the Java in it.
pub const LISTING_LIMIT: u64 = 64_000_000;
/// The Java and Gradle entries of a NUL-separated listing. Other file names may use any bytes.
fn relevant(listing: &[u8]) -> Result<Vec<&str>> {
    listing
        .split(|byte| *byte == 0)
        .filter(|entry| {
            [&b".java"[..], b".gradle", b".gradle.kts"]
                .iter()
                .any(|suffix| entry.ends_with(suffix))
        })
        .map(|entry| Ok(std::str::from_utf8(entry)?))
        .collect()
}
/// Git that neither fetches nor runs anything configured in the repository.
pub fn git_command(repo: &str) -> Command {
    let mut command = Command::new("git");
    command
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
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    // Git sets these for hooks. They would point at another repository than the one named.
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_NAMESPACE",
    ] {
        command.env_remove(name);
    }
    command
}
pub fn git_bytes(repo: &str, args: &[&str], limit: u64) -> Result<Vec<u8>> {
    let mut child = git_command(repo).args(args).spawn()?;
    let mut data = Vec::new();
    child
        .stdout
        .take()
        .ok_or("missing git output")?
        .take(limit + 1)
        .read_to_end(&mut data)?;
    if !child.wait()?.success() || data.len() as u64 > limit {
        return Err("cannot read bounded Git snapshot or revision".into());
    }
    Ok(data)
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Check,
    TestSources,
    TestExecution,
}

impl Snapshot {
    pub fn working(repo: &str, head: &str, scope: Scope) -> Result<Self> {
        let listing = git_bytes(
            repo,
            &[
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ],
            LISTING_LIMIT,
        )?;
        let root = Path::new(repo);
        if !BUILD_FILES.iter().any(|name| root.join(name).is_file()) {
            return Err("no Gradle build file at repository root".into());
        }
        let mut main = BTreeMap::new();
        let mut tests = BTreeMap::new();
        let mut remaining = 8_000_000;
        for path in relevant(&listing)? {
            let Some((_, set, _)) = source_set(path) else {
                continue;
            };
            if scope == Scope::TestSources && set == "main" {
                continue;
            }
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
            if set == "main" {
                main.insert(path.into(), src);
            } else {
                tests.insert(path.into(), src);
            }
        }
        if main.is_empty() && scope == Scope::Check {
            return Err("expected Java sources in a src/main/java directory".into());
        }
        Ok(Self {
            rev: format!("{head}+worktree"),
            main,
            tests,
        })
    }

    pub fn read(repo: &str, reference: &str) -> Result<Self> {
        Self::optional(repo, reference, Scope::Check)?
            .ok_or_else(|| "expected a Gradle project with a src/main/java directory".into())
    }
    pub fn optional(repo: &str, reference: &str, scope: Scope) -> Result<Option<Self>> {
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
        let listing = git_bytes(repo, &["ls-tree", "-l", "-r", "-z", &rev], LISTING_LIMIT)?;
        let mut main = BTreeMap::new();
        let mut tests = BTreeMap::new();
        let mut gradle = false;
        let mut size = 0usize;
        for entry in relevant(&listing)? {
            let (meta, path) = entry.split_once('\t').ok_or("invalid git entry")?;
            if !meta.starts_with("100") {
                continue;
            }
            if BUILD_FILES.contains(&path) {
                gradle = true;
                continue;
            }
            let Some((_, set, _)) = source_set(path) else {
                continue;
            };
            if scope == Scope::TestSources && set == "main" {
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
            if set == "main" {
                main.insert(path.into(), source);
            } else {
                tests.insert(path.into(), source);
            }
        }
        if main.is_empty() && scope == Scope::Check {
            return Ok(None);
        }
        if scope != Scope::Check && !gradle && tests.is_empty() && main.is_empty() {
            return Ok(None);
        }
        if !gradle {
            return Err("no Gradle build file at repository root".into());
        }
        Ok(Some(Self { rev, main, tests }))
    }
    /// Main sources by module directory. The classpath build has no use for `module-info.java`.
    pub fn modules(&self) -> BTreeMap<&str, BTreeMap<&str, &str>> {
        let mut modules = BTreeMap::<_, BTreeMap<_, _>>::new();
        for (path, src) in &self.main {
            if let Some((module, _, file)) = source_set(path)
                && file != "module-info.java"
            {
                modules
                    .entry(module)
                    .or_default()
                    .insert(file, src.as_str());
            }
        }
        modules
    }
    /// Each module is staged under its position in `modules()`.
    pub fn stage(&self, dir: &Path) -> Result<()> {
        for (index, files) in self.modules().into_values().enumerate() {
            for (file, src) in files {
                let path = dir.join("main").join(index.to_string()).join(file);
                fs::create_dir_all(path.parent().ok_or("missing parent")?)?;
                fs::write(path, src)?;
            }
        }
        fs::write(dir.join("Build.java"), include_str!("../java/Build.java"))?;
        fs::write(dir.join("Probe.java"), include_str!("../java/Probe.java"))?;
        fs::write(
            dir.join("Outline.java"),
            include_str!("../java/Outline.java"),
        )?;
        Ok(())
    }
    pub fn demo(&mut self) -> Result<()> {
        let src = self
            .main
            .get_mut("src/main/java/com/jakewharton/byteunits/BinaryByteUnit.java")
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
pub fn display(module: &str) -> &str {
    if module.is_empty() { "." } else { module }
}

/// Production lines that differ by position between the two versions, without comments.
fn changed_lines(a: &Snapshot, b: &Snapshot) -> Vec<String> {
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
                    out.push(line.to_owned());
                }
            }
        }
    }
    out
}

pub fn changed(a: &Snapshot, b: &Snapshot) -> Vec<i64> {
    let mut out: Vec<_> = changed_lines(a, b)
        .iter()
        .flat_map(|line| inputs::numbers(line))
        .collect();
    out.sort();
    out.dedup();
    out
}

pub fn changed_decimals(a: &Snapshot, b: &Snapshot) -> Vec<f64> {
    // An amount can be a constant of a changed file that no changed line repeats.
    let amounts = [(a, b), (b, a)].into_iter().flat_map(|(x, y)| {
        x.main
            .iter()
            .filter(|(name, src)| y.main.get(*name) != Some(*src))
            .flat_map(|(_, src)| inputs::amounts(src))
    });
    changed_lines(a, b)
        .iter()
        .flat_map(|line| inputs::decimals(line))
        .chain(amounts)
        .collect()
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

#[test]
fn modules_come_from_the_first_src_directory() {
    assert_eq!(
        source_set("src/main/java/a/A.java"),
        Some(("", "main", "a/A.java"))
    );
    assert_eq!(
        source_set("libs/core/src/test/java/ATest.java"),
        Some(("libs/core", "test", "ATest.java"))
    );
    for ignored in [
        "src/test/resources/sample/src/main/java/A.java",
        "buildSrc/src/main/java/Plugin.java",
        "core/src/main/kotlin/A.java",
        "core/src/main/java/notes.txt",
        "A.java",
    ] {
        assert_eq!(source_set(ignored), None, "{ignored}");
    }
}

#[test]
fn listings_tolerate_unrelated_file_names() {
    let listing = b"a/\xff.png\0src/main/java/A.java\0settings.gradle.kts\0";
    assert_eq!(
        relevant(listing).unwrap(),
        ["src/main/java/A.java", "settings.gradle.kts"]
    );
    assert!(relevant(b"src/main/java/\xff.java\0").is_err());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_is_not_pointed_at_another_repository_by_a_hook() {
        let command = git_command(".");
        let removed = |name: &str| command.get_envs().any(|(k, v)| k == name && v.is_none());
        for name in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_COMMON_DIR",
        ] {
            assert!(removed(name), "{name}");
        }
    }
}

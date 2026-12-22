//! Lets a project's own Gradle build download its libraries. The build runs with network access,
//! so it gets a disposable container, a copy of the source and no writable host folder.
use crate::{
    Result,
    snapshot::{self, git_bytes, git_command},
};
use std::{
    collections::BTreeMap,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc::{self, RecvTimeoutError},
    time::Duration,
};

const COPY_LIMIT: u64 = 512_000_000;
const JAR_LIMIT: u64 = 1_000_000_000;
const LISTING_SIZE: u64 = 4_000_000;
const FRAME_LIMIT: usize = 5_000;

/// Jars on disk, and which of them each module directory uses.
pub struct Libraries {
    dir: tempfile::TempDir,
    modules: BTreeMap<String, Vec<String>>,
    /// Fingerprint of everything copied for the build except Java sources.
    pub inputs: u64,
}

impl Libraries {
    pub fn of(&self, module: &str) -> &[String] {
        self.modules.get(module).map_or(&[], Vec::as_slice)
    }
    pub fn count(&self) -> usize {
        let mut jars = self.modules.values().flatten().collect::<Vec<_>>();
        jars.sort_unstable();
        jars.dedup();
        jars.len()
    }
    /// Links the jars into a staged snapshot, with a list for each module in `modules` order.
    pub fn stage<'a>(&self, dir: &Path, modules: impl Iterator<Item = &'a str>) -> Result<()> {
        fs::create_dir_all(dir.join("jars"))?;
        for (index, module) in modules.enumerate() {
            let jars = self.of(module);
            for jar in jars {
                let target = dir.join("jars").join(jar);
                if !target.exists() {
                    fs::hard_link(self.dir.path().join(jar), target)?;
                }
            }
            let list = jars
                .iter()
                .map(|jar| format!("{jar}\n"))
                .collect::<String>();
            fs::write(dir.join(format!("jars-{index}")), list)?;
        }
        Ok(())
    }
}

/// A temporary folder that `each_file` recognizes, as it can sit inside the checked repository.
fn scratch() -> Result<tempfile::TempDir> {
    Ok(tempfile::Builder::new()
        .prefix(".mnm-")
        .tempdir_in(std::env::current_dir()?)?)
}

/// Files that commonly hold credentials are never handed to a networked build.
pub(crate) fn secret(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    if name.ends_with(".gradle") || name.ends_with(".gradle.kts") {
        return false;
    }
    [
        ".env",
        "id_rsa",
        "id_dsa",
        "id_ecdsa",
        "id_ed25519",
        "secrets.",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
        || [
            ".pem",
            ".key",
            ".p12",
            ".pfx",
            ".jks",
            ".keystore",
            ".netrc",
            ".npmrc",
            ".git-credentials",
            "credentials.json",
        ]
        .iter()
        .any(|suffix| name.ends_with(suffix))
        || name.contains("serviceaccount")
        || name == "local.properties"
}

fn wanted(path: &str) -> bool {
    // `.mnm` is MNM's own. A saved answer must not look like a changed build input.
    path.split('/').all(|part| {
        !matches!(part, "" | "." | ".." | ".git" | ".mnm") && !part.starts_with(".mnm-")
    }) && !secret(path)
}

/// Reads one side of the comparison: a commit, or the working tree without ignored files.
/// Symlinks, submodules and credential files are left out.
fn each_file(
    repo: &str,
    rev: &str,
    mut visit: impl FnMut(&str, Vec<u8>) -> Result<()>,
) -> Result<()> {
    let mut remaining = COPY_LIMIT;
    let mut take = |size: u64| -> Result<()> {
        remaining = remaining
            .checked_sub(size)
            .ok_or("project is too large to copy")?;
        Ok(())
    };
    if rev.ends_with("+worktree") {
        let listing = git_bytes(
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
        'files: for path in listing.split(|byte| *byte == 0) {
            let Ok(path) = std::str::from_utf8(path) else {
                continue;
            };
            if !wanted(path) {
                continue;
            }
            let mut file = Path::new(repo).to_owned();
            for part in path.split('/') {
                file.push(part);
                if file.is_symlink() {
                    continue 'files;
                }
            }
            if file.is_file() {
                take(file.metadata()?.len())?;
                visit(path, fs::read(file)?)?;
            }
        }
        return Ok(());
    }
    let listing = git_bytes(repo, &["ls-tree", "-r", "-z", rev], snapshot::LISTING_LIMIT)?;
    let mut blobs = git_command(repo)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .spawn()?;
    let mut ask = blobs.stdin.take().ok_or("missing git input")?;
    let mut answer = BufReader::new(blobs.stdout.take().ok_or("missing git output")?);
    for entry in listing.split(|byte| *byte == 0) {
        let Ok(entry) = std::str::from_utf8(entry) else {
            continue;
        };
        let Some((meta, path)) = entry.split_once('\t') else {
            continue;
        };
        if !meta.starts_with("100") || !wanted(path) {
            continue;
        }
        let oid = meta.rsplit(' ').next().ok_or("missing object")?;
        writeln!(ask, "{oid}")?;
        ask.flush()?;
        let mut header = String::new();
        answer.read_line(&mut header)?;
        let size: u64 = header
            .trim_end()
            .rsplit(' ')
            .next()
            .and_then(|size| size.parse().ok())
            .ok_or("cannot read bounded Git snapshot or revision")?;
        take(size)?;
        let mut data = vec![0; size as usize + 1];
        answer.read_exact(&mut data)?;
        data.pop();
        visit(path, data)?;
    }
    drop(ask);
    if !blobs.wait()?.success() {
        return Err("cannot read bounded Git snapshot or revision".into());
    }
    Ok(())
}

fn fingerprint(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Whether any copied file differs from HEAD. A build can read any of them. `git status` would
/// answer this too, but it runs the filters that the repository configures.
pub fn differs_from_head(repo: &str) -> Result<bool> {
    let files = |rev| -> Result<BTreeMap<String, u64>> {
        let mut files = BTreeMap::new();
        each_file(repo, rev, |path, data| {
            files.insert(path.to_owned(), fingerprint(data));
            Ok(())
        })?;
        Ok(files)
    };
    Ok(files("HEAD")? != files("HEAD+worktree")?)
}

/// Copies one side into `dir` and fingerprints what is not a Java source.
fn export(repo: &str, rev: &str, dir: &Path) -> Result<u64> {
    fs::create_dir_all(dir)?;
    let mut inputs = BTreeMap::new();
    each_file(repo, rev, |path, data| {
        let target = dir.join(path);
        fs::create_dir_all(target.parent().ok_or("missing parent")?)?;
        fs::write(target, &data)?;
        if snapshot::source_set(path).is_none() {
            inputs.insert(path.to_owned(), fingerprint(data));
        }
        Ok(())
    })?;
    Ok(fingerprint(inputs))
}

// The jars come back as `size name` headers followed by the bytes.
const SCRIPT: &str = r#"
set -eu
export HOME=/tmp GRADLE_USER_HOME=/home/gradle/.gradle/home MNM_OUT=/home/gradle/.gradle/out
cp -r /snapshot/source /home/gradle/.gradle/work
mkdir "$MNM_OUT"
cd /home/gradle/.gradle/work
gradle --no-daemon --no-parallel --no-configuration-cache --no-watch-fs --quiet \
  --init-script /snapshot/Fetch.gradle -Dorg.gradle.jvmargs=-Xmx1g \
  -Dorg.gradle.java.installations.auto-download=false mnmFetch >/dev/null 2>&1 || exit 41
cd "$MNM_OUT"
for f in *; do
  [[ -f "$f" ]] || continue
  printf '%s %s\n' "$(stat -c %s "$f")" "$f"
  cat "$f"
done
"#;

/// Reads the framed files. The container is untrusted, so names, sizes and counts are checked.
fn receive(stream: &mut impl BufRead, dir: &Path) -> Result<BTreeMap<String, Vec<String>>> {
    let invalid = "dependency fetch failed: unexpected output";
    let too_large = "dependency fetch failed: libraries exceed the limit";
    let mut remaining = JAR_LIMIT;
    let mut listing = String::new();
    for frame in 0.. {
        let mut header = Vec::new();
        stream.by_ref().take(512).read_until(b'\n', &mut header)?;
        if header.is_empty() {
            break;
        }
        let header = std::str::from_utf8(&header)?
            .strip_suffix('\n')
            .ok_or(invalid)?;
        let (size, name) = header.split_once(' ').ok_or(invalid)?;
        let size: u64 = size.parse()?;
        let plain = !name.starts_with('.')
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b));
        if !plain || !(name == "modules" || name.ends_with(".jar")) {
            return Err(invalid.into());
        }
        remaining = remaining.checked_sub(size).ok_or(too_large)?;
        if frame >= FRAME_LIMIT || name == "modules" && size > LISTING_SIZE {
            return Err(too_large.into());
        }
        let mut body = stream.by_ref().take(size);
        let copied = if name == "modules" {
            body.read_to_string(&mut listing)? as u64
        } else {
            std::io::copy(&mut body, &mut fs::File::create(dir.join(name))?)?
        };
        if copied != size {
            return Err(invalid.into());
        }
    }
    let mut modules = BTreeMap::<String, Vec<String>>::new();
    for line in listing.lines() {
        let (module, jar) = line.split_once('\t').ok_or(invalid)?;
        if !jar.ends_with(".jar") || jar.contains('/') || !dir.join(jar).is_file() {
            return Err(invalid.into());
        }
        let jars = modules.entry(module.into()).or_default();
        if !jars.iter().any(|known| known == jar) {
            jars.push(jar.into());
        }
    }
    Ok(modules)
}

fn kill(container: &str) {
    let _ = Command::new("docker").args(["kill", container]).output();
}

/// Runs the Gradle build of one side and keeps the jars it resolves.
pub fn fetch(repo: &str, rev: &str, image: &str) -> Result<Libraries> {
    let staged = scratch()?;
    let inputs = export(repo, rev, &staged.path().join("source"))?;
    fs::write(
        staged.path().join("Fetch.gradle"),
        include_str!("../java/Fetch.gradle"),
    )?;
    let path = staged.path().to_str().ok_or("unsupported path")?;
    if path.contains([',', '"']) {
        return Err("unsupported mount path".into());
    }
    let folder = staged.path().file_name().and_then(|name| name.to_str());
    let container = format!(
        "{}-fetch",
        folder.ok_or("unsupported path")?.trim_start_matches('.')
    );
    let mut command = Command::new("docker");
    command.args([
        "run",
        "--rm",
        "--name",
        &container,
        "--pull=never",
        "--init",
        "--read-only",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        "--user=1000:1000",
        "--memory=2g",
        "--memory-swap=2g",
        "--cpus=2",
        "--pids-limit=1024",
        "--log-driver=none",
        "--tmpfs",
        "/tmp:rw,nosuid,nodev,size=256m,mode=1777",
    ]);
    // Proxy settings from the Docker client configuration can carry credentials.
    for name in ["HTTP", "HTTPS", "ALL", "FTP", "NO"] {
        let lower = name.to_lowercase();
        command.args(["--env", &format!("{name}_PROXY=")]);
        command.args(["--env", &format!("{lower}_proxy=")]);
    }
    // The image declares /home/gradle/.gradle as a volume, which `--rm` deletes. It holds the
    // work copy and downloads, too large for the in-memory /tmp.
    let mut child = command
        .args([
            "--mount",
            &format!("type=bind,src={path},dst=/snapshot,readonly"),
            "--entrypoint",
            "timeout",
            image,
            "--kill-after=5s",
            "600s",
            "bash",
            "-c",
            SCRIPT,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    // The build runs as the same user as the `timeout` above, so it can stop it.
    let (finished, deadline) = mpsc::channel::<()>();
    let name = container.clone();
    let watchdog = std::thread::spawn(move || {
        if deadline.recv_timeout(Duration::from_secs(630)) == Err(RecvTimeoutError::Timeout) {
            kill(&name);
        }
    });
    let dir = scratch()?;
    let mut stream = BufReader::new(child.stdout.take().ok_or("missing output")?);
    let modules = receive(&mut stream, dir.path());
    if modules.is_err() {
        kill(&container);
    }
    std::io::copy(&mut stream, &mut std::io::sink())?;
    let status = child.wait()?;
    drop(finished);
    let _ = watchdog.join();
    let modules = modules?;
    match status.code() {
        Some(0) => Ok(Libraries {
            modules,
            dir,
            inputs,
        }),
        Some(41) => Err("dependency fetch failed: the Gradle build did not succeed".into()),
        Some(124 | 137) => Err("dependency fetch failed: time or memory limit reached".into()),
        _ => Err("dependency fetch failed: the container did not run".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_leaves_out_ignored_secret_and_temporary_files() {
        let repo = tempfile::tempdir().unwrap();
        let root = repo.path().to_str().unwrap();
        let put = |name: &str| fs::write(repo.path().join(name), name).unwrap();
        let git = |args: &[&str]| {
            assert!(
                Command::new("git")
                    .current_dir(repo.path())
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        git(&["init", "--quiet"]);
        for name in ["build.gradle", "server.PEM", "local.properties"] {
            put(name);
            git(&["add", name]);
        }
        fs::write(repo.path().join(".gitignore"), "ignored.txt\n").unwrap();
        git(&["add", ".gitignore"]);
        git(&[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "-m",
            "fixture",
        ]);
        put("ignored.txt");
        fs::create_dir(repo.path().join(".mnm-jars")).unwrap();
        put(".mnm-jars/a.jar");
        fs::create_dir_all(repo.path().join(".mnm/decisions")).unwrap();
        put(".mnm/decisions/D-0001.json");
        put("release.jks");
        assert!(!differs_from_head(root).unwrap());
        put("untracked.txt");
        assert!(differs_from_head(root).unwrap());

        for (rev, expected) in [
            ("HEAD", &[".gitignore", "build.gradle"][..]),
            (
                "HEAD+worktree",
                &[".gitignore", "build.gradle", "untracked.txt"][..],
            ),
        ] {
            let out = tempfile::tempdir().unwrap();
            export(root, rev, out.path()).unwrap();
            let mut names = fs::read_dir(out.path())
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect::<Vec<_>>();
            names.sort();
            assert_eq!(names, expected, "{rev}");
        }
    }

    #[test]
    fn received_names_and_sizes_are_checked() {
        let dir = tempfile::tempdir().unwrap();
        let read = |text: &str| receive(&mut text.as_bytes(), dir.path());
        let modules = read("3 a.jar\nabc16 modules\nx\ta.jar\nx\ta.jar\n").unwrap();
        assert_eq!(modules["x"], ["a.jar"]);
        let flood = "0 a.jar\n".repeat(FRAME_LIMIT + 1);
        for bad in [
            "1 ../a.jar\nx",
            "1 .a.jar\nx",
            "1 a.sh\nx",
            "5 a.jar\nx",
            "4 modules\n\tb\n",
            "5000000 modules\n",
            "9999999999 a.jar\n",
            &flood,
        ] {
            assert!(read(bad).is_err(), "{bad:.40?}");
        }
    }
}

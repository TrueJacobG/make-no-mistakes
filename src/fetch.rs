//! Lets a project's own Gradle build download its libraries. The build runs with network access,
//! so it gets a disposable container, a copy of the source and no writable host folder.
use crate::{
    Result, sandbox,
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
gradle --no-daemon --no-parallel "$@" --quiet \
  --init-script /snapshot/Fetch.gradle -Dorg.gradle.jvmargs=-Xmx1g \
  -Dorg.gradle.java.installations.auto-download=false mnmFetch >/dev/null 2>../log \
  || { tail -c 65536 ../log >&2; exit 41; }
cd "$MNM_OUT"
for f in *; do
  [[ -f "$f" ]] || continue
  printf '%s %s\n' "$(stat -c %s "$f")" "$f"
  cat "$f"
done
"#;

const WHY_LIMIT: usize = 600;

/// The value as Java's `Properties` reads it, without the backslashes.
fn unescaped(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('u') => {
                let code = chars.by_ref().take(4).collect::<String>();
                out.extend(u32::from_str_radix(&code, 16).ok().and_then(char::from_u32));
            }
            Some(escaped) => out.push(escaped),
            None => {}
        }
    }
    out
}

/// Longest first, so that one value inside another cannot leave the rest of it behind.
fn longest_first(values: &mut Vec<String>) {
    values.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    values.dedup();
}

/// The values in a `gradle.properties` whose names say they are credentials. Java reads the
/// file as Latin-1, and a build may read it as UTF-8, so both readings are taken.
fn credentials(properties: &[u8]) -> Vec<String> {
    let latin = properties
        .iter()
        .map(|&b| char::from(b))
        .collect::<String>();
    let mut found = Vec::new();
    for text in [latin, String::from_utf8_lossy(properties).into_owned()] {
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            let mut line = line.trim_start().to_owned();
            if line.starts_with(['#', '!']) {
                continue;
            }
            // An odd number of backslashes at the end continues the line.
            while (line.len() - line.trim_end_matches('\\').len()) % 2 == 1 {
                line.pop();
                line.push_str(lines.next().unwrap_or_default().trim_start());
            }
            let Some(end) = line.find(|c: char| c == '=' || c == ':' || c.is_whitespace()) else {
                continue;
            };
            let (name, value) = line.split_at(end);
            let name = name.to_lowercase();
            if !["password", "token", "secret", "key", "credential", "auth"]
                .iter()
                .any(|word| name.contains(word))
            {
                continue;
            }
            let value = value.trim_start();
            let value = value.strip_prefix(['=', ':']).unwrap_or(value).trim();
            found.extend([value.to_owned(), unescaped(value)]);
        }
    }
    found.retain(|value| value.len() >= 4);
    longest_first(&mut found);
    found
}

/// The credentials in every `gradle.properties` the container was given.
fn staged_credentials(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            found.extend(staged_credentials(&path));
        } else if entry.file_name() == "gradle.properties" {
            found.extend(credentials(&fs::read(path).unwrap_or_default()));
        }
    }
    longest_first(&mut found);
    found
}

/// A URL can carry a password before the host and a signature after `?`.
fn redacted(word: &str) -> String {
    let Some((scheme, rest)) = word.split_once("://") else {
        return word.into();
    };
    let (at, query) = (rest.rfind('@'), rest.find('?'));
    // A `?` before an `@` may belong to a password or to a query, so nothing is kept.
    if matches!((at, query), (Some(at), Some(query)) if query < at) {
        return format!("{scheme}://***");
    }
    let (user, rest) = match at {
        Some(at) => ("***@", &rest[at + 1..]),
        None => ("", rest),
    };
    match rest.split_once('?') {
        Some((rest, _)) => format!("{scheme}://{user}{rest}?***"),
        None => format!("{scheme}://{user}{rest}"),
    }
}

/// Gradle's account of a failure: its last one, in case a script printed one too. It is the
/// project's text, so it is cut short and credentials are taken out.
fn why(log: &str, hidden: &[String]) -> Option<String> {
    let lines = log.lines().collect::<Vec<_>>();
    let found = lines
        .iter()
        .rposition(|line| *line == "* What went wrong:")?;
    let marker = |line: &&str| line.starts_with("* ") || line.starts_with("===");
    let mut kept = Vec::<&str>::new();
    if let Some(place) = lines[..found].iter().rposition(marker)
        && lines[place] == "* Where:"
    {
        kept.extend(&lines[place + 1..found]);
    }
    kept.extend(lines[found + 1..].iter().take_while(|line| !marker(line)));
    let mut text = kept.join(" ").replace("/home/gradle/.gradle/work/", "");
    for value in hidden {
        text = text.replace(value, "***");
    }
    let text = text.replace(char::is_control, " ");
    let text = text
        .split_whitespace()
        .map(redacted)
        .collect::<Vec<_>>()
        .join(" ");
    Some(match text.char_indices().nth(WHY_LIMIT) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    })
}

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

/// The Gradle that the project's wrapper pins, when MNM can retry with it and it is not the
/// 8.14.3 already tried, and the official image that has it. Only digits and dots of the version
/// reach the image name.
fn pinned(wrapper: &str) -> Option<(String, String)> {
    let url = wrapper.lines().find_map(|line| {
        let value = line.trim_start().strip_prefix("distributionUrl")?;
        value.trim_start().strip_prefix(['=', ':'])
    })?;
    let file = url.trim().rsplit_once("/gradle-")?.1;
    let version = file
        .strip_suffix("-bin.zip")
        .or_else(|| file.strip_suffix("-all.zip"))?;
    let parts = version
        .split('.')
        .map(|part| {
            part.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| part.parse::<u32>().ok())?
        })
        .collect::<Option<Vec<_>>>()?;
    let (&[major, minor] | &[major, minor, _]) = parts.as_slice() else {
        return None;
    };
    let jdk = match (major, minor) {
        (4, 9..) => 8,
        (5 | 6, _) | (7, 0..=2) => 11,
        (7, _) | (8, 0..=4) => 17,
        (8, _) if parts != [8, 14, 3] => 21,
        _ => return None,
    };
    // Written from the numbers, so the project cannot pad it with zeros to any length.
    let version = parts
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(".");
    let image = format!("mirror.gcr.io/library/gradle:{version}-jdk{jdk}");
    Some((version, image))
}

/// The jars a build resolved, or the log of a build that failed.
type Built = std::result::Result<(BTreeMap<String, Vec<String>>, tempfile::TempDir), String>;

/// Runs the Gradle build of one side and keeps the jars it resolves. A project that pins an
/// different Gradle, and fails with the one in `image`, is built again with its own.
pub fn fetch(repo: &str, rev: &str, image: &str) -> Result<Libraries> {
    let staged = scratch()?;
    let source = staged.path().join("source");
    let inputs = export(repo, rev, &source)?;
    fs::write(
        staged.path().join("Fetch.gradle"),
        include_str!("../java/Fetch.gradle"),
    )?;
    let done = |(modules, dir)| Libraries {
        modules,
        dir,
        inputs,
    };
    let said = |log: &str| {
        let said = why(log, &staged_credentials(&source));
        said.map_or(String::new(), |said| format!(". Gradle said: {said}"))
    };
    let flags = ["--no-configuration-cache", "--no-watch-fs"];
    let log = match build(staged.path(), image, &flags)? {
        Ok(built) => return Ok(done(built)),
        Err(log) => log,
    };
    let failed = "dependency fetch failed: the Gradle build did not succeed";
    let wrapper = fs::read_to_string(source.join("gradle/wrapper/gradle-wrapper.properties"));
    let Some((version, tag)) = pinned(&wrapper.unwrap_or_default()) else {
        return Err(format!("{failed}{}", said(&log)).into());
    };
    // MNM's own words come before Gradle's, which the project can write.
    let Some(image) = sandbox::local(&tag) else {
        let advice = format!("This project pins Gradle {version}: run `docker pull {tag}`");
        return Err(format!(
            "{failed}. {advice} and MNM will retry with it{}",
            said(&log)
        )
        .into());
    };
    // Gradle before 7 does not know the two flags.
    let flags: &[&str] = if version.starts_with(['7', '8']) {
        &flags
    } else {
        &[]
    };
    match build(staged.path(), &image, flags)? {
        Ok(built) => Ok(done(built)),
        Err(log) => Err(format!(
            "dependency fetch failed: the Gradle {version} build did not succeed{}",
            said(&log)
        )
        .into()),
    }
}

fn build(staged: &Path, image: &str, flags: &[&str]) -> Result<Built> {
    let path = staged.to_str().ok_or("unsupported path")?;
    if path.contains([',', '"']) {
        return Err("unsupported mount path".into());
    }
    let folder = staged.file_name().and_then(|name| name.to_str());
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
            "bash",
        ])
        .args(flags)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // Read beside the output, so that a full pipe cannot stall the container.
    let mut errors = child.stderr.take().ok_or("missing error output")?;
    let log = std::thread::spawn(move || {
        let mut log = Vec::new();
        let _ = errors.by_ref().take(1 << 16).read_to_end(&mut log);
        let _ = std::io::copy(&mut errors, &mut std::io::sink());
        String::from_utf8_lossy(&log).into_owned()
    });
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
    let log = log.join().unwrap_or_default();
    let modules = modules?;
    match status.code() {
        Some(0) => Ok(Ok((modules, dir))),
        Some(41) => Ok(Err(log)),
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
    fn an_older_pinned_gradle_names_its_own_image() {
        let wrapper = |version: &str| {
            format!(
                "distributionBase=GRADLE_USER_HOME\n\
                 distributionUrl=https\\://services.gradle.org/distributions/gradle-{version}.zip\n"
            )
        };
        for (pin, tag) in [
            ("4.10.2-bin", "4.10.2-jdk8"),
            ("5.0-bin", "5.0-jdk11"),
            ("6.7.1-all", "6.7.1-jdk11"),
            ("7.2-bin", "7.2-jdk11"),
            ("7.5-bin", "7.5-jdk17"),
            ("8.0.2-bin", "8.0.2-jdk17"),
            ("8.4-bin", "8.4-jdk17"),
            ("8.5-all", "8.5-jdk21"),
            ("8.6-bin", "8.6-jdk21"),
        ] {
            let (version, image) = pinned(&wrapper(pin)).unwrap();
            assert_eq!(image, format!("mirror.gcr.io/library/gradle:{tag}"));
            assert!(pin.starts_with(&version), "{version}");
        }
        let padded = pinned(&wrapper("0000007.005-bin")).unwrap();
        assert_eq!(padded.1, "mirror.gcr.io/library/gradle:7.5-jdk17");
        for pin in [
            "4.8-bin",
            "3.5-bin",
            "8.14.3-bin",
            "9.6.1-all",
            "7.5-rc-1-bin",
            "7-bin",
            "7.5.1.2-bin",
            "7.5 --privileged-bin",
            "7..5-bin",
        ] {
            assert_eq!(pinned(&wrapper(pin)), None, "{pin}");
        }
        assert_eq!(pinned(""), None);
    }

    #[test]
    fn a_failed_build_says_why_without_credentials() {
        let log = "FAILURE: Build failed with an exception.\n\n\
            * Where:\nBuild file '/home/gradle/.gradle/work/build.gradle' line: 22\n\n\
            * What went wrong:\nA problem occurred evaluating root project 'x'.\n\
            > Could not GET 'https://me:hunter22@repo.invalid/a.pom?sig=abc'.\u{1b}[0m s3cr3t-value\n\n\
            * Try:\n> Run with --stacktrace.\n";
        let properties = b"repoPassword=s3cr3t-value\norg.gradle.jvmargs=-Xmx1g\n";
        let secrets = credentials(properties);
        assert_eq!(
            why(log, &secrets).unwrap(),
            "Build file 'build.gradle' line: 22 A problem occurred evaluating root project 'x'. \
             > Could not GET 'https://***@repo.invalid/a.pom?*** [0m ***"
        );
        assert_eq!(why("no failure block", &[]), None);
        let long = format!("* What went wrong:\n{}\n", "é".repeat(2000));
        assert_eq!(why(&long, &[]).unwrap().chars().count(), WHY_LIMIT + 1);
        // What a script printed before Gradle's own report is not taken for it.
        let two = "* What went wrong:\nfake\n\n* What went wrong:\nreal\n====\n";
        assert_eq!(why(two, &[]).unwrap(), "real");
    }

    #[test]
    fn credentials_are_found_however_they_are_written() {
        let secrets = credentials(
            b"# caf\xe9\nrepoKey=build\nrepoPassword build-2024\napi.token: abc\\=\\=\n\
              long.secret=first\\\n    second\nwide.secret=\\u0041BCDE\nplain.password=caf\xc3\xa9-pass\n",
        );
        for secret in ["build-2024", "abc==", "firstsecond", "ABCDE", "café-pass"] {
            assert!(secrets.iter().any(|s| s == secret), "{secret} {secrets:?}");
        }
        let log = "* What went wrong:\nbad build-2024 here\n";
        assert_eq!(why(log, &secrets).unwrap(), "bad *** here");
        for url in [
            "https://u:ab/cd@host/x",
            "https://u:ab?cd@host/x",
            "https://host/x?sig=ab@cd",
        ] {
            let said = redacted(url);
            assert!(!said.contains("ab") && !said.contains("cd"), "{said}");
        }
    }

    #[test]
    fn credentials_come_from_every_properties_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("app")).unwrap();
        fs::write(dir.path().join("gradle.properties"), "a.token=root-one\n").unwrap();
        fs::write(
            dir.path().join("app/gradle.properties"),
            "b.token=nested-one\n",
        )
        .unwrap();
        let mut secrets = staged_credentials(dir.path());
        secrets.sort();
        assert_eq!(secrets, ["nested-one", "root-one"]);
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

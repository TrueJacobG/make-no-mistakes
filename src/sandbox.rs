use crate::{Result, Target, scenario};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    time::Duration,
};

static CONTAINER_SEQ: AtomicU64 = AtomicU64::new(0);

pub const IMAGE: &str = "mirror.gcr.io/library/gradle:8.14.3-jdk21";
const SCRIPT: &str = r#"
set -eu
cd /tmp
mkdir buildrun tool work harness
javac -proc:none -d tool /snapshot/Build.java || exit 32
cd buildrun
java -Xmx256m -cp /tmp/tool Build /snapshot /tmp/buildrun/classes || exit 31
if [[ "$1" == "@junit4" || "$1" == "@junit5" ]]; then
  if [[ "$1" == "@junit5" ]]; then
    cp=/snapshot/platform.jar
    echo "329bd10288875a74d04c9ca6b7c9889c265ddf87b21a9ea42a7f7392f391472a  $cp" | sha256sum --check --status || exit 35
    runner=PlatformRun
  else
    cp=/opt/gradle/lib/junit-4.13.2.jar:/opt/gradle/lib/hamcrest-core-1.3.jar
    runner=TestRun
  fi
  javac -proc:none -cp "$cp" -d /tmp/tool "/snapshot/$runner.java" /snapshot/Trace.java || exit 32
  mapfile -d '' tests < <(find /snapshot/src/test/java -type f -name '*.java' -print0)
  javac -proc:none -cp "/tmp/tool:$cp:classes/0" -d tests "${tests[@]}" || exit 36
  java -Xmx256m -Duser.language=en -Duser.country=US -Duser.timezone=UTC -cp "/tmp/tool:$cp:classes/0:tests" "$runner" tests "$(cat /snapshot/count)" "$(cat /snapshot/only 2>/dev/null || true)" || exit 37
  exit 0
fi
javac -proc:none /snapshot/Probe.java -d . || exit 32
cp=".:$(cat classpath)"
if [[ "$1" == "@inventory" ]]; then
  cat uncompiled
  : >members
  if [[ -f /snapshot/outline ]]; then
    javac -proc:none -d /tmp/tool /snapshot/Outline.java || exit 32
    java -Xmx256m -cp /tmp/tool Outline /snapshot >members || exit 34
  fi
  cat members
  if [[ -f /snapshot/explain-all ]]; then echo '*' >members; fi
  for i in $(cat compiled); do
    echo "module $i"
    java -Xmx96m -cp ".:$(cat "classpath-$i")" Probe "/tmp/buildrun/classes/$i" /tmp/buildrun/members || exit 33
  done
  echo end
  exit 0
fi
if [[ "$1" == "@cases" ]]; then
  used=0
  while IFS=' ' read -r id module mode owner ctor_kind method kind may_defer; do
    echo "run $id"
    # Targets that may be deferred come last. They may not use up the time or output of the run.
    if ((may_defer)) && ((SECONDS >= 60 || used >= 1800000)); then
      echo late
      echo done
      continue
    fi
    rm -f /tmp/harness/out.1 /tmp/harness/out.2
    ok=1
    for run in 1 2; do
      (cd /tmp/work && timeout -k 1s 8s java -Xmx96m -Dmnm.out="/tmp/harness/out.$run" -Duser.language=en -Duser.country=US -Duser.timezone=UTC -cp "/tmp/buildrun:$(cat "/tmp/buildrun/classpath-$module")" Probe "$owner" "$mode" "$ctor_kind" "$method" "$kind" "$run" @cases "/snapshot/cases-$id" </dev/null >/dev/null 2>&1) || { ok=0; break; }
    done
    if [[ $ok -eq 0 || ! -f /tmp/harness/out.1 || -L /tmp/harness/out.1 || ! -f /tmp/harness/out.2 || -L /tmp/harness/out.2 ]]; then
      echo failed
    else
      size=$(( $(stat -c %s /tmp/harness/out.1) + $(stat -c %s /tmp/harness/out.2) ))
      if ((may_defer)) && ((used + size > 1800000)); then
        echo late
        used=1800000
      else
        cat /tmp/harness/out.1 /tmp/harness/out.2
        used=$((used + size))
      fi
    fi
    rm -f /tmp/harness/out.1 /tmp/harness/out.2
    echo done
  done </snapshot/plan
  echo end
  exit 0
fi
for run in 1 2; do
  java -Xmx96m -Duser.language=en -Duser.country=US -Duser.timezone=UTC -cp "$cp" Probe "$1" "$2" "$3" "$run" "${@:4}" || exit 33
done
"#;
pub fn image() -> Result<String> {
    local(IMAGE).ok_or_else(|| "isolation unavailable: pull the required Gradle image first".into())
}

/// The ID of an image that is already on this machine.
pub fn local(tag: &str) -> Option<String> {
    let output = Command::new("docker")
        .args(["image", "inspect", "--format", "{{.Id}}", tag])
        .output()
        .ok()?;
    let id = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (output.status.success() && id.starts_with("sha256:")).then_some(id)
}

pub fn execute(dir: &Path, target: &Target, inputs: &[i64], image: &str) -> Result<Vec<Value>> {
    let args = [
        target.class.clone(),
        target.method.clone(),
        target.kind.clone(),
    ];
    let data = run(dir, &args, inputs, image)?;
    parse(&data, inputs)
}

pub fn batch(dir: &Path, mode: &str, image: &str) -> Result<String> {
    run(dir, &[mode.into()], &[], image)
}

fn kill(container: &str) {
    let _ = Command::new("docker").args(["kill", container]).output();
}

fn run(dir: &Path, args: &[String], inputs: &[i64], image: &str) -> Result<String> {
    let path = dir.to_str().ok_or("unsupported path")?;
    if path.contains([',', '"']) {
        return Err("unsupported mount path".into());
    }
    let container = format!(
        "mnm-run-{}-{}",
        std::process::id(),
        CONTAINER_SEQ.fetch_add(1, Ordering::Relaxed)
    );
    let mut child = Command::new("docker")
        .args([
            "run",
            "--rm",
            "--name",
            &container,
            "--pull=never",
            "--init",
            "--network=none",
            "--read-only",
            "--cap-drop=ALL",
            "--security-opt=no-new-privileges",
            "--user=1000:1000",
            "--memory=1g",
            "--memory-swap=1g",
            "--cpus=1",
            "--pids-limit=160",
            "--ulimit",
            "nofile=512:512",
            "--log-driver=none",
            "--env",
            "HTTP_PROXY=",
            "--env",
            "http_proxy=",
            "--env",
            "HTTPS_PROXY=",
            "--env",
            "https_proxy=",
            "--env",
            "ALL_PROXY=",
            "--env",
            "all_proxy=",
            "--env",
            "FTP_PROXY=",
            "--env",
            "ftp_proxy=",
            "--env",
            "NO_PROXY=",
            "--env",
            "no_proxy=",
            "--tmpfs",
            "/tmp:rw,nosuid,nodev,size=384m,mode=1777",
            // The image declares this path as a volume. Without a mount over it, Docker adds an
            // unlimited writable disk volume.
            "--tmpfs",
            "/home/gradle/.gradle:rw,nosuid,nodev,size=16m,mode=1777",
            "--env",
            "HOME=/tmp",
            "--env",
            "JAVA_TOOL_OPTIONS=-Duser.home=/tmp",
            "--mount",
            &format!("type=bind,src={path},dst=/snapshot,readonly"),
            "--entrypoint",
            "timeout",
            image,
            "--kill-after=3s",
            "90s",
            "bash",
            "-c",
            SCRIPT,
            "mnm",
        ])
        .args(args)
        .args(inputs.iter().map(i64::to_string))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    // Project code runs as the same user as `timeout`, so enforce the deadline from the host.
    let (finished, deadline) = mpsc::channel::<()>();
    let name = container.clone();
    let watchdog = std::thread::spawn(move || {
        if deadline.recv_timeout(Duration::from_secs(105)) == Err(RecvTimeoutError::Timeout) {
            kill(&name);
        }
    });
    let mut data = Vec::new();
    let mut stream = child.stdout.take().ok_or("missing output")?;
    let read = stream.by_ref().take(2_000_001).read_to_end(&mut data);
    if data.len() > 2_000_000 {
        kill(&container);
    }
    let _ = std::io::copy(&mut stream, &mut std::io::sink());
    let status = child.wait()?;
    drop(finished);
    let _ = watchdog.join();
    read?;
    if data.len() > 2_000_000 {
        return Err("output limit reached".into());
    }
    if !status.success() {
        return Err(match status.code() {
            Some(31) => "Java compilation failed in isolated subset",
            Some(32) => "helper compilation failed",
            Some(33) => "unsupported method or invocation failed",
            Some(34) => "cannot outline the changed sources",
            Some(124 | 137) => "execution limit reached",
            _ => "isolation unavailable or sandbox failed",
        }
        .into());
    }
    Ok(String::from_utf8(data)?)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub result: Value,
    /// `None` for static methods; `Some(map)` for instance methods where `None` means unreadable (`?`).
    pub state: Option<BTreeMap<String, Option<String>>>,
    /// Digests of the buffer arguments the call changed, by position among all the inputs.
    pub arguments: BTreeMap<usize, String>,
}

/// Reads the changed fields a scenario wrote, in hex: what each held before and after, the names
/// of those that hold something not written, and the earlier calls that changed nothing.
fn changes(raw: &str) -> Result<Altered> {
    let invalid = "invalid observation";
    if !raw.len().is_multiple_of(4) || !raw.is_ascii() {
        return Err(invalid.into());
    }
    let units = (0..raw.len())
        .step_by(4)
        .map(|i| u16::from_str_radix(&raw[i..i + 4], 16))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let written = comparable(serde_json::from_str(&String::from_utf16(&units)?)?);
    let (Some(before), Some(after), Some(unread), Some(idle)) = (
        written["before"].as_object(),
        written["after"].as_object(),
        written["unread"].as_array(),
        written["idle"].as_array(),
    ) else {
        return Err(invalid.into());
    };
    Ok(Altered {
        changed: scenario::differences(before, after),
        unread: unread.clone(),
        idle: idle.clone(),
    })
}

struct Altered {
    changed: Vec<Value>,
    unread: Vec<Value>,
    /// Which earlier calls changed nothing.
    idle: Vec<Value>,
}

/// Puts a written value into the one shape that compares: a whole number has no fraction, and
/// the values of a set and the entries of a map are in one order.
pub fn comparable(value: Value) -> Value {
    match value {
        Value::Number(n) => match n.as_f64() {
            // Every whole number in this range is exactly one `i64`.
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 9e18 => json!(f as i64),
            _ => Value::Number(n),
        },
        Value::Array(items) => items.into_iter().map(comparable).collect(),
        Value::Object(map) => {
            let unordered = ["set", "map"]
                .into_iter()
                .find(|key| map.contains_key(*key));
            let unordered = unordered.filter(|_| map.len() == 1);
            let mut map: serde_json::Map<_, _> =
                map.into_iter().map(|(k, v)| (k, comparable(v))).collect();
            if let Some(Value::Array(items)) = unordered.and_then(|key| map.get_mut(key)) {
                items.sort_by_cached_key(Value::to_string);
            }
            Value::Object(map)
        }
        other => other,
    }
}

/// Reads `class layout digest`, and after a line break what the value holds, when that was asked
/// for. A layout of "-" and a digest of "?" are left out.
fn returned(text: &str) -> Result<Value> {
    let invalid = "invalid observation";
    let (text, holds) = match text.split_once('\n') {
        Some((head, holds)) => (head, Some(holds)),
        None => (text, None),
    };
    let mut parts = text.rsplitn(3, ' ');
    let (digest, layout, class) = (parts.next(), parts.next(), parts.next());
    let (Some(digest), Some(layout), Some(class)) = (digest, layout, class) else {
        return Err(invalid.into());
    };
    let mut result = json!({"type":"object","value":class});
    if digest != "?" {
        if !valid_digest(digest) {
            return Err(invalid.into());
        }
        result["digest"] = json!(digest);
    }
    if layout != "-" {
        result["layout"] = json!(layout);
    }
    if let Some(holds) = holds {
        result["holds"] = comparable(serde_json::from_str(holds)?);
    }
    Ok(result)
}

/// A buffer's digest, or an object's with a short one of its field layout after a slash.
fn valid_argument(text: &str) -> bool {
    match text.split_once('/') {
        Some((digest, layout)) => {
            valid_digest(digest)
                && layout.len() == 8
                && layout.bytes().all(|b| b.is_ascii_hexdigit())
        }
        None => valid_digest(text),
    }
}

fn valid_digest(raw: &str) -> bool {
    raw.len() == 32
        && raw
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn parse_fields_header(line: &str) -> Result<Vec<String>> {
    let raw = line
        .strip_prefix("fields:")
        .ok_or("missing fields header")?;
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let mut seen = BTreeSet::new();
    let mut names = Vec::new();
    for name in raw.split(',') {
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| (0x21..=0x7e).contains(&b) && !matches!(b, b':' | b'?'))
            || !seen.insert(name)
        {
            return Err("invalid fields header".into());
        }
        names.push(name.to_owned());
    }
    Ok(names)
}

pub fn parse(data: &str, inputs: &[i64]) -> Result<Vec<Value>> {
    Ok(parse_observations(data, inputs, false, false, false)?
        .into_iter()
        .map(|obs| obs.result)
        .collect())
}

/// The position that stands for static fields among the written inputs. Inputs take 0 to 7.
pub const STATIC_STATE: usize = 8;

/// Marks what a static write was seen with, ahead of the layout that follows the '/'.
fn in_one_order(mark: &str, order: char) -> String {
    match mark.split_once('/') {
        Some((held, layout)) => format!("{held}{order}/{layout}"),
        None => mark.to_owned(),
    }
}

pub fn parse_observations(
    data: &str,
    inputs: &[i64],
    with_state: bool,
    is_ctor: bool,
    allow_ctor_throw: bool,
) -> Result<Vec<Observation>> {
    let [forward, backward] = passes(data, inputs, with_state, is_ctor, allow_ctor_throw, false)?;
    if forward != backward {
        return Err("unstable observations across clean JVM runs".into());
    }
    Ok(forward)
}

/// What each scenario of a run did. One that answered differently in the other order is left out.
pub fn parse_scenarios(data: &str, count: usize) -> Result<Vec<Option<Observation>>> {
    let inputs = (0..count as i64).collect::<Vec<_>>();
    let [forward, backward] = passes(data, &inputs, true, false, true, true)?;
    let same = forward.into_iter().zip(backward);
    Ok(same.map(|(a, b)| (a == b).then_some(a)).collect())
}

/// What the run saw in the two orders, both by input.
fn passes(
    data: &str,
    inputs: &[i64],
    with_state: bool,
    is_ctor: bool,
    allow_ctor_throw: bool,
    scenarios: bool,
) -> Result<[Vec<Observation>; 2]> {
    let mut lines = data.lines();
    let mut passes = Vec::new();
    for reverse in [false, true] {
        let field_names = if with_state {
            Some(parse_fields_header(
                lines.next().ok_or("missing fields header")?,
            )?)
        } else {
            None
        };
        let mut pass = Vec::new();
        for i in 0..inputs.len() {
            let n = if reverse {
                inputs[inputs.len() - 1 - i]
            } else {
                inputs[i]
            };
            let mut fields: Vec<&str> = lines
                .next()
                .ok_or("missing observation")?
                .split(':')
                .collect();
            let mut altered = None;
            if let Some(raw) = fields.last().and_then(|field| field.strip_prefix('!')) {
                if !scenarios || raw.len() > 100_000 {
                    return Err("invalid observation".into());
                }
                altered = Some(changes(raw)?);
                fields.pop();
            }
            let mut arguments = BTreeMap::new();
            if let Some(raw) = fields.last().and_then(|field| field.strip_prefix('@')) {
                for entry in raw.split(',') {
                    let (position, digest) =
                        entry.split_once('=').ok_or("invalid argument digest")?;
                    // Inputs are numbered. "s" stands for static fields.
                    let position: usize = if position == "s" {
                        STATIC_STATE
                    } else {
                        match position.parse()? {
                            input if input < STATIC_STATE => input,
                            _ => return Err("invalid argument digest".into()),
                        }
                    };
                    if !(matches!(digest, "unread" | "shared") || valid_argument(digest))
                        || arguments.insert(position, digest.to_owned()).is_some()
                    {
                        return Err("invalid argument digest".into());
                    }
                }
                fields.pop();
            }
            let mut row = fields.into_iter();
            if row.next() != Some(n.to_string().as_str()) {
                return Err("observation mismatch".into());
            }
            let kind = row.next().ok_or("missing channel")?;
            if !matches!(
                kind,
                "null"
                    | "void"
                    | "new"
                    | "throw"
                    | "ctor_throw"
                    | "input_throw"
                    | "setup_failed"
                    | "enum"
                    | "object"
                    | "java.lang.String"
                    | "java.lang.Boolean"
                    | "java.lang.Byte"
                    | "java.lang.Character"
                    | "java.lang.Short"
                    | "java.lang.Integer"
                    | "java.lang.Long"
                    | "java.lang.Float"
                    | "java.lang.Double"
                    | "java.math.BigDecimal"
                    | "java.time.LocalDate"
                    | "java.time.LocalDateTime"
                    | "java.time.Instant"
                    | "java.time.YearMonth"
                    | "boolean"
                    | "char"
                    | "int"
                    | "long"
                    | "byte"
                    | "short"
                    | "float"
                    | "double"
            ) {
                return Err("invalid channel".into());
            }
            if is_ctor && !matches!(kind, "new" | "throw" | "input_throw") {
                return Err("invalid channel".into());
            }
            if kind == "new" && !is_ctor {
                return Err("invalid channel".into());
            }
            if kind == "setup_failed" && (!with_state || is_ctor) {
                return Err("invalid channel".into());
            }
            if kind == "ctor_throw" && (!with_state || is_ctor || !allow_ctor_throw) {
                return Err("invalid channel".into());
            }
            let raw = row.next().ok_or("missing result")?;
            // An object's line also carries what it holds.
            let longest = if kind == "object" { 4200 } else { 2048 };
            if raw.len() > longest || !raw.len().is_multiple_of(4) || !raw.is_ascii() {
                return Err("invalid observation".into());
            }
            if kind == "new" && !raw.is_empty() {
                return Err("invalid observation".into());
            }
            let state = if let Some(names) = &field_names {
                let raw_digests = row.next().ok_or("missing state digests")?;
                if row.next().is_some() {
                    return Err("invalid observation".into());
                }
                if matches!(kind, "ctor_throw" | "input_throw" | "setup_failed")
                    || (is_ctor && kind == "throw")
                {
                    if !raw_digests.is_empty() {
                        return Err("invalid state digest count".into());
                    }
                    None
                } else {
                    let digests = if raw_digests.is_empty() {
                        Vec::new()
                    } else {
                        raw_digests.split(',').collect::<Vec<_>>()
                    };
                    if digests.len() != names.len() {
                        return Err("invalid state digest count".into());
                    }
                    let mut map = BTreeMap::new();
                    for (name, digest) in names.iter().zip(digests) {
                        let parsed = if digest == "?" {
                            None
                        } else if valid_digest(digest) {
                            Some(digest.to_owned())
                        } else {
                            return Err("invalid state digest".into());
                        };
                        map.insert(name.clone(), parsed);
                    }
                    Some(map)
                }
            } else {
                if row.next().is_some() {
                    return Err("invalid observation".into());
                }
                None
            };
            let units = (0..raw.len())
                .step_by(4)
                .map(|i| u16::from_str_radix(&raw[i..i + 4], 16))
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let result = match String::from_utf16(&units) {
                _ if kind == "object" => returned(&String::from_utf16_lossy(&units))?,
                Ok(text) => json!({"type":kind,"value":text}),
                // Half of a character pair is not text. The units keep two such results apart.
                Err(_) => {
                    json!({"type":kind,"value":String::from_utf16_lossy(&units),"utf16":raw})
                }
            };
            let mut result = result;
            if let Some(altered) = altered {
                result["changes"] = altered.changed.into();
                if !altered.unread.is_empty() {
                    result["unread"] = altered.unread.into();
                }
                if !altered.idle.is_empty() {
                    result["idle"] = altered.idle.into();
                }
            }
            pass.push(Observation {
                result,
                state,
                arguments,
            });
        }
        if reverse {
            pass.reverse()
        }
        passes.push(pass);
    }
    if lines.next().is_some() {
        return Err("unexpected helper output".into());
    }
    // What a call leaves in a static field can depend on the calls before it.
    let [forward, backward] = passes.as_mut_slice() else {
        return Err("unexpected helper output".into());
    };
    for (a, b) in forward.iter_mut().zip(backward) {
        let marks = (
            a.arguments.get(&STATIC_STATE),
            b.arguments.get(&STATIC_STATE),
        );
        let merged = match marks {
            (None, None) => continue,
            (Some(x), Some(y)) if x == y => x.clone(),
            // A write of the value already there shows in one order only. Which one is kept,
            // because both versions run the same orders.
            (Some(x), None) => in_one_order(x, 'f'),
            (None, Some(y)) => in_one_order(y, 'r'),
            // The write cannot be compared. The result of the call still is.
            _ => "unread".into(),
        };
        a.arguments.insert(STATIC_STATE, merged.clone());
        b.arguments.insert(STATIC_STATE, merged);
    }
    // A write that depends on the order anywhere, such as a running total, can agree on the
    // middle call by chance. None of the method's writes are compared then.
    let ordered = |rows: &[Observation]| {
        rows.iter().any(|o| {
            o.arguments
                .get(&STATIC_STATE)
                .is_some_and(|d| d == "unread")
        })
    };
    if ordered(&passes[0]) {
        for mark in passes
            .iter_mut()
            .flatten()
            .filter_map(|o| o.arguments.get_mut(&STATIC_STATE))
        {
            *mark = "unread".into();
        }
    }
    passes
        .try_into()
        .map_err(|_| "unexpected helper output".into())
}
#[test]
fn rejects_partial_or_unstable() {
    assert!(parse("1:int:0031\n2:int:0032\n2:int:0032\n1:int:0031\n", &[1, 2]).is_ok());
    assert!(parse("1:int:0031\n", &[1]).is_err());
    assert!(parse("1:int:0031\n1:int:0032\n", &[1]).is_err());
    assert!(parse("1:int:0031\n1:int:0031\n", &[1]).is_ok());
    assert!(parse("0:void:\n0:void:\n", &[0]).is_ok());
}

#[test]
fn keeps_half_a_character_apart_from_every_text() {
    let value = |hex: &str| {
        let line = format!("0:char:{hex}\n");
        parse(&format!("{line}{line}"), &[0]).unwrap()[0].clone()
    };
    assert_eq!(
        value("d800"),
        json!({"type":"char","value":"\u{fffd}","utf16":"d800"})
    );
    // Neither another half nor the sign that stands in for it may look the same.
    assert_ne!(value("d800"), value("d801"));
    assert_eq!(value("fffd"), json!({"type":"char","value":"\u{fffd}"}));
}

#[test]
fn parses_object_arguments_and_refused_input_objects() {
    let d1 = "0123456789abcdef0123456789abcdef";
    let twice = |line: &str| format!("fields:x\n{line}\nfields:x\n{line}\n");
    let parse = |line: &str| parse_observations(&twice(line), &[0], true, false, false);
    let parsed = parse(&format!("0:void::7:@0={d1}/0123abcd"));
    assert!(parsed.is_err(), "a state field that was not declared");
    let refused = parse("0:input_throw:0065:").unwrap();
    assert_eq!(refused[0].result["type"], "input_throw");
    let plain =
        |line: &str| parse_observations(&format!("{line}\n{line}\n"), &[0], false, false, false);
    let changed = plain(&format!("0:void::@0={d1}/0123abcd")).unwrap();
    assert_eq!(changed[0].arguments[&0], format!("{d1}/0123abcd"));
    assert!(plain("0:void::@0=unread").is_ok());
    assert!(plain("0:void::@0=shared").is_ok());
    assert!(plain(&format!("0:void::@0={d1}/xyz")).is_err());
}

#[test]
fn parses_argument_digests_and_rejects_bad_or_unstable_ones() {
    let d1 = "0123456789abcdef0123456789abcdef";
    let d2 = "fedcba9876543210fedcba9876543210";
    let twice = |line: &str| format!("{line}\n{line}\n");
    let parsed = parse_observations(
        &twice(&format!("0:void::@1={d1}")),
        &[0],
        false,
        false,
        false,
    );
    assert_eq!(parsed.unwrap()[0].arguments[&1], d1);
    for bad in [
        format!("0:void::@{d1}"),
        format!("0:void::@8={d1}"),
        format!("0:void::@0={d1},0={d1}"),
        "0:void::@0=?".to_owned(),
    ] {
        assert!(
            parse_observations(&twice(&bad), &[0], false, false, false).is_err(),
            "{bad}"
        );
    }
    let unstable = format!("0:void::@0={d1}\n0:void::@0={d2}\n");
    assert!(parse_observations(&unstable, &[0], false, false, false).is_err());
}

#[test]
fn parses_state_digests_and_rejects_bad_or_unstable_state() {
    let d1 = "0123456789abcdef0123456789abcdef";
    let d2 = "fedcba9876543210fedcba9876543210";
    let ok = format!("fields:a,b\n0:void::{d1},?\nfields:a,b\n0:void::{d1},?\n");
    let obs = parse_observations(&ok, &[0], true, false, false).unwrap();
    let state = obs[0].state.as_ref().unwrap();
    assert_eq!(state["a"], Some(d1.to_owned()));
    assert_eq!(state["b"], None);
    let empty = "fields:\n0:int:0031:\nfields:\n0:int:0031:\n";
    assert!(
        parse_observations(empty, &[0], true, false, false).unwrap()[0]
            .state
            .as_ref()
            .unwrap()
            .is_empty()
    );
    let zero_field_throw = "fields:\n0:throw:0065:\nfields:\n0:throw:0065:\n";
    assert!(
        parse_observations(zero_field_throw, &[0], true, false, false).unwrap()[0]
            .state
            .as_ref()
            .unwrap()
            .is_empty()
    );
    let unstable = format!("fields:a\n0:void::{d1}\nfields:a\n0:void::{d2}\n");
    assert!(parse_observations(&unstable, &[0], true, false, false).is_err());
    let bad_count = format!("fields:a,b\n0:void::{d1}\nfields:a,b\n0:void::{d1}\n");
    assert!(parse_observations(&bad_count, &[0], true, false, false).is_err());
    let bad_hex = "fields:a\n0:void::NOTHEX\nfields:a\n0:void::NOTHEX\n";
    assert!(parse_observations(bad_hex, &[0], true, false, false).is_err());
    let dup = format!("fields:a,a\n0:void::{d1},{d1}\nfields:a,a\n0:void::{d1},{d1}\n");
    assert!(parse_observations(&dup, &[0], true, false, false).is_err());
    for bad in [
        format!("0:void::{d1}\n0:void::{d1}\n"),
        format!("other:a\n0:void::{d1}\nother:a\n0:void::{d1}\n"),
        format!("fields:a:b\n0:void::{d1}\nfields:a:b\n0:void::{d1}\n"),
        format!("fields:a?b\n0:void::{d1}\nfields:a?b\n0:void::{d1}\n"),
        format!("fields:a b\n0:void::{d1}\nfields:a b\n0:void::{d1}\n"),
        format!("fields:é\n0:void::{d1}\nfields:é\n0:void::{d1}\n"),
        format!("fields:a\n0:void::{d1}:\nfields:a\n0:void::{d1}:\n"),
    ] {
        assert!(
            parse_observations(&bad, &[0], true, false, false).is_err(),
            "{bad}"
        );
    }
    assert!(parse(&format!("0:void::{d1}\n0:void::{d1}\n"), &[0]).is_err());
}

#[test]
fn parses_returned_objects() {
    let line = |text: &str| {
        let units = text.encode_utf16();
        let raw = units.map(|u| format!("{u:04x}")).collect::<String>();
        format!("0:object:{raw}\n0:object:{raw}\n")
    };
    let digest = "0123456789abcdef0123456789abcdef";
    let parsed = |text: &str| parse_observations(&line(text), &[0], false, false, false);
    let read = parsed(&format!("demo.Money 1a.2b,3c.4d {digest}")).unwrap();
    let expected = json!({"type":"object","value":"demo.Money","layout":"1a.2b,3c.4d",
        "digest":digest});
    assert_eq!(read[0].result, expected);
    let unread = parsed("demo.Money - ?").unwrap();
    let expected = json!({"type":"object","value":"demo.Money"});
    assert_eq!(unread[0].result, expected);
    assert!(parsed("demo.Money").is_err());
    assert!(parsed("demo.Money - zz").is_err());
    // What it holds follows on a line of its own, when a question will show it.
    let holds = r#"{"object":"demo.Money","fields":{"rate":1.0,"of":{"set":["b","a"]}}}"#;
    let read = parsed(&format!("demo.Money - {digest}\n{holds}")).unwrap();
    let expected = json!({"object":"demo.Money","fields":{"rate":1,"of":{"set":["a","b"]}}});
    assert_eq!(read[0].result["holds"], expected);
    assert!(parsed(&format!("demo.Money - {digest}\nnot json")).is_err());
}

#[test]
fn parses_ctor_and_ctor_throw_channels() {
    let d1 = "0123456789abcdef0123456789abcdef";
    let ctor_ok = format!("fields:x\n0:new::{d1}\nfields:x\n0:new::{d1}\n");
    let obs = parse_observations(&ctor_ok, &[0], true, true, false).unwrap();
    assert_eq!(obs[0].result["type"], "new");
    assert_eq!(obs[0].state.as_ref().unwrap()["x"], Some(d1.to_owned()));
    assert!(parse_observations(&ctor_ok, &[0], true, false, false).is_err());
    assert!(parse_observations("0:new:\n0:new:\n", &[0], false, false, false).is_err());
    let ctor_bad_payload = format!("fields:x\n0:new:0065:{d1}\nfields:x\n0:new:0065:{d1}\n");
    assert!(parse_observations(&ctor_bad_payload, &[0], true, true, false).is_err());
    let ctor_bad_channel = format!("fields:x\n0:int:0031:{d1}\nfields:x\n0:int:0031:{d1}\n");
    assert!(parse_observations(&ctor_bad_channel, &[0], true, true, false).is_err());

    let ctor_fail = "fields:x\n0:throw:0065:\nfields:x\n0:throw:0065:\n";
    let obs = parse_observations(ctor_fail, &[0], true, true, false).unwrap();
    assert_eq!(obs[0].result["type"], "throw");
    assert!(obs[0].state.is_none());
    assert!(parse_observations(ctor_fail, &[0], true, false, false).is_err());
    let ctor_fail_with_digest =
        format!("fields:x\n0:throw:0065:{d1}\nfields:x\n0:throw:0065:{d1}\n");
    assert!(parse_observations(&ctor_fail_with_digest, &[0], true, true, false).is_err());

    let ctor_throw = "fields:x\n0:ctor_throw:0065:\nfields:x\n0:ctor_throw:0065:\n";
    let obs = parse_observations(ctor_throw, &[0], true, false, true).unwrap();
    assert_eq!(obs[0].result["type"], "ctor_throw");
    assert!(obs[0].state.is_none());
    assert!(parse_observations(ctor_throw, &[0], true, false, false).is_err());
    assert!(parse_observations(ctor_throw, &[0], true, true, true).is_err());
    assert!(
        parse_observations(
            "0:ctor_throw:0065\n0:ctor_throw:0065\n",
            &[0],
            false,
            false,
            true
        )
        .is_err()
    );
    let ctor_throw_with_digest =
        format!("fields:x\n0:ctor_throw:0065:{d1}\nfields:x\n0:ctor_throw:0065:{d1}\n");
    assert!(parse_observations(&ctor_throw_with_digest, &[0], true, false, true).is_err());
}

#[test]
#[ignore = "runs a disposable Java isolation canary in Docker"]
fn isolation_canary() -> Result<()> {
    let image = image()?;
    let tmp = tempfile::tempdir_in(std::env::current_dir()?)?;
    let dir = tmp.path().join("snapshot");
    let source = r#"
 public class Canary {
   public static int run(int input) throws Exception {
     if (!System.getenv().getOrDefault("HTTPS_PROXY","").isEmpty()) return 1;
     if (System.getenv("MNM_PRIVATE_SENTINEL") != null) return 2;
     if (java.nio.file.Files.isWritable(java.nio.file.Path.of("/snapshot/Probe.java"))) return 3;
     for (var nic : java.net.NetworkInterface.networkInterfaces().toList()) {
        if (nic.isUp() && !nic.isLoopback()) return 4;
     }
     var volume = java.nio.file.Path.of("/home/gradle/.gradle");
     if (java.nio.file.Files.exists(volume) && !java.nio.file.Files.getFileStore(volume).type().equals("tmpfs")) return 5;
     return input;
   }
 }
 "#;
    let snapshot = crate::Snapshot {
        rev: "canary".into(),
        main: std::collections::BTreeMap::from([(
            "src/main/java/Canary.java".to_owned(),
            source.to_owned(),
        )]),
        tests: Default::default(),
    };
    snapshot.stage(&dir)?;
    let target = Target {
        class: "Canary".into(),
        method: "run".into(),
        kind: "int".into(),
    };
    let results = execute(&dir, &target, &[17, 23], &image)?;
    assert_eq!(results[0]["value"], "17");
    assert_eq!(results[1]["value"], "23");
    Ok(())
}

#[test]
fn keeps_a_static_write_only_when_the_call_order_does_not_change_it() {
    let (d1, d2) = (
        "0123456789abcdef0123456789abcdef",
        "fedcba9876543210fedcba9876543210",
    );
    let row = |i: u8, mark: &str| format!("{i}:void::@s={mark}/0123abcd\n");
    let marks = |lines: [String; 4]| {
        parse_observations(&lines.concat(), &[0, 1], false, false, false)
            .unwrap()
            .iter()
            .map(|o| o.arguments.get(&STATIC_STATE).cloned())
            .collect::<Vec<_>>()
    };
    // The second order runs call 1 before call 0. Call 0 wrote what was already there.
    let once = [row(0, d1), "1:void:\n".into(), row(1, d2), row(0, d1)];
    assert_eq!(
        marks(once),
        [
            Some(format!("{d1}/0123abcd")),
            Some(format!("{d2}r/0123abcd"))
        ]
    );
    // One call that depends on the order leaves no write of the method to compare.
    let ordered = [row(0, d1), row(1, d1), row(1, d1), row(0, d2)];
    assert_eq!(
        marks(ordered),
        [Some("unread".into()), Some("unread".into())]
    );
}

//! Which methods and declarations differ between the two sides. The Java helper hashes the parsed
//! sources of the files that differ, so comments and formatting do not count.
use crate::{Result, Snapshot, snapshot};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

/// Module directory, binary class name and signature: `name(types)` or `declarations`.
pub type Member = (String, String, String);

/// What one side has under a `Member`. Overloads can share one.
#[derive(Default)]
struct Entry {
    hashes: Vec<String>,
    files: BTreeSet<String>,
}

/// The changed files of one side.
#[derive(Default)]
pub struct Outline {
    members: BTreeMap<Member, Entry>,
    /// Repository path by module and path below its source root, until the helper has read it.
    unread: BTreeMap<(String, String), String>,
    /// Members of the file the helper is listing.
    pending: Vec<Member>,
    modules: Vec<String>,
}

#[derive(Default)]
pub struct Unverified {
    pub changes: Vec<String>,
    pub files: BTreeSet<String>,
    /// Modules with a changed member or an unreadable file.
    pub edited: BTreeSet<String>,
}

impl Outline {
    /// Lists the sources of `s` that differ from `other` for the helper.
    pub fn request(s: &Snapshot, other: &Snapshot, staged: &Path) -> Result<Self> {
        let mut outline = Self {
            modules: s.modules().into_keys().map(str::to_owned).collect(),
            ..Self::default()
        };
        let mut list = String::new();
        for (path, source) in &s.main {
            let Some((module, _, file)) = snapshot::source_set(path) else {
                continue;
            };
            if file == "module-info.java" || other.main.get(path) == Some(source) {
                continue;
            }
            let index = outline.modules.iter().position(|m| m == module);
            let index = index.ok_or("unknown module")?;
            // The list has a line per file, so a name that breaks lines is left unread.
            if !file.contains(['\t', '\n', '\r']) {
                list.push_str(&format!("{index}\t{file}\n"));
            }
            outline
                .unread
                .insert((module.to_owned(), file.to_owned()), path.clone());
        }
        if !list.is_empty() {
            fs::write(staged.join("outline"), list)?;
        }
        Ok(outline)
    }

    /// Takes a line of the helper's output and says whether it was one.
    pub fn read(&mut self, line: &str) -> Result<bool> {
        let invalid = "invalid source outline";
        let Some((kind @ ("member" | "outlined"), rest)) = line.split_once(' ') else {
            return Ok(false);
        };
        let (index, rest) = rest.split_once(' ').ok_or(invalid)?;
        let module = self.modules.get(index.parse::<usize>()?).ok_or(invalid)?;
        if kind == "member" {
            let [class, signature, hash] = rest.split(' ').collect::<Vec<_>>()[..] else {
                return Err(invalid.into());
            };
            let key = (module.clone(), class.to_owned(), signature.to_owned());
            let entry = self.members.entry(key.clone()).or_default();
            entry.hashes.push(hash.into());
            self.pending.push(key);
        } else {
            let path = self.unread.remove(&(module.clone(), rest.to_owned()));
            let path = path.ok_or(invalid)?;
            for key in self.pending.drain(..) {
                let entry = self.members.entry(key).or_default();
                entry.files.insert(path.clone());
            }
        }
        Ok(true)
    }

    fn hashes(&self, key: &Member) -> Vec<&str> {
        let entry = self.members.get(key).into_iter();
        let mut hashes = entry
            .flat_map(|e| e.hashes.iter().map(String::as_str))
            .collect::<Vec<_>>();
        hashes.sort_unstable();
        hashes
    }

    /// How many declarations share `key` on this side: none, one, or several overloads.
    pub fn count(&self, key: &Member) -> usize {
        self.members.get(key).map_or(0, |entry| entry.hashes.len())
    }

    /// Whether a changed file of `module` could not be read, so its members are unknown.
    pub fn unread(&self, module: &str) -> bool {
        self.unread.keys().any(|(of, _)| of == module)
    }

    /// Members that are not the same on both sides.
    pub fn differing<'a>(before: &'a Self, after: &'a Self) -> BTreeSet<&'a Member> {
        let keys = before.members.keys().chain(after.members.keys());
        keys.filter(|key| before.hashes(key) != after.hashes(key))
            .collect()
    }

    /// Changed members that `compared` lacks, and files that could not be read.
    pub fn unverified(before: &Self, after: &Self, compared: &BTreeSet<Member>) -> Unverified {
        let mut out = Unverified::default();
        for key in Self::differing(before, after) {
            let sides = [before.members.get(key), after.members.get(key)];
            let (module, class, signature) = key;
            out.edited.insert(module.clone());
            // Overloads that share a key cannot be told apart, so comparing one covers none.
            let alone = sides.iter().all(|s| s.is_none_or(|e| e.hashes.len() <= 1));
            if compared.contains(key) && alone {
                continue;
            }
            out.changes.push(if signature == "declarations" {
                format!("{class} (declarations)")
            } else {
                format!("{class}.{signature}")
            });
            out.files
                .extend(sides.into_iter().flatten().flat_map(|e| e.files.clone()));
        }
        for ((module, _), path) in before.unread.iter().chain(&after.unread) {
            out.edited.insert(module.clone());
            out.files.insert(path.clone());
        }
        out.changes.sort();
        out.changes.dedup();
        out
    }
}

#[cfg(test)]
impl Outline {
    /// A side of one root module, from `class signature hash` lines.
    pub fn listing(members: &[&str]) -> Self {
        let mut outline = Self {
            modules: vec![String::new()],
            ..Self::default()
        };
        for member in members {
            assert!(outline.read(&format!("member 0 {member}")).unwrap());
        }
        outline
    }

    pub fn leave_unread(&mut self, file: &str) {
        let path = format!("src/main/java/{file}");
        self.unread.insert((String::new(), file.into()), path);
    }
}

/// How the helper writes a method, from its parameter types as reflection has them.
pub fn signature(method: &str, kind: &str) -> String {
    let params = kind
        .split(',')
        .map(|name| name.rsplit(['.', '$']).next().unwrap_or(name))
        .collect::<Vec<_>>();
    format!("{method}({})", params.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(lines: &[&str]) -> Outline {
        let mut outline = Outline {
            modules: vec![String::new()],
            unread: ["p/A.java", "p/B.java"]
                .map(|file| {
                    (
                        (String::new(), file.into()),
                        format!("src/main/java/{file}"),
                    )
                })
                .into(),
            ..Outline::default()
        };
        for line in lines {
            assert!(outline.read(line).unwrap(), "{line}");
        }
        outline
    }

    #[test]
    fn uncompared_members_and_unread_files_are_unverified() {
        let before = side(&[
            "member 0 p.A f(int) 1",
            "member 0 p.A g() 1",
            "member 0 p.A h(Mode) 1",
            "member 0 p.A h(Mode) 2",
            "outlined 0 p/A.java",
            "outlined 0 p/B.java",
        ]);
        let after = side(&[
            "member 0 p.A f(int) 2",
            "member 0 p.A h(Mode) 1",
            "member 0 p.A h(Mode) 3",
            "outlined 0 p/A.java",
        ]);
        let compared = BTreeSet::from(
            [signature("f", "int"), signature("h", "p.A$Mode")]
                .map(|s| (String::new(), "p.A".into(), s)),
        );
        let out = Outline::unverified(&before, &after, &compared);
        // `g` was removed, `h` hides an overload and `p/B.java` was not read on one side.
        assert_eq!(out.changes, ["p.A.g()", "p.A.h(Mode)"]);
        assert_eq!(
            out.files.into_iter().collect::<Vec<_>>(),
            ["src/main/java/p/A.java", "src/main/java/p/B.java"]
        );
        assert!(side(&[]).read("outlined 0 p/C.java").is_err());
    }

    #[test]
    fn a_name_that_would_break_the_list_stays_unread() {
        let snapshot = |source: &str| Snapshot {
            rev: String::new(),
            main: [("src/main/java/p/A\n0\tx.java".to_owned(), source.to_owned())].into(),
            tests: BTreeMap::new(),
        };
        let dir = tempfile::tempdir().unwrap();
        let outline = Outline::request(&snapshot("a"), &snapshot("b"), dir.path()).unwrap();
        assert_eq!(outline.unread.len(), 1);
        assert!(!dir.path().join("outline").exists());
    }
}

//! Whether a commit that has the tip of a branch in its history still has what
//! the branch did (ADR 0035). Things are deleted on it, so any doubt is a no.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::replay::undone;
use crate::taken::{MergePatch, OWN_MAX, changes, commits, edits, patch_between, patch_of_each};

/// Of a hundred lines a commit wrote in the files changed again since, how many
/// must still be there.
const LEFT_MIN: usize = 90;

/// What is left of a branch in a commit that has it in its history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    /// All of it, but for what was written again on top of it.
    Yes,
    /// One of its files is as if the branch had never been there.
    TakenBack,
    /// These files, as git names them, were changed again at the same place,
    /// and what is left there does not prove that the work was not undone first.
    ChangedAgain(Vec<String>),
}

/// Whether `head`, which has the commit `tip` in its history, still has what
/// the branch of `tip` did since it left `base`. Undoing the branch there would
/// change each of its files, else that file was taken back. Where undoing it
/// conflicts, the file was changed again, maybe after it was taken back: each
/// commit of the branch that wrote there must then have most of its lines left.
/// `None` when git cannot say.
#[must_use]
pub fn held(repo: &Path, base: &str, tip: &str, head: &str) -> Option<Held> {
    let undone = undone(repo, base, tip, head)?;
    if undone.own.iter().any(|file| !undone.undoing.contains(file)) {
        return Some(Held::TakenBack);
    }
    if undone.conflicts.is_empty() {
        return Some(Held::Yes);
    }
    // One under another name was moved since: its lines are not followed.
    let known = undone.conflicts.is_subset(&undone.own);
    if known && lines_left(repo, base, tip, head, &undone.fork, &undone.conflicts) == Some(true) {
        return Some(Held::Yes);
    }
    let names = undone.conflicts.iter();
    let mut names: Vec<_> = names
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect();
    names.sort();
    Some(Held::ChangedAgain(names))
}

type Line = (Vec<u8>, Vec<u8>);

/// Whether each commit of the branch that changed one of `files` still has
/// enough of the lines it wrote there. A line counts as often as there are more
/// of it in its file than when the branch started, so that one that was there
/// before proves nothing. `None` when one of these commits has no line to look
/// for, or when git does not say.
fn lines_left(
    repo: &Path,
    base: &str,
    tip: &str,
    head: &str,
    fork: &str,
    files: &HashSet<Vec<u8>>,
) -> Option<bool> {
    let own = commits(repo, OWN_MAX + 1, &[tip, "--not", base])?;
    // What a merge of more than two did by itself, git does not show.
    if own.is_empty() || own.len() > OWN_MAX || own.iter().any(|one| one.parents.len() > 2) {
        return None;
    }
    let paths: Vec<&str> = files
        .iter()
        .map(|f| std::str::from_utf8(f))
        .collect::<Result<_, _>>()
        .ok()?;
    let more = |to: &str| -> Option<HashMap<Line, usize>> {
        let mut lines: HashMap<Line, isize> = HashMap::new();
        for edit in edits(&patch_between(repo, fork, to, &paths)?) {
            let one = if edit.added { 1 } else { -1 };
            *lines
                .entry((edit.file.to_vec(), edit.line.to_vec()))
                .or_default() += one;
        }
        let more = lines
            .into_iter()
            .filter_map(|(line, n)| Some((line, usize::try_from(n).ok()?)));
        Some(more.filter(|(_, n)| *n > 0).collect())
    };
    let (mut kept, mut there) = (more(tip)?, more(head)?);
    // As patches name them.
    let named: HashSet<Vec<u8>> = kept.keys().map(|(file, _)| file.clone()).collect();
    let mut touched: Vec<bool> = changes(repo, &own)?
        .iter()
        .map(|commit| commit.files.iter().any(|file| files.contains(&file.path)))
        .collect();
    let mut count = vec![(0_usize, 0_usize); own.len()];
    // The newest first: a line written twice is that of the last who wrote it.
    for edit in edits(&patch_of_each(repo, &own, MergePatch::ItsOwn)?) {
        let at = edit.commit.checked_sub(1)?;
        if !named.contains(edit.file) {
            continue;
        }
        *touched.get_mut(at)? = true;
        let line = (edit.file.to_vec(), edit.line.to_vec());
        if edit.added && take(&mut kept, &line) {
            let (left, wrote) = count.get_mut(at)?;
            *wrote += 1;
            *left += usize::from(take(&mut there, &line));
        }
    }
    let counts = count.into_iter().zip(touched);
    let mut judged = counts
        .filter(|(_, touched)| *touched)
        .map(|(count, _)| count)
        .peekable();
    judged.peek()?;
    let judged: Vec<_> = judged.collect();
    if judged.iter().any(|(_, wrote)| *wrote == 0) {
        return None;
    }
    Some(
        judged
            .iter()
            .all(|(left, wrote)| left * 100 >= wrote * LEFT_MIN),
    )
}

fn take(lines: &mut HashMap<Line, usize>, line: &Line) -> bool {
    match lines.get_mut(line) {
        Some(left) if *left > 0 => {
            *left -= 1;
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `main` with two files of thirty lines, `work` that left it, and `next`,
    /// which will merge it.
    struct Bench(tempfile::TempDir);

    fn lines(name: &str, count: usize) -> String {
        let lines: Vec<_> = (0..count).map(|n| format!("{name} line {n}")).collect();
        lines.join("\n") + if count > 0 { "\n" } else { "" }
    }

    impl Bench {
        fn new() -> Self {
            let bench = Self(tempfile::tempdir().unwrap());
            bench.git(&["init", "-q", "-b", "main"]);
            bench.write("lib.rs", &lines("lib", 30));
            bench.write("old.rs", &lines("old", 30));
            bench.save("start");
            bench.git(&["branch", "next"]);
            bench.git(&["switch", "-q", "-c", "work"]);
            bench
        }

        fn git(&self, args: &[&str]) {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(self.0.path())
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {out:?}");
        }

        fn write(&self, file: &str, text: &str) {
            std::fs::write(self.0.path().join(file), text).unwrap();
        }

        fn add(&self, file: &str, text: &str) {
            let path = self.0.path().join(file);
            let now = std::fs::read_to_string(&path).unwrap_or_default();
            std::fs::write(path, now + text).unwrap();
        }

        fn save(&self, message: &str) {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "--allow-empty", "-m", message]);
        }

        /// `next` merges `work`, and is checked out.
        fn merge(&self, how: &[&str]) {
            self.git(&["switch", "-q", "next"]);
            let mut args = vec!["merge", "-q", "--no-ff", "-m", "merge", "work"];
            args.extend(how);
            self.git(&args);
        }

        fn held(&self) -> Held {
            let repo = self.0.path();
            let held = held(repo, "main", "work", "next").unwrap();
            // What volee said until 0.24.1: this only says yes less often.
            let undone = undone(repo, "main", "work", "next").unwrap();
            let before = undone.own.is_subset(&undone.undoing);
            assert!(before || held == Held::TakenBack, "{held:?}");
            held
        }

        fn says_changed_again(&self, file: &str) {
            assert_eq!(self.held(), Held::ChangedAgain(vec![file.to_owned()]));
        }
    }

    #[test]
    fn a_work_undone_then_written_over_is_not_held() {
        // Undone, then the same place is changed.
        let bench = Bench::new();
        bench.add("lib.rs", &lines("feature", 10));
        bench.save("a");
        bench.merge(&[]);
        assert_eq!(bench.held(), Held::Yes);
        bench.git(&["revert", "--no-edit", "-m", "1", "HEAD"]);
        assert_eq!(bench.held(), Held::TakenBack);
        bench.add("lib.rs", &lines("else", 3));
        bench.save("other");
        bench.says_changed_again("lib.rs");

        // Merged with nothing of it.
        let bench = Bench::new();
        bench.add("lib.rs", &lines("feature", 10));
        bench.save("a");
        bench.git(&["switch", "-q", "next"]);
        bench.write("lib.rs", &lines("mine", 30));
        bench.save("mine");
        bench.merge(&["-s", "ours"]);
        bench.says_changed_again("lib.rs");

        // One commit of two.
        let bench = Bench::new();
        bench.add("lib.rs", &lines("feature", 90));
        bench.save("a");
        bench.add("lib.rs", &lines("second", 5));
        bench.save("b");
        bench.merge(&[]);
        bench.git(&["revert", "--no-edit", "work"]);
        bench.add("lib.rs", &lines("else", 3));
        bench.save("other");
        bench.says_changed_again("lib.rs");
    }

    #[test]
    fn a_commit_needs_nine_lines_of_ten_where_its_file_was_changed_again() {
        for (gone, held) in [(2, true), (3, false)] {
            // 18 lines of 20, then 17.
            let bench = Bench::new();
            bench.add("lib.rs", &lines("feature", 20));
            bench.save("a");
            bench.merge(&[]);
            let mut text = lines("lib", 30) + &lines("feature", 20 - gone);
            text += &lines("else", gone);
            bench.write("lib.rs", &text);
            bench.save("written again");
            assert_eq!(bench.held() == Held::Yes, held, "{gone} of 20 are gone");
        }
    }

    /// Everything here is written over in `next` at the same place, and the
    /// files of the work are told apart by nothing that can be counted.
    #[test]
    fn what_cannot_be_counted_is_not_held() {
        type Change<'a> = (&'a str, &'a dyn Fn(&Bench), &'a dyn Fn(&Bench));
        let shorter = lines("lib", 20);
        let cases: [Change<'_>; 5] = [
            (
                "only removed lines",
                &|b| b.write("lib.rs", &shorter),
                &|b| b.write("lib.rs", &(lines("lib", 18) + &lines("else", 2))),
            ),
            (
                "only lines that say nothing",
                &|b| b.add("lib.rs", "}\n\n{\n"),
                &|b| b.write("lib.rs", &(lines("lib", 30) + "}\n\n[\n")),
            ),
            (
                "a line that was there before",
                &|b| b.add("lib.rs", "lib line 3\n"),
                &|b| b.write("lib.rs", &(lines("lib", 30) + "else line\n")),
            ),
            (
                "a file that is no text",
                &|b| b.write("lib.rs", "\0one"),
                &|b| b.write("lib.rs", "\0two"),
            ),
            (
                "moved, then changed",
                &|b| b.add("lib.rs", &lines("feature", 10)),
                &|b| {
                    b.git(&["mv", "lib.rs", "core.rs"]);
                    b.add("core.rs", "else line\n");
                },
            ),
        ];
        for (name, work, then) in cases {
            let bench = Bench::new();
            work(&bench);
            bench.save("work");
            bench.merge(&[]);
            then(&bench);
            bench.save("then");
            assert_ne!(bench.held(), Held::Yes, "{name}");
        }
        // A second commit that has nothing to count, beside one that has.
        let bench = Bench::new();
        bench.add("lib.rs", &lines("feature", 40));
        bench.save("a");
        bench.write("lib.rs", &(lines("lib", 25) + &lines("feature", 40)));
        bench.save("only removes");
        bench.merge(&[]);
        bench.add("lib.rs", &lines("else", 1));
        bench.save("then");
        bench.says_changed_again("lib.rs");
    }

    /// What a merge brought from the base is not the work of the branch.
    #[test]
    fn a_branch_that_merged_its_base_is_judged_on_what_it_wrote() {
        let bench = Bench::new();
        bench.add("lib.rs", &lines("feature", 20));
        bench.save("a");
        bench.git(&["switch", "-q", "main"]);
        bench.write("lib.rs", &(lines("top", 5) + &lines("lib", 30)));
        bench.save("on main");
        bench.git(&["switch", "-q", "work"]);
        bench.git(&["merge", "-q", "-m", "main", "main"]);
        bench.git(&["branch", "-f", "next", "main"]);
        bench.merge(&[]);
        bench.add("lib.rs", &lines("else", 1));
        bench.save("then");
        assert_eq!(bench.held(), Held::Yes);
    }
}

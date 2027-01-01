//! A change is read with git's own driver, whatever the repository is set to:
//! the test of [`crate::OWN_DRIVER`], against a real repository.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use volee_core::change::Limits;
use volee_core::reading::Tables;

use crate::change::{FileQuery, TreeQuery};
use crate::{Carried, Git, GitCli, Replay};

/// A repository whose own config names a program to compare two files, another
/// to show one, and another to read what a commit is signed with. Each leaves a
/// file in `marks` when it runs. Its branch `signed` ends at a commit that
/// carries a signature, written by hand.
struct Bench {
    dir: tempfile::TempDir,
}

impl Bench {
    fn new() -> Self {
        let bench = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(bench.repo()).unwrap();
        fs::create_dir_all(bench.marks()).unwrap();
        bench.git(&["init", "-q", "-b", "main"]);
        bench.write(".gitattributes", "*.txt diff=made\n");
        bench.write("notes.txt", "one\ntwo\nthree\n");
        bench.write("src/lib.rs", "fn one() {}\n");
        bench.commit("first");
        bench.git(&["switch", "-q", "-c", "work"]);
        bench.write("notes.txt", "one\n2\nthree\nfour\n");
        bench.commit("second");
        bench.write("src/lib.rs", "fn one() {}\nfn two() {}\n");
        bench.commit("third");
        bench.write("notes.txt", "one\n2\nthree\nfour\nfive\n");
        let compare = bench.program("compare", "exit 0");
        let show = bench.program("show", "cat \"$1\"");
        bench.git(&["config", "diff.external", &compare]);
        bench.git(&["config", "diff.made.command", &compare]);
        bench.git(&["config", "diff.made.textconv", &show]);
        bench.sign();
        bench
    }

    fn repo(&self) -> PathBuf {
        self.dir.path().join("repo")
    }

    fn marks(&self) -> PathBuf {
        self.dir.path().join("marks")
    }

    /// The branch `signed`: one commit over `work` with a signature nobody
    /// made, and the config that says to show signatures with a program.
    fn sign(&self) {
        let (tree, parent) = (
            self.git(&["rev-parse", "work^{tree}"]),
            self.git(&["rev-parse", "work"]),
        );
        let who = "t <t@t> 1700000000 +0000";
        let commit = format!(
            "tree {tree}\nparent {parent}\nauthor {who}\ncommitter {who}\n\
             gpgsig -----BEGIN PGP SIGNATURE-----\n \n made-up\n -----END PGP SIGNATURE-----\n\
             \nsigned\n"
        );
        let file = self.dir.path().join("commit");
        fs::write(&file, commit).unwrap();
        let id = self.git(&[
            "hash-object",
            "-t",
            "commit",
            "-w",
            &file.display().to_string(),
        ]);
        self.git(&["update-ref", "refs/heads/signed", &id]);
        let sign = self.program("sign", "exit 1");
        self.git(&["config", "log.showSignature", "true"]);
        self.git(&["config", "gpg.program", &sign]);
    }

    /// A program that leaves the file `marks/<name>`, then does `then`.
    fn program(&self, name: &str, then: &str) -> String {
        let path = self.dir.path().join(name);
        let mark = self.marks().join(name);
        let script = format!("#!/bin/sh\n: > '{}'\n{then}\n", mark.display());
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(self.repo())
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.repo().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn commit(&self, subject: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", subject]);
    }

    /// The programs that ran since the last call, by their names.
    fn ran(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.marks())
            .unwrap()
            .map(|entry| entry.unwrap())
            .map(|entry| {
                fs::remove_file(entry.path()).unwrap();
                entry.file_name().to_string_lossy().into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

fn cli() -> GitCli {
    GitCli::new()
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
}

fn none(bench: &Bench, what: &str) {
    assert_eq!(bench.ran(), Vec::<String>::new(), "{what}");
}

/// The repository is set as the test says: asked without the options, git runs
/// the programs its config names.
#[test]
fn the_repository_names_programs_of_its_own() {
    let bench = Bench::new();
    bench.git(&["diff"]);
    assert_eq!(bench.ran(), ["compare"]);
    bench.git(&["show", "work~1"]);
    assert_eq!(bench.ran(), ["show"]);
    bench.git(&["blame", "notes.txt"]);
    assert_eq!(bench.ran(), ["show"]);
    bench.git(&["log", "-1", "--format=%H", "signed"]);
    assert_eq!(bench.ran(), ["sign"]);
    bench.git(&["show", "-s", "signed"]);
    assert_eq!(bench.ran(), ["sign"]);
}

#[test]
fn every_command_that_reads_a_change_uses_gits_own_driver() {
    let bench = Bench::new();
    let repo = bench.repo();
    let cli = cli();
    let asked: [&[&str]; 17] = [
        &["log", "-1", "--format=%H", "signed"],
        &["log", "--patch", "main..signed"],
        &["show", "signed"],
        &["show", "-s", "--format=%H %s", "signed"],
        &["diff"],
        &["diff", "--word-diff", "main", "work"],
        &["diff", "--stat", "--patch", "main", "work"],
        &["show", "work"],
        &["show", "--stat", "--patch", "work~1"],
        &["log", "--patch", "main..work"],
        &["log", "--stat", "--patch", "-1"],
        &["diff-tree", "-p", "main", "work"],
        &["diff-index", "-p", "main"],
        &["diff-files", "-p"],
        &["blame", "notes.txt"],
        &["blame", "work", "--", "notes.txt"],
        &["-c", "core.quotePath=false", "diff", "main"],
    ];
    for args in asked {
        let said = cli.git(&repo).args(args).run().unwrap();
        assert_eq!(said.code, Some(0), "{args:?}");
        assert!(!said.stdout.is_empty(), "{args:?} says something");
        none(&bench, &format!("{args:?}"));
    }
    let (code, _) = crate::ask(&repo, &["diff", "main", "work"]).unwrap();
    assert_eq!(code, Some(0));
    none(&bench, "ask");

    // What was put aside is read the same way.
    bench.git(&["stash", "push", "-q", "-m", "reads"]);
    let said = cli.git(&repo).args(["stash", "show", "-p"]).run().unwrap();
    assert_eq!(said.code, Some(0));
    assert_ne!(said.stdout.len(), 0, "stash show says something");
    none(&bench, "stash show");
}

#[test]
fn every_reading_of_the_crate_uses_gits_own_driver() {
    let bench = Bench::new();
    let repo = bench.repo();
    let dir: &Path = &repo;
    let cli = cli();
    let (tables, limits) = (Tables::default(), Limits::default());

    let query = TreeQuery {
        base: "main",
        to: "work",
        since: None,
        worktree: true,
        counts: true,
    };
    let tree = cli.change_tree(dir, &query, &tables, limits).unwrap();
    assert_eq!(tree.files.len(), 2);
    none(&bench, "change_tree");
    for file in &tree.files {
        let query = FileQuery {
            from: &tree.from,
            to: &tree.to,
            path: &file.path,
            offset: 0,
            lines: None,
            context: None,
        };
        let diff = cli.change_file(dir, &query, &tables, limits).unwrap();
        assert!(diff.is_some());
    }
    none(&bench, "change_file");
    cli.change_parts(dir, &tree.from, &tree.to, &tree.files)
        .unwrap();
    none(&bench, "change_parts");
    assert_eq!(cli.commits_after(dir, "main", "work").unwrap(), Some(2));
    cli.files_that_differ(dir, &tree.from, &tree.to).unwrap();
    none(&bench, "commits_after, files_that_differ");

    assert_eq!(cli.under_way(dir).unwrap(), None);
    assert_eq!(cli.uncommitted(dir).unwrap().len(), 1);
    assert_eq!(cli.changed_since(dir, "main").unwrap().len(), 2);
    cli.undelivered(dir, "main").unwrap();
    cli.delivered(dir, "main").unwrap();
    Git::fingerprint(&cli, dir).unwrap();
    none(&bench, "under_way, uncommitted, changed_since, undelivered");

    // The same readings, of the branch whose last commit is signed.
    let signed = TreeQuery {
        to: "signed",
        ..query
    };
    cli.change_tree(dir, &signed, &tables, limits).unwrap();
    assert_eq!(cli.commits_after(dir, "main", "signed").unwrap(), Some(3));
    assert!(crate::lines_in(dir, "main", "signed", "signed").is_some());
    assert!(crate::held(dir, "main", "signed", "signed").is_some());
    // That commit changes no file: some of these have nothing to say of it.
    let _ = Replay::of(dir, "main", "signed");
    let _ = Carried::of(dir, &["main"], "signed");
    let _ = crate::all_taken_back(dir, "main", "signed", "signed");
    let _ = crate::sensitive::inspect(dir, Some("signed"));
    none(&bench, "the readings of a signed commit");

    assert!(crate::lines_in(dir, "main", "work", "work").is_some());
    assert!(crate::held(dir, "main", "work", "work").is_some());
    assert!(crate::all_taken_back(dir, "main", "work", "work").is_some());
    assert!(Replay::of(dir, "main", "work").is_some());
    let carried = Carried::of(dir, &["main"], "work").unwrap();
    let _ = carried.by(&["work"]);
    let _ = carried.content("work");
    let _ = crate::hidden(dir);
    none(
        &bench,
        "lines_in, held, all_taken_back, Replay, Carried, hidden",
    );

    let _ = crate::sensitive::inspect(dir, Some("main"));
    crate::left::beyond(dir, "work", &["main"]).unwrap();
    crate::left::conflicts(dir, "main", "work").unwrap();
    none(&bench, "inspect, beyond, conflicts");
}

/// No module of the crate starts git by itself: every command is made by
/// [`crate::command`], where the options are given.
#[test]
fn git_is_started_in_one_place() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut left = vec![src.clone()];
    let mut starts = Vec::new();
    while let Some(dir) = left.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                left.push(path);
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            // What comes after the tests of a file is not what volee runs.
            let code = text.split("#[cfg(test)]").next().unwrap();
            let name = path.strip_prefix(&src).unwrap().display().to_string();
            let only_tests = name == "reads.rs" || name.ends_with("tests.rs");
            if !only_tests && code.contains("Command::new") {
                starts.push(name);
            }
        }
    }
    assert_eq!(starts, ["command.rs"]);
}

//! What volee sees by itself of the missions (ADR 0061): that their branch has
//! something, that an agent wrote code, the last tests of a version, when its
//! files last changed, and that its tag is on `origin`. It only reads.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::watch;
use volee_git::{GitCli, GitError};
use volee_proto::records::{LaunchRecord, MissionTree, Seat};
use volee_proto::ui::Place;
use volee_proto::work::Version;

use crate::digest::Digest;
use crate::support::blocking;
use crate::transcript::{self, Outcome};
use crate::trees::ONE;
use crate::ui::LaunchStore;

/// How often the missions are looked at.
pub(crate) const EVERY: Duration = Duration::from_secs(10);
/// How often `origin` is asked for a tag: this repository has it, so that it is
/// about to be pushed.
const TAGGED: Duration = Duration::from_secs(60);
/// The same, when nobody made the tag here: it may be made on the forge.
const UNTAGGED: Duration = Duration::from_secs(600);

/// One thing seen.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Fact {
    /// The branch of the mission in this repository has something.
    Used(PathBuf),
    /// The agent of the launch wrote code.
    Wrote,
    /// What is known of the version.
    Version(Version),
}

/// The test runs of a session, once its turn ended.
#[derive(Default)]
struct Read {
    ended: Option<crate::digest::Ended>,
    runs: Vec<transcript::Command>,
}

/// What is known of tests: whether all of them passed, or some failed, when they
/// started, and the command that runs them all.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Tested {
    passed: bool,
    at: i64,
    all: Option<String>,
}

/// What the watch reads with, and what it read.
pub(crate) struct Looker {
    pub(crate) store: LaunchStore,
    pub(crate) agents: Arc<crate::agents_view::Agents>,
    pub(crate) database: PathBuf,
    /// Where the transcripts are.
    pub(crate) projects: Option<PathBuf>,
    pub(crate) git: GitCli,
    read: HashMap<String, Read>,
    asked: HashMap<String, Instant>,
}

impl Looker {
    pub(crate) fn new(
        store: LaunchStore,
        agents: Arc<crate::agents_view::Agents>,
        database: PathBuf,
        projects: Option<PathBuf>,
    ) -> Self {
        Self {
            store,
            agents,
            database,
            projects,
            git: GitCli::new(),
            read: HashMap::new(),
            asked: HashMap::new(),
        }
    }

    /// Looks at every mission once, and notes what is new. Whether something is.
    fn round(&mut self) -> Result<bool, String> {
        let launches = self.store.open()?;
        let missions: Vec<&LaunchRecord> = launches
            .iter()
            .filter(|l| l.kind == Place::Mission && l.trees.as_ref().is_some_and(|t| !t.is_empty()))
            .collect();
        if missions.is_empty() {
            return Ok(false);
        }
        let store = volee_store::Store::open(&self.database).map_err(|e| e.to_string())?;
        let mut found: Vec<(String, Fact)> = Vec::new();
        for mission in missions {
            // Its coordinator runs tests too.
            let of = |l: &&LaunchRecord| {
                l.mission == mission.mission && (l.kind == Place::Worker || l.id == mission.id)
            };
            let team: Vec<(&LaunchRecord, Arc<Digest>)> = launches
                .iter()
                .filter(of)
                .filter(|l| !l.no_session)
                .filter_map(|l| {
                    let session = l.session_id.as_deref()?;
                    Some((l, self.agents.digests().of(&store, session)))
                })
                .collect();
            // One repository git does not answer for hides nothing of the others.
            match self.look(mission, &team, &launches) {
                Ok(facts) => found.extend(facts),
                Err(error) => {
                    tracing::debug!(%error, mission = %mission.name, "cannot look at a mission");
                }
            }
        }
        if found.is_empty() {
            return Ok(false);
        }
        let now = crate::acts::now_ms();
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let mut changed = false;
        for (id, fact) in found {
            changed |= self.store.rewrite(&id, |record| note(record, &fact, now))?;
        }
        Ok(changed)
    }

    fn look(
        &mut self,
        mission: &LaunchRecord,
        team: &[(&LaunchRecord, Arc<Digest>)],
        launches: &[LaunchRecord],
    ) -> Result<Vec<(String, Fact)>, GitError> {
        let mut found = Vec::new();
        for tree in mission.trees.iter().flatten().filter(|t| t.made_at > 0) {
            let used = tree.used_at.is_some() || has_something(&self.git, tree)?;
            if used && tree.used_at.is_none() {
                found.push((mission.id.clone(), Fact::Used(tree.repo.clone())));
            }
            let here: Vec<_> = team
                .iter()
                .filter_map(|(l, digest)| Some((l, l.seat.as_ref()?, digest)))
                .filter(|(_, seat, _)| seat.mission_folder == tree.folder)
                .collect();
            for (launch, seat, digest) in &here {
                if launch.wrote_at.is_none()
                    && wrote(&self.git, seat, used, digest.edits, here.len() == 1)?
                {
                    found.push((launch.id.clone(), Fact::Wrote));
                }
            }
            if let Some(version) = mission.version.as_ref().filter(|v| v.repo == tree.repo) {
                let mut seen = self.version(version, tree, used, team)?;
                self.tag(mission, &mut seen, launches)?;
                if seen != *version {
                    found.push((mission.id.clone(), Fact::Version(seen)));
                }
            }
        }
        Ok(found)
    }

    /// The version with what is seen of it now.
    fn version(
        &mut self,
        version: &Version,
        tree: &MissionTree,
        used: bool,
        team: &[(&LaunchRecord, Arc<Digest>)],
    ) -> Result<Version, GitError> {
        let mut seen = version.clone();
        if used {
            look_at(&self.git, tree, &mut seen)?;
        }
        // What was known stays, when the agent that ran it is not there any more.
        let known = version.tests.as_deref().zip(version.tests_at);
        let known = known.map(|(tests, at)| Tested {
            passed: tests == "passed",
            at,
            all: version.tests_clear.clone(),
        });
        let mut runs: Vec<Tested> = known.into_iter().collect();
        for (launch, digest) in team {
            runs.extend(self.tests(launch, digest, tree, seen.changed_at)?);
        }
        if let Some(last) = runs.into_iter().max_by_key(|run| run.at) {
            seen.tests = Some(if last.passed { "passed" } else { "failed" }.to_owned());
            seen.tests_at = Some(last.at);
            seen.tests_clear = last.all.filter(|_| !last.passed);
        }
        Ok(seen)
    }

    /// What its tag says: it came after the start of its release here, or volee
    /// does not know whose it is.
    fn tag(
        &mut self,
        mission: &LaunchRecord,
        version: &mut Version,
        launches: &[LaunchRecord],
    ) -> Result<(), GitError> {
        if version.tagged_at.is_some() {
            return Ok(());
        }
        let tag = version.tag();
        let made = super::version::is_tagged(&self.git, &version.repo, &tag)?;
        version.instead = None;
        if version.began_at.is_none() {
            if made {
                version.instead =
                    super::version::after(&self.git, version, Some(&mission.id), launches)?;
            }
            return Ok(());
        }
        let out = if self.git.has_origin(&version.repo)? {
            let every = if made { TAGGED } else { UNTAGGED };
            let due = |at: &Instant| at.elapsed() >= every;
            if !self.asked.get(&mission.id).is_none_or(due) {
                return Ok(());
            }
            self.asked.insert(mission.id.clone(), Instant::now());
            self.git.tag_on_origin(&version.repo, &tag)?
        } else {
            made
        };
        if out {
            version.tagged_at = Some(crate::acts::now_ms());
        }
        Ok(())
    }

    /// The test runs of an agent on what `tree` holds. Its transcript is read
    /// again only when a turn ended since.
    fn tests(
        &mut self,
        launch: &LaunchRecord,
        digest: &Digest,
        tree: &MissionTree,
        changed_at: Option<i64>,
    ) -> Result<Vec<Tested>, GitError> {
        let folder = launch.seat.as_ref().map_or(&launch.cwd, |s| &s.folder);
        let Some(session) = launch.session_id.as_deref() else {
            return Ok(Vec::new());
        };
        let known = self.read.entry(session.to_owned()).or_default();
        if known.ended != digest.ended
            && let Some(projects) = self.projects.as_deref()
            && let Some(file) = transcript::locate(projects, folder, session)
            && let Ok(read) = transcript::read(&file, Some(0))
        {
            known.ended.clone_from(&digest.ended);
            known.runs = read.commands;
            known.runs.retain(|run| run.is_test);
        }
        // Its own worktree counts too while it holds the very commit of the
        // mission: what ran there since its last change ran on that.
        let own = launch.seat.as_ref().filter(|seat| seat.own);
        let same = match own {
            Some(seat) if !known.runs.is_empty() => same_commit(&self.git, &seat.folder, tree)?,
            _ => None,
        };
        Ok(runs_on(
            &known.runs,
            &tree.folder,
            same.map(|since| (folder.as_path(), since)),
            changed_at,
        ))
    }
}

/// When the files of `folder` last changed, when it holds the commit of the
/// branch of `tree` and nothing else.
fn same_commit(git: &GitCli, folder: &Path, tree: &MissionTree) -> Result<Option<i64>, GitError> {
    if !folder.is_dir()
        || git.head(folder)? != git.head(&tree.folder)?
        || !git.uncommitted(folder)?.is_empty()
    {
        return Ok(None);
    }
    changed_at(git, folder, &tree.start)
}

/// Whether cargo, with no `--workspace`, tests all there is in `root`: no
/// workspace, or one with no package at its root and no choice of its members.
/// `false` when that is not sure.
fn has_one_package(root: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(root.join("Cargo.toml")) else {
        return false;
    };
    let starts = |words: &str| {
        text.lines()
            .any(|line| line.trim_start().starts_with(words))
    };
    !text.contains("workspace")
        || starts("[workspace]")
            && !starts("[package")
            && !starts("package")
            && !text.contains("default-members")
}

/// What the runs say of what is in the folder `tree`: all the tests passed at its
/// root, or some failed anywhere there. Any other run, a part that passes or one
/// whose result or place is not known, says nothing. One that `same` holds, with
/// when it last changed, is on the commit that came to `tree` at `changed_at`.
fn runs_on(
    runs: &[transcript::Command],
    tree: &Path,
    same: Option<(&Path, i64)>,
    changed_at: Option<i64>,
) -> Vec<Tested> {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let tree = real(tree);
    let same = same.map(|(folder, since)| (real(folder), since));
    let on = |run: &transcript::Command| {
        let (at, folder) = (run.started_at?, real(run.folder.as_deref()?));
        let says = |root: &Path| match run.outcome {
            Outcome::Ok => {
                run.whole && folder == root && (!run.one_package || has_one_package(root))
            }
            Outcome::Failed => folder.starts_with(root),
            Outcome::Unknown => false,
        };
        let tested = |at| Tested {
            passed: run.outcome == Outcome::Ok,
            at,
            all: run.all.clone(),
        };
        if says(&tree) {
            return Some(tested(at));
        }
        let (same, since) = same.as_ref()?;
        let there = says(same) && at > *since;
        there.then(|| tested(changed_at.map_or(at, |changed| at.max(changed + 1))))
    };
    runs.iter().filter_map(on).collect()
}

/// Notes when the branch last changed, and whether something there is not
/// committed.
pub(super) fn look_at(
    git: &GitCli,
    tree: &MissionTree,
    version: &mut Version,
) -> Result<(), GitError> {
    version.changed_at = changed_at(git, &tree.folder, &tree.start)?;
    version.loose = !git.uncommitted(&tree.folder)?.is_empty();
    Ok(())
}

/// Whether the branch of `tree` has a commit or a change.
fn has_something(git: &GitCli, tree: &MissionTree) -> Result<bool, GitError> {
    if tree.start.is_empty() || !tree.folder.is_dir() {
        return Ok(false);
    }
    let head = git.head(&tree.folder)?;
    Ok(head.is_some_and(|head| head != tree.start)
        || !git.changed_since(&tree.folder, &tree.start)?.is_empty())
}

/// Whether the agent of `seat` wrote code: in a folder of its own, what is there
/// says it. In the one of the mission others deliver too: there it also has to
/// have edited a file itself, unless nobody else was in it.
fn wrote(
    git: &GitCli,
    seat: &Seat,
    used: bool,
    edits: bool,
    alone: bool,
) -> Result<bool, GitError> {
    if used && (edits || alone) {
        return Ok(true);
    }
    if !seat.own || !seat.folder.is_dir() {
        return Ok(false);
    }
    Ok(!git.undelivered(&seat.folder, &seat.branch)?.is_empty())
}

/// When a file of the branch last changed on the disk: a commit changes none, a
/// delivery does. One that was removed counts as its folder.
fn changed_at(git: &GitCli, folder: &Path, start: &str) -> Result<Option<i64>, GitError> {
    let written = |file: &str| {
        let path = folder.join(file);
        let there = path
            .ancestors()
            .take_while(|p| p.starts_with(folder))
            .find_map(|p| Path::symlink_metadata(p).ok())?;
        let since = there.modified().ok()?.duration_since(std::time::UNIX_EPOCH);
        i64::try_from(since.ok()?.as_millis()).ok()
    };
    let files = git.changed_since(folder, start)?;
    Ok(files.iter().filter_map(|file| written(file)).max())
}

fn note(record: &mut LaunchRecord, fact: &Fact, now: i64) {
    match fact {
        Fact::Used(repo) => {
            let mut trees = record.trees.iter_mut().flatten();
            if let Some(tree) = trees.find(|t| t.repo == *repo) {
                tree.used_at.get_or_insert(now);
            }
        }
        Fact::Wrote => {
            record.wrote_at.get_or_insert(now);
        }
        // Its number, or its release, may have changed since it was read.
        Fact::Version(seen) => {
            if let Some(version) = &mut record.version {
                let (number, began_at) = (std::mem::take(&mut version.number), version.began_at);
                let same = number == seen.number;
                *version = Version {
                    number,
                    began_at,
                    tagged_at: seen.tagged_at.filter(|_| same && began_at.is_some()),
                    instead: seen.instead.clone().filter(|_| same && began_at.is_none()),
                    ..seen.clone()
                };
            }
        }
    }
}

/// Looks at the missions every few seconds, away from what hands the letters:
/// `origin` may be slow to answer.
pub(crate) async fn look(
    mut looker: Looker,
    ui: Arc<crate::ui::Ui>,
    every: Duration,
    mut stop: watch::Receiver<bool>,
) {
    loop {
        let done = blocking(move || {
            let round = looker.round();
            (looker, round)
        })
        .await;
        let Ok((back, round)) = done else {
            tracing::warn!("the look at the missions stopped");
            return;
        };
        looker = back;
        match round {
            Ok(true) => ui.look_again(),
            Ok(false) => {}
            Err(error) => tracing::warn!(%error, "cannot look at the missions, will retry"),
        }
        tokio::select! {
            () = tokio::time::sleep(every) => {}
            _ = stop.changed() => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_that_changed_since_does_not_take_the_tag_of_the_other() {
        let version = |number: &str, tagged_at| Version {
            number: number.to_owned(),
            tagged_at,
            ..Version::default()
        };
        let mut record = LaunchRecord {
            version: Some(version("1.3.0", None)),
            ..LaunchRecord::default()
        };
        let seen = Version {
            tests: Some("passed".to_owned()),
            ..version("1.2.1", Some(5))
        };
        note(&mut record, &Fact::Version(seen), 9);
        let kept = record.version.unwrap();
        assert_eq!((kept.number.as_str(), kept.tagged_at), ("1.3.0", None));
        assert_eq!(kept.tests.as_deref(), Some("passed"));
    }

    /// What an agent ran, one command a second from the first one.
    fn ran(commands: &[(&str, &Path, &str)]) -> Vec<transcript::Command> {
        let mut text = String::new();
        for (n, (command, cwd, result)) in commands.iter().enumerate() {
            let used = serde_json::json!({"type": "assistant", "cwd": cwd,
                "timestamp": format!("1970-01-01T00:00:{n:02}Z"),
                "message": {"content": [{"type": "tool_use", "id": n.to_string(),
                "name": "Bash", "input": {"command": command}}]}});
            let answered = serde_json::json!({"type": "user", "timestamp": "2099-01-01T00:00:00Z",
                "message": {"content": [{"type": "tool_result", "tool_use_id": n.to_string(),
                "content": result, "is_error": result.starts_with("Exit code")}]}});
            text.extend([
                used.to_string(),
                "\n".to_owned(),
                answered.to_string(),
                "\n".to_owned(),
            ]);
        }
        transcript::read_str(&text, Some(0)).commands
    }

    /// The last thing they say: whether the tests passed, and when they ran.
    fn last_of(runs: Vec<Tested>) -> Option<(bool, i64)> {
        let last = runs.into_iter().max_by_key(|run| run.at);
        last.map(|run| (run.passed, run.at))
    }

    #[test]
    fn cargo_alone_tests_all_there_is_only_where_that_is_sure() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!has_one_package(dir.path()), "no Cargo.toml");
        for (text, all) in [
            ("[package]\nname = \"a\"\n", true),
            (
                "[workspace]\nmembers = [\"a\"]\n[workspace.package]\n",
                true,
            ),
            (
                "[package]\nname = \"a\"\n[workspace]\nmembers = [\"b\"]\n",
                false,
            ),
            ("package.name = \"a\"\n[workspace]\n", false),
            ("package.name = \"a\"\nworkspace = {}\n", false),
            ("[workspace]\ndefault-members = [\"a\"]\n", false),
        ] {
            std::fs::write(dir.path().join("Cargo.toml"), text).unwrap();
            assert_eq!(has_one_package(dir.path()), all, "{text}");
            let one = last_of(runs_on(
                &ran(&[("cargo test", dir.path(), "ok")]),
                dir.path(),
                None,
                None,
            ));
            assert_eq!(one.is_some(), all, "{text}");
            let every = ran(&[("cargo test --workspace", dir.path(), "ok")]);
            assert!(last_of(runs_on(&every, dir.path(), None, None)).is_some());
        }
    }

    #[test]
    fn only_all_the_tests_on_what_the_mission_holds_passed() {
        let dir = tempfile::tempdir().unwrap();
        let (tree, own) = (dir.path().join("shop-1.2.1"), dir.path().join("api"));
        for folder in [&tree, &own] {
            std::fs::create_dir(folder).unwrap();
            std::fs::write(folder.join("Cargo.toml"), "[package]\nname = \"shop\"\n").unwrap();
        }
        std::fs::create_dir(tree.join("api")).unwrap();
        let (tree, own) = (tree.as_path(), own.as_path());
        let last =
            |commands: &[(&str, &Path, &str)]| last_of(runs_on(&ran(commands), tree, None, None));
        let failed = "Exit code 101\nfailed";
        assert_eq!(last(&[("cargo test", tree, "ok")]), Some((true, 0)));
        assert_eq!(last(&[("cargo test", tree, failed)]), Some((false, 0)));
        // What says nothing: alone it is not known, and it changes nothing.
        let went_on = "Command did not complete within its 2m timeout and was moved to the \
                       background (ID: b1).";
        let nothing = [
            // The exit code is the one of `tail`.
            ("cargo test | tail -5", tree, "test result: FAILED"),
            // A part of them, by its options or its folder.
            ("cargo test -p api", tree, "ok"),
            ("cd api && cargo test", tree, "ok"),
            // Still running, cut, or not there.
            (
                "cargo test",
                tree,
                "Command running in background with ID: b1",
            ),
            ("cargo test", tree, went_on),
            ("cargo test", tree, "Exit code 127\nnot found"),
            ("cargo test", tree, "Exit code 143\n"),
            (
                "cargo nextest run",
                tree,
                "Exit code 101\nerror: no such command: `nextest`",
            ),
            (
                "npm test",
                tree,
                "Exit code 1\nnpm error Missing script: \"test\"",
            ),
            ("make test", tree, "Exit code 2\nmake: *** No rule"),
            // Nobody knows where.
            ("cd $D && cargo test", tree, "ok"),
            // In the worktree of an agent, on what it did not deliver.
            ("cargo test", own, "ok"),
            // A command with their name in it.
            (
                r#"git add tests/a.rs && git commit -m "Fix the test""#,
                tree,
                "ok",
            ),
        ];
        for run in nothing {
            assert_eq!(last(&[run]), None, "{run:?}");
            assert_eq!(
                last(&[("cargo test", tree, "ok"), run]),
                Some((true, 0)),
                "{run:?}"
            );
            assert_eq!(
                last(&[("cargo test", tree, failed), run]),
                Some((false, 0)),
                "{run:?}"
            );
        }
        // A part that fails is a failure, wherever it is there, and it says what
        // clears it.
        for part in ["cargo test -p api", "cd api && cargo test"] {
            let runs = ran(&[("cargo test", tree, "ok"), (part, tree, failed)]);
            let runs = runs_on(&runs, tree, None, None);
            assert_eq!(runs[1].all.as_deref(), Some("cargo test --workspace"));
            assert_eq!(last_of(runs), Some((false, 1000)));
        }
        // On the commit of the mission: they are tests of what came to it.
        let ran = ran(&[("cargo test", own, failed), ("cargo test", own, "ok")]);
        let on = |since| last_of(runs_on(&ran, tree, Some((own, since)), Some(5000)));
        assert_eq!(on(-1), Some((true, 5001)));
        assert_eq!(on(1000), None);
    }

    #[test]
    fn a_branch_is_shown_and_an_agent_wrote_only_with_a_change() {
        let folder = tempfile::tempdir().unwrap();
        let run = |dir: &Path, words: &[&str]| {
            let done = std::process::Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@t.invalid"])
                .args(words)
                .output()
                .unwrap();
            assert!(done.status.success(), "{words:?}");
            String::from_utf8(done.stdout).unwrap().trim().to_owned()
        };
        let repo = folder.path().join("shop");
        std::fs::create_dir(&repo).unwrap();
        run(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("a"), "a").unwrap();
        run(&repo, &["add", "a"]);
        run(&repo, &["commit", "-qm", "a"]);
        let start = run(&repo, &["rev-parse", "HEAD"]);
        let git = GitCli::new();
        let tree = MissionTree {
            repo: repo.clone(),
            branch: "mission/cart".to_owned(),
            folder: folder.path().join("cart"),
            start: start.clone(),
            ..MissionTree::default()
        };
        git.add_worktree(&repo, &tree.folder, &tree.branch, &start)
            .unwrap();
        let own = folder.path().join("two");
        git.add_worktree(&repo, &own, "two", &tree.branch).unwrap();
        let seat = |folder: &Path, own| Seat {
            branch: tree.branch.clone(),
            mission_folder: tree.folder.clone(),
            folder: folder.to_owned(),
            own,
            ..Seat::default()
        };
        assert!(!has_something(&git, &tree).unwrap());
        assert_eq!(changed_at(&git, &tree.folder, &tree.start).unwrap(), None);
        // One that only looks is no worker, whatever the others deliver.
        assert!(!wrote(&git, &seat(&tree.folder, false), false, false, true).unwrap());
        assert!(!wrote(&git, &seat(&own, true), true, false, false).unwrap());
        assert!(!wrote(&git, &seat(&tree.folder, false), true, false, false).unwrap());
        assert!(wrote(&git, &seat(&tree.folder, false), true, true, false).unwrap());
        std::fs::write(own.join("b"), "b").unwrap();
        assert!(wrote(&git, &seat(&own, true), false, false, false).unwrap());
        std::fs::write(tree.folder.join("c"), "c").unwrap();
        assert!(has_something(&git, &tree).unwrap());
        // A commit is no change: tests that passed right before it still count.
        let at = changed_at(&git, &tree.folder, &tree.start)
            .unwrap()
            .unwrap();
        std::thread::sleep(Duration::from_millis(20));
        run(&tree.folder, &["add", "c"]);
        run(&tree.folder, &["commit", "-qm", "c"]);
        assert_eq!(
            changed_at(&git, &tree.folder, &tree.start).unwrap(),
            Some(at)
        );
        assert!(has_something(&git, &tree).unwrap());
    }
}

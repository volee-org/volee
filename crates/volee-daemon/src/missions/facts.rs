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
use volee_proto::work::{Version, frozen};

use crate::digest::Digest;
use crate::support::blocking;
use crate::transcript::{self, Outcome};
use crate::trees::ONE;
use crate::ui::LaunchStore;

/// How often the missions are looked at.
const EVERY: Duration = Duration::from_secs(10);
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

/// The last test run of a session in one folder, once its turn ended.
#[derive(Default)]
struct Read {
    ended: Option<crate::digest::Ended>,
    tests: Option<Tested>,
}

/// How tests ended, and when they started.
type Tested = (&'static str, i64);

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
            seen.changed_at = changed_at(&self.git, tree)?;
            seen.loose = !self.git.uncommitted(&tree.folder)?.is_empty();
        }
        let runs = team
            .iter()
            .filter_map(|(launch, digest)| self.tests(launch, digest, &tree.folder));
        // An agent that is not there any more does not take its run away.
        if let Some((outcome, at)) = runs.max_by_key(|(_, at)| *at)
            && version.tests_at.is_none_or(|known| at >= known)
        {
            (seen.tests, seen.tests_at) = (Some(outcome.to_owned()), Some(at));
        }
        Ok(seen)
    }

    /// What its tag says: this mission released it, or its number went out from
    /// somewhere else. Only a tag that came after the start of its release is its
    /// own: that start is refused when there is one.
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
        if !frozen(&mission.actions) {
            version.instead = if made {
                super::version::after(&self.git, version, Some(&mission.id), launches)?
            } else {
                None
            };
            return Ok(());
        }
        version.instead = None;
        let every = if made { TAGGED } else { UNTAGGED };
        let due = |at: &Instant| at.elapsed() >= every;
        if self.asked.get(&mission.id).is_none_or(due) {
            self.asked.insert(mission.id.clone(), Instant::now());
            if self.git.tag_on_origin(&version.repo, &tag)? {
                version.tagged_at = Some(crate::acts::now_ms());
            }
        }
        Ok(())
    }

    /// The last test run of an agent on what `tree` holds. Its transcript is
    /// read again only when a turn ended since.
    fn tests(&mut self, launch: &LaunchRecord, digest: &Digest, tree: &Path) -> Option<Tested> {
        let session = launch.session_id.as_deref()?;
        let known = self.read.entry(session.to_owned()).or_default();
        if known.ended == digest.ended {
            return known.tests;
        }
        let folder = launch.seat.as_ref().map_or(&launch.cwd, |s| &s.folder);
        let file = transcript::locate(self.projects.as_deref()?, folder, session)?;
        let read = transcript::read(&file, Some(0)).ok()?;
        known.ended.clone_from(&digest.ended);
        known.tests = last_run(&read.commands, tree);
        known.tests
    }
}

/// The last run on what is in the folder `tree`. One in another folder says
/// nothing of it; one volee cannot place may be about it, and is not known.
fn last_run(commands: &[transcript::Command], tree: &Path) -> Option<Tested> {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let tree = real(tree);
    commands
        .iter()
        .rev()
        .filter(|run| run.is_test)
        .find_map(|run| {
            let there = run
                .folder
                .as_deref()
                .map(|folder| real(folder).starts_with(&tree));
            let outcome = match (there, run.outcome) {
                (Some(false), _) => return None,
                (Some(true), Outcome::Ok) => "passed",
                (Some(true), Outcome::Failed) => "failed",
                (None, _) | (_, Outcome::Unknown) => "unknown",
            };
            Some((outcome, run.started_at?))
        })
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
fn changed_at(git: &GitCli, tree: &MissionTree) -> Result<Option<i64>, GitError> {
    let written = |file: &str| {
        let path = tree.folder.join(file);
        let there = path
            .ancestors()
            .take_while(|p| p.starts_with(&tree.folder))
            .find_map(|p| Path::symlink_metadata(p).ok())?;
        let since = there.modified().ok()?.duration_since(std::time::UNIX_EPOCH);
        i64::try_from(since.ok()?.as_millis()).ok()
    };
    let files = git.changed_since(&tree.folder, &tree.start)?;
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
            let released = frozen(&record.actions);
            if let Some(version) = &mut record.version {
                let number = std::mem::take(&mut version.number);
                let same = number == seen.number;
                *version = Version {
                    number,
                    tagged_at: seen.tagged_at.filter(|_| same && released),
                    instead: seen.instead.clone().filter(|_| same && !released),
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
            () = tokio::time::sleep(EVERY) => {}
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

    #[test]
    fn only_tests_on_what_the_mission_holds_say_something_of_it() {
        let (tree, own) = (Path::new("/w/shop-1.2.1"), Path::new("/w/api"));
        let last = |commands: &[(&str, &Path, &str)]| last_run(&ran(commands), tree);
        let failed = "Exit code 101\nfailed";
        assert_eq!(last(&[("cargo test", tree, "ok")]), Some(("passed", 0)));
        assert_eq!(
            last(&[("cd api && cargo test", tree, "ok")]),
            Some(("passed", 0))
        );
        // Tests that failed, then a command with their name in it.
        let commit = r#"git add tests/a.rs && git commit -m "Fix the test""#;
        assert_eq!(
            last(&[("cargo test", tree, failed), (commit, tree, "ok")]),
            Some(("failed", 0))
        );
        // The exit code is the one of `tail`.
        let piped = "test result: FAILED. 3 passed; 1 failed";
        assert_eq!(
            last(&[
                ("cargo test", tree, "ok"),
                ("cargo test | tail -5", tree, piped)
            ]),
            Some(("unknown", 1000))
        );
        // In the worktree of an agent, on what it did not deliver.
        assert_eq!(last(&[("cargo test", own, "ok")]), None);
        assert_eq!(
            last(&[("cargo test", tree, failed), ("cargo test", own, "ok")]),
            Some(("failed", 0))
        );
        assert_eq!(
            last(&[("cd $D && cargo test", tree, "ok")]),
            Some(("unknown", 0))
        );
        assert_eq!(
            last(&[(
                "cargo test",
                tree,
                "Command running in background with ID: b1"
            )]),
            Some(("unknown", 0))
        );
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
        assert_eq!(changed_at(&git, &tree).unwrap(), None);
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
        let at = changed_at(&git, &tree).unwrap().unwrap();
        std::thread::sleep(Duration::from_millis(20));
        run(&tree.folder, &["add", "c"]);
        run(&tree.folder, &["commit", "-qm", "c"]);
        assert_eq!(changed_at(&git, &tree).unwrap(), Some(at));
        assert!(has_something(&git, &tree).unwrap());
    }
}

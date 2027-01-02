//! What git and the folders say to the rule of ADR 0093, read before the lock
//! that guards the names and never for long: a git that does not answer gives no
//! changed file, and holds nobody.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use volee_git::{Git as _, GitCli, Leash};
use volee_proto::records::{LaunchRecord, MissionTree};
use volee_proto::ui::Place;

/// How long all of it may take.
const GIT_WITHIN: Duration = Duration::from_secs(2);
/// How many readings go at once.
const AT_ONCE: usize = 4;

/// How a coordinator is given each repository after the first.
const ADD_DIR: &str = "--add-dir=";

/// What answers.
pub(super) trait Eyes: Send + Sync {
    /// The main checkout of the repository that holds `dir`.
    fn main(&self, dir: &Path) -> Option<PathBuf>;
    /// What git says to `args` in `repo`: its exit code and its output.
    fn ask(&self, repo: &Path, args: &[&str]) -> Option<(Option<i32>, String)>;
}

struct Git(GitCli);

impl Eyes for Git {
    fn main(&self, dir: &Path) -> Option<PathBuf> {
        Some(self.0.repo_info(dir).ok()??.main_checkout)
    }

    fn ask(&self, repo: &Path, args: &[&str]) -> Option<(Option<i32>, String)> {
        volee_git::ask(repo, args).ok()
    }
}

/// What was seen of a mission in one repository.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Seen {
    /// The files its branch changed.
    pub(super) changed: Vec<String>,
    /// Whether its branch is in the base; one it has not got is.
    pub(super) landed: bool,
}

/// A repository of the launch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Project {
    /// Its main checkout.
    pub(super) root: PathBuf,
    /// Its folders, two levels deep.
    pub(super) areas: Vec<String>,
    /// The missions seen there, by the id of their launch.
    missions: HashMap<String, Seen>,
}

impl Project {
    /// What was seen of `mission` here; `None` when it is of another repository.
    /// One opened since is known by its folder alone.
    pub(super) fn of(&self, mission: &LaunchRecord) -> Option<Seen> {
        let seen = self.missions.get(&mission.id).cloned();
        seen.or_else(|| {
            let mut trees = mission.trees.iter().flatten();
            let here = guessed(&mission.cwd) == self.root || trees.any(|t| t.repo == self.root);
            here.then(Seen::default)
        })
    }
}

/// The repositories of a launch, as they were right before the lock.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ground {
    pub(super) projects: Vec<Project>,
}

/// Reads the repositories that hold `dirs`, and the open missions there.
pub(crate) fn read(launches: &[LaunchRecord], dirs: &[PathBuf]) -> Ground {
    read_with(Arc::new(Git(GitCli::new())), launches, dirs, GIT_WITHIN)
}

/// Where `dir` is when git does not say: its own folder, or the repository of a
/// worktree that Claude Code made.
fn guessed(dir: &Path) -> PathBuf {
    let inside = Path::new(".claude/worktrees");
    let mut above = dir.ancestors();
    let of = above.find(|part| part.ends_with(inside));
    of.and_then(|part| part.ancestors().nth(2))
        .unwrap_or(dir)
        .to_owned()
}

/// The folders a mission says it works in: its branches, else where it was
/// launched, and what its coordinator was given.
fn folders_of(mission: &LaunchRecord) -> Vec<PathBuf> {
    let trees: Vec<PathBuf> = (mission.trees.iter().flatten())
        .map(|tree| tree.repo.clone())
        .collect();
    let given = mission.options.iter();
    let given = given.filter_map(|word| word.strip_prefix(ADD_DIR).map(PathBuf::from));
    std::iter::once(mission.cwd.clone())
        .chain(given)
        .chain(trees)
        .collect()
}

pub(super) fn read_with(
    eyes: Arc<dyn Eyes>,
    launches: &[LaunchRecord],
    dirs: &[PathBuf],
    within: Duration,
) -> Ground {
    let until = Instant::now() + within;
    let leash = Arc::new(Leash::default());
    let missions: Vec<&LaunchRecord> = launches
        .iter()
        .filter(|l| l.kind == Place::Mission)
        .collect();
    let mut asked: Vec<PathBuf> = dirs.to_vec();
    asked.extend(missions.iter().flat_map(|mission| folders_of(mission)));
    asked.sort_unstable();
    asked.dedup();
    let mains = {
        let eyes = Arc::clone(&eyes);
        bounded(asked.clone(), until, &leash, move |dir: PathBuf| {
            eyes.main(&dir)
        })
    };
    let mains: HashMap<PathBuf, PathBuf> = asked
        .into_iter()
        .zip(mains)
        .map(|(dir, main)| {
            let main = main.flatten().unwrap_or_else(|| guessed(&dir));
            (dir, main)
        })
        .collect();
    let main_of = |dir: &PathBuf| mains.get(dir).cloned().unwrap_or_else(|| guessed(dir));
    let mut projects: Vec<Project> = Vec::new();
    for dir in dirs {
        let root = main_of(dir);
        if projects.iter().all(|known| known.root != root) {
            projects.push(Project {
                root,
                ..Project::default()
            });
        }
    }
    // What is asked of git then: the folders of each repository, and each branch.
    let mut jobs: Vec<(usize, Job)> = Vec::new();
    for (at, project) in projects.iter_mut().enumerate() {
        jobs.push((at, Job::Areas(project.root.clone())));
        for mission in &missions {
            if !folders_of(mission)
                .iter()
                .any(|f| main_of(f) == project.root)
            {
                continue;
            }
            let mut trees = mission.trees.iter().flatten();
            let tree = trees.find(|tree| tree.repo == project.root && tree.made_at > 0);
            let seen = Seen {
                landed: tree.is_none(),
                ..Seen::default()
            };
            project.missions.insert(mission.id.clone(), seen);
            if let Some(tree) = tree {
                jobs.push((at, Job::Branch(mission.id.clone(), Box::new(tree.clone()))));
            }
        }
    }
    let places: Vec<usize> = jobs.iter().map(|(at, _)| *at).collect();
    let jobs: Vec<Job> = jobs.into_iter().map(|(_, job)| job).collect();
    let found = bounded(jobs, until, &leash, move |job: Job| job.run(&*eyes));
    leash.cut();
    for (at, found) in places.into_iter().zip(found) {
        match (projects.get_mut(at), found) {
            (Some(project), Some(Found::Areas(areas))) => project.areas = areas,
            (Some(project), Some(Found::Branch(id, seen))) => {
                project.missions.insert(id, seen);
            }
            (_, None) => tracing::debug!("git did not answer in time for the subject of a launch"),
            (None, _) => {}
        }
    }
    Ground { projects }
}

enum Job {
    Areas(PathBuf),
    Branch(String, Box<MissionTree>),
}

enum Found {
    Areas(Vec<String>),
    Branch(String, Seen),
}

impl Job {
    fn run(self, eyes: &dyn Eyes) -> Found {
        match self {
            Self::Areas(root) => Found::Areas(areas(eyes, &root)),
            Self::Branch(id, tree) => Found::Branch(id, branch(eyes, &tree)),
        }
    }
}

fn names(said: Option<(Option<i32>, String)>) -> Vec<String> {
    let said = said.filter(|(code, _)| *code == Some(0));
    let text = said.map(|(_, text)| text).unwrap_or_default();
    let names = text.split('\0').filter(|name| !name.is_empty());
    names.map(str::to_owned).collect()
}

/// The folders git keeps in `root`, two levels deep.
fn areas(eyes: &dyn Eyes, root: &Path) -> Vec<String> {
    let list = ["ls-tree", "-d", "-z", "--name-only", "HEAD"];
    let mut all = names(eyes.ask(root, &list));
    if all.is_empty() {
        return all;
    }
    let inside: Vec<String> = all.iter().map(|folder| format!("{folder}/")).collect();
    let mut deeper: Vec<&str> = list.to_vec();
    deeper.push("--");
    deeper.extend(inside.iter().map(String::as_str));
    all.extend(names(eyes.ask(root, &deeper)));
    all
}

fn branch(eyes: &dyn Eyes, tree: &MissionTree) -> Seen {
    let between = format!("{}...{}", tree.base, tree.branch);
    let changed = ["diff", "--name-only", "--no-renames", "-z", &between, "--"];
    let remote = format!("origin/{}", tree.base);
    let landed = [&tree.base, &remote].into_iter().any(|base| {
        let asked = ["merge-base", "--is-ancestor", &tree.branch, base];
        eyes.ask(&tree.repo, &asked)
            .is_some_and(|(code, _)| code == Some(0))
    });
    Seen {
        changed: names(eyes.ask(&tree.repo, &changed)),
        landed,
    }
}

/// Does `work` on each of `items`, a few at once, until `until`: what is not
/// done then has no answer, and its thread is left to end with the leash.
fn bounded<T: Send + 'static, R: Send + 'static>(
    items: Vec<T>,
    until: Instant,
    leash: &Arc<Leash>,
    work: impl Fn(T) -> R + Send + Sync + 'static,
) -> Vec<Option<R>> {
    let mut results: Vec<Option<R>> = items.iter().map(|_| None).collect();
    let threads = items.len().min(AT_ONCE);
    let left: VecDeque<(usize, T)> = items.into_iter().enumerate().collect();
    let (left, work) = (Arc::new(Mutex::new(left)), Arc::new(work));
    let (say, said) = mpsc::channel();
    for _ in 0..threads {
        let (left, work, say) = (Arc::clone(&left), Arc::clone(&work), say.clone());
        let leash = Arc::clone(leash);
        std::thread::spawn(move || {
            leash.hold(|| {
                loop {
                    let next = left
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .pop_front();
                    let Some((at, item)) = next.filter(|_| !leash.is_over()) else {
                        return;
                    };
                    if say.send((at, work(item))).is_err() {
                        return;
                    }
                }
            });
        });
    }
    drop(say);
    while let Ok((at, result)) = said.recv_timeout(until.saturating_duration_since(Instant::now()))
    {
        if let Some(place) = results.get_mut(at) {
            *place = Some(result);
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers at once, but for the branch `mission/stuck`.
    struct Slow;

    impl Eyes for Slow {
        fn main(&self, dir: &Path) -> Option<PathBuf> {
            Some(guessed(dir))
        }

        fn ask(&self, _: &Path, args: &[&str]) -> Option<(Option<i32>, String)> {
            if args.iter().any(|word| word.contains("mission/stuck")) {
                std::thread::sleep(Duration::from_secs(30));
            }
            let said = match args[0] {
                "ls-tree" if args.len() > 6 => "docs/site\0",
                "ls-tree" => "docs\0src\0",
                "diff" => "src/cart.rs\0",
                _ => return Some((Some(1), String::new())),
            };
            Some((Some(0), said.to_owned()))
        }
    }

    fn mission(name: &str) -> LaunchRecord {
        let mut mission = super::super::super::new(
            name.to_owned(),
            name,
            "Do it",
            Path::new("/shop/.claude/worktrees/x"),
            None,
        );
        mission.trees = Some(vec![MissionTree {
            repo: "/shop".into(),
            branch: format!("mission/{name}"),
            base: "main".to_owned(),
            made_at: 1,
            ..MissionTree::default()
        }]);
        mission
    }

    #[test]
    fn a_git_that_hangs_gives_no_changed_file_and_holds_nobody() {
        let missions = [mission("stuck"), mission("cart")];
        let begun = Instant::now();
        let within = Duration::from_millis(500);
        let ground = read_with(Arc::new(Slow), &missions, &["/shop".into()], within);
        assert!(begun.elapsed() < Duration::from_secs(10));
        let project = &ground.projects[0];
        assert_eq!(project.areas, ["docs", "src", "docs/site"]);
        let cart = project.of(&missions[1]).unwrap();
        assert_eq!(cart.changed, ["src/cart.rs"]);
        // It is compared all the same, and is never taken as finished.
        assert_eq!(project.of(&missions[0]), Some(Seen::default()));
        // One opened since, here and elsewhere.
        let mut new = mission("new");
        new.trees = None;
        assert!(project.of(&new).is_some());
        new.cwd = "/other".into();
        assert_eq!(project.of(&new), None);
    }

    #[test]
    fn git_says_what_a_branch_changed_and_whether_it_is_in_the_base() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().canonicalize().unwrap();
        let git = |args: &[&str]| {
            let done = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["-c", "user.name=a", "-c", "user.email=a@example.org"])
                .args(args)
                .output()
                .unwrap();
            assert!(done.status.success(), "{args:?} {done:?}");
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::create_dir_all(repo.join("docs/site")).unwrap();
        std::fs::write(repo.join("docs/site/a.md"), "a").unwrap();
        git(&["add", "."]);
        git(&["commit", "-qm", "one"]);
        git(&["switch", "-qc", "mission/cart"]);
        std::fs::write(repo.join("cart.rs"), "a").unwrap();
        git(&["add", "."]);
        git(&["commit", "-qm", "two"]);
        git(&["switch", "-q", "main"]);
        let mut cart = mission("cart");
        cart.trees.as_mut().unwrap()[0].repo.clone_from(&repo);
        let seen = || {
            let ground = read(std::slice::from_ref(&cart), std::slice::from_ref(&repo));
            assert_eq!(ground.projects[0].areas, ["docs", "docs/site"]);
            ground.projects[0].of(&cart).unwrap()
        };
        assert_eq!(
            (seen().changed, seen().landed),
            (vec!["cart.rs".to_owned()], false)
        );
        git(&["merge", "-q", "--no-ff", "-m", "merge", "mission/cart"]);
        assert!(seen().landed);
    }
}

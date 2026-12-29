//! Whether a session has temporary files, before a change that would remove them
//! (ADR 0067).
//!
//! Claude Code gives each background session a folder of its own
//! (`CLAUDE_JOB_DIR`, `~/.claude/jobs/<id>`) and removes it "when the session is
//! deleted": `claude rm`, which a change in the same session runs. So that folder
//! is looked at first, and this is the one place where volee looks inside Claude
//! Code's own folder, under four limits:
//!
//! - the path is the one Claude Code gave the session's own `SessionStart` hook,
//!   never one volee builds;
//! - it is taken only when its name is the start of the session's id, since a
//!   process can carry the variables of another session;
//! - the entries of its `tmp` are counted, at the first level: no name and no
//!   content is read, shown, logged or stored;
//! - a folder that is not known, or cannot be counted, is taken as not empty.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use volee_proto::tune::Temporary;

/// The folder of the temporary files, in the one Claude Code gives a session.
const TMP: &str = "tmp";

/// How short the name of the folder may be to tell a session: Claude Code names it
/// by the first eight characters of the id.
const SHORTEST: usize = 8;

/// What `session` holds in the temporary folder of `job_dir`, the folder its last
/// start said.
pub(crate) fn of(session: &str, job_dir: Option<&str>) -> Temporary {
    let Some(job_dir) = job_dir.map(Path::new).filter(|dir| is_of(dir, session)) else {
        return Temporary::Unknown;
    };
    // The session's folder is there and has no `tmp`: there is nothing to lose.
    let folder: PathBuf = job_dir.join(TMP);
    let entries = match std::fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound && job_dir.is_dir() => {
            return Temporary::Empty;
        }
        Err(_) => return Temporary::Unknown,
    };
    let mut count = 0_usize;
    for entry in entries {
        if entry.is_err() {
            return Temporary::Unknown;
        }
        count += 1;
    }
    if count == 0 {
        Temporary::Empty
    } else {
        Temporary::Holds { count, folder }
    }
}

/// Whether `job_dir` is a whole path whose name starts the id of `session`.
fn is_of(job_dir: &Path, session: &str) -> bool {
    let name = job_dir.file_name().and_then(|name| name.to_str());
    job_dir.is_absolute()
        && name.is_some_and(|name| name.len() >= SHORTEST && session.starts_with(name))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const SESSION: &str = "0a1b2c3d-1111-2222-3333-444455556666";

    fn job(root: &Path) -> PathBuf {
        let job = root.join("jobs").join("0a1b2c3d");
        fs::create_dir_all(&job).unwrap();
        job
    }

    fn said(job: &Path) -> Temporary {
        of(SESSION, job.to_str())
    }

    #[test]
    fn a_known_folder_is_counted_and_nothing_of_it_is_kept() {
        let root = tempfile::tempdir().unwrap();
        let job = job(root.path());
        // No `tmp` at all, then an empty one: nothing to lose.
        assert_eq!(said(&job), Temporary::Empty);
        fs::create_dir(job.join("tmp")).unwrap();
        assert_eq!(said(&job), Temporary::Empty);
        fs::write(job.join("tmp/draft.md"), "a draft").unwrap();
        fs::create_dir(job.join("tmp/scripts")).unwrap();
        let folder = job.join("tmp");
        let holds = said(&job);
        assert_eq!(holds, Temporary::Holds { count: 2, folder });
        // What is said of it names the folder, never what is in it.
        let words = holds.said(volee_proto::tune::Way::Copy).unwrap();
        assert!(
            !words.contains("draft") && !words.contains("scripts"),
            "{words}"
        );
    }

    #[test]
    fn what_cannot_be_known_is_taken_as_not_empty() {
        let root = tempfile::tempdir().unwrap();
        let job = job(root.path());
        // No folder was said.
        assert_eq!(of(SESSION, None), Temporary::Unknown);
        // The folder of another session, though empty: a process can carry the
        // variables of another one.
        assert_eq!(of("ffffffff-0000", job.to_str()), Temporary::Unknown);
        // A name too short to tell a session, a path that is not whole, a folder
        // that is gone.
        let short = root.path().join("jobs").join("0a1b");
        fs::create_dir_all(&short).unwrap();
        assert_eq!(said(&short), Temporary::Unknown);
        assert_eq!(of(SESSION, Some("jobs/0a1b2c3d")), Temporary::Unknown);
        fs::remove_dir(&job).unwrap();
        assert_eq!(said(&job), Temporary::Unknown);
        // `tmp` is not a folder.
        fs::create_dir(&job).unwrap();
        fs::write(job.join("tmp"), "").unwrap();
        assert_eq!(said(&job), Temporary::Unknown);
    }
}

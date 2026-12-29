//! The runs of the declared check of a repository that volee saw an agent do
//! (ADR 0079, 5.4): how each ended, and the tree of the files it ran on. Only
//! the declared command is kept, never what a run printed nor another line.
//! The store does not judge them: it is given words.

use rusqlite::{OptionalExtension, Row, params};

use crate::error::StoreError;
use crate::store::Store;

/// How many runs are kept, the newest first.
const KEPT: u32 = 5000;

/// One run of a check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckRun {
    /// The main checkout of the repository.
    pub repo: String,
    /// The session that ran it.
    pub session_id: String,
    /// The tool call, as Claude Code names it.
    pub call_id: String,
    /// The root of the worktree it ran in.
    pub folder: String,
    /// The check as it was declared then.
    pub command: String,
    /// When it started, in milliseconds since the Unix epoch.
    pub started_at: i64,
    /// When it ended; `None` while nothing said so.
    pub ended_at: Option<i64>,
    /// How it ended, in a word of the caller; `None` while nothing said so.
    pub ended: Option<String>,
    /// Its exit code, when it was read.
    pub code: Option<i64>,
    /// The tree of the files as it started.
    pub tree_before: Option<String>,
    /// The tree of the files it ran on, when that is sure.
    pub tree: Option<String>,
}

const COLUMNS: &str = "repo, session_id, call_id, folder, command, started_at, ended_at, ended, code, tree_before, \
     tree";

fn read(row: &Row<'_>) -> rusqlite::Result<CheckRun> {
    Ok(CheckRun {
        repo: row.get(0)?,
        session_id: row.get(1)?,
        call_id: row.get(2)?,
        folder: row.get(3)?,
        command: row.get(4)?,
        started_at: row.get(5)?,
        ended_at: row.get(6)?,
        ended: row.get(7)?,
        code: row.get(8)?,
        tree_before: row.get(9)?,
        tree: row.get(10)?,
    })
}

impl Store {
    /// Keeps a run, in the place of what was kept of the same call.
    pub fn put_check_run(&self, run: &CheckRun) -> Result<(), StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        transaction.execute(
            "INSERT INTO check_runs (repo, session_id, call_id, folder, command, started_at, \
             ended_at, ended, code, tree_before, tree) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
             ON CONFLICT (session_id, call_id) DO UPDATE SET ended_at = excluded.ended_at, \
             ended = excluded.ended, code = excluded.code, \
             tree_before = excluded.tree_before, tree = excluded.tree",
            params![
                run.repo,
                run.session_id,
                run.call_id,
                run.folder,
                run.command,
                run.started_at,
                run.ended_at,
                run.ended,
                run.code,
                run.tree_before,
                run.tree
            ],
        )?;
        transaction.execute(
            "DELETE FROM check_runs WHERE id <= \
             (SELECT id FROM check_runs ORDER BY id DESC LIMIT 1 OFFSET ?1)",
            [KEPT],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// What is kept of one call.
    pub fn check_run(
        &self,
        session_id: &str,
        call_id: &str,
    ) -> Result<Option<CheckRun>, StoreError> {
        let mut statement = self.connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM check_runs WHERE session_id = ?1 AND call_id = ?2"
        ))?;
        Ok(statement
            .query_row([session_id, call_id], read)
            .optional()?)
    }

    /// The runs of `command` in a repository, in the order they started.
    pub fn check_runs(&self, repo: &str, command: &str) -> Result<Vec<CheckRun>, StoreError> {
        let mut statement = self.connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM check_runs WHERE repo = ?1 AND command = ?2 ORDER BY id"
        ))?;
        let rows = statement.query_map([repo, command], read)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(session: &str, call: &str, command: &str) -> CheckRun {
        CheckRun {
            repo: "/work/shop".to_owned(),
            session_id: session.to_owned(),
            call_id: call.to_owned(),
            folder: "/work/shop".to_owned(),
            command: command.to_owned(),
            started_at: 1,
            ended_at: None,
            ended: None,
            code: None,
            tree_before: Some("a".to_owned()),
            tree: None,
        }
    }

    #[test]
    fn a_run_is_kept_then_completed_and_read_by_repository_and_command() {
        let store = Store::open_in_memory().unwrap();
        let started = run("s", "t1", "just check");
        store.put_check_run(&started).unwrap();
        assert_eq!(store.check_run("s", "t1").unwrap(), Some(started.clone()));
        assert_eq!(store.check_run("s", "t2").unwrap(), None);
        let ended = CheckRun {
            ended_at: Some(9),
            ended: Some("passed".to_owned()),
            code: Some(0),
            tree: Some("a".to_owned()),
            ..started
        };
        store.put_check_run(&ended).unwrap();
        store.put_check_run(&run("u", "t1", "just check")).unwrap();
        store.put_check_run(&run("s", "t3", "make test")).unwrap();
        let mut elsewhere = run("s", "t4", "just check");
        elsewhere.repo = "/work/docs".to_owned();
        store.put_check_run(&elsewhere).unwrap();
        let kept = store.check_runs("/work/shop", "just check").unwrap();
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0], ended);
        assert_eq!(kept[1].session_id, "u");
    }

    #[test]
    fn the_oldest_of_too_many_go() {
        let store = Store::open_in_memory().unwrap();
        for at in 0..KEPT + 3 {
            store
                .put_check_run(&run("s", &format!("t{at}"), "just check"))
                .unwrap();
        }
        let kept = store.check_runs("/work/shop", "just check").unwrap();
        assert_eq!(kept.len(), KEPT as usize);
        assert_eq!(kept[0].call_id, "t3");
    }
}

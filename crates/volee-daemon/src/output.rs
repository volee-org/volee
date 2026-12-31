//! What a command an agent launched writes, read when the person looks at it
//! (ADR 0074).
//!
//! Nothing here is kept, stored or logged: neither the text nor an error that would
//! carry it. Only where a process writes is remembered for a moment, so that the
//! system is not asked twice a second. Nothing stops a command or writes to it: the
//! file is opened for reading only.

mod clean;
mod find;
mod read;
mod told;

use std::sync::{Arc, Mutex, PoisonError};

use volee_mux::process;
use volee_proto::output::{
    MAX_TAIL_LINES, MAX_TAILS, NoOutput, Output, OutputParams, TailOf, Tails, TailsParams,
};
use volee_proto::ui::Snapshot;

use crate::delegation::{Caller, person_only};
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;

use find::{Launched, Paths, Place, System};

/// Where the processes asked about lately write.
static PATHS: Mutex<Option<Paths>> = Mutex::new(None);

/// Whether who calls may read what a command writes. Only an open interface of the
/// person, as for a conversation: an agent would read there what another one runs.
fn may_read(caller: &Caller, interface: bool) -> Result<(), String> {
    person_only(
        caller,
        "reads what a command of an agent writes, in volee's interface",
    )?;
    if interface {
        Ok(())
    } else {
        Err(
            "refused: what a command writes is read in volee's interface, never by a command"
                .to_owned(),
        )
    }
}

/// The newest snapshot, for an open interface of the person.
async fn snapshot_for(
    shared: &Arc<Shared>,
    peer: Option<u32>,
) -> Result<Option<Arc<Snapshot>>, DaemonError> {
    let caller = crate::acts::caller_of(shared, peer, None).await.0;
    let ui = shared.ui.get();
    may_read(&caller, ui.is_some_and(|ui| ui.is_open_in(peer)))
        .map_err(DaemonError::InvalidParams)?;
    Ok(ui.and_then(|ui| ui.newest()))
}

/// The file of `launched`, and whether its process was seen running when a process is
/// what says it.
fn file_of(
    launched: &Launched,
    which: (&str, &str),
    now: i64,
) -> (Result<std::path::PathBuf, NoOutput>, Option<bool>) {
    match &launched.place {
        Place::Given(path) => (Ok(path.clone()), None),
        Place::None(why) => (Err(*why), None),
        Place::Process { pid, started_at } => {
            let system = System {
                row_of: &process::row_of,
                writes_to: &process::writes_to,
            };
            let mut paths = PATHS.lock().unwrap_or_else(PoisonError::into_inner);
            let paths = paths.get_or_insert_with(Paths::default);
            let (to, runs) = paths.of(which, (*pid, *started_at), now, &system);
            (to, Some(runs))
        }
    }
}

/// What Claude Code gave the agent when the command of `params` ended, when volee
/// stored it. A store that cannot be read gives nothing: the output is then gone.
fn stored(database: Option<&std::path::Path>, params: &OutputParams) -> Option<Output> {
    let store = volee_store::Store::open(database?).ok()?;
    let event = store.end_of_call(&params.session, &params.id).ok()??;
    told::told(&event, &params.id, params.from.as_ref())
}

/// Answers `launched.output`.
pub(crate) async fn output(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: OutputParams,
) -> Result<Output, DaemonError> {
    let snapshot = snapshot_for(shared, peer).await?;
    let now = shared.now();
    let services = shared.services.get();
    let database = services.and_then(|services| services.database.clone());
    blocking(move || {
        let none = |why| Output {
            none: Some(why),
            ..Output::default()
        };
        let Some(snapshot) = snapshot else {
            return none(NoOutput::Unlisted);
        };
        let launched = find::locate(&snapshot, &params.session, &params.id);
        let (file, runs) = file_of(&launched, (&params.session, &params.id), now);
        let given = matches!(launched.place, Place::Given(_));
        let read = file.and_then(|path| read::follow(&path, params.from.as_ref()));
        let mut read = match read {
            // Claude Code removed the file: what it gave the agent then may be stored.
            Err(NoOutput::Gone) => {
                stored(database.as_deref(), &params).unwrap_or_else(|| none(NoOutput::Gone))
            }
            read => read.unwrap_or_else(none),
        };
        if given {
            read.exited = read::exited(&mut read.lines, read.open.is_some() || read.more);
        }
        Output {
            command: launched.command,
            runs,
            ..read
        }
    })
    .await
}

/// Answers `launched.tails`.
pub(crate) async fn tails(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: TailsParams,
) -> Result<Tails, DaemonError> {
    let snapshot = snapshot_for(shared, peer).await?;
    let now = shared.now();
    let lines = params.lines.min(MAX_TAIL_LINES);
    blocking(move || {
        let one = |which: volee_proto::output::Which| {
            let read = snapshot
                .as_deref()
                .ok_or(NoOutput::Unlisted)
                .and_then(|snapshot| {
                    let launched = find::locate(snapshot, &which.session, &which.id);
                    let (file, _) = file_of(&launched, (&which.session, &which.id), now);
                    read::tail(&file?, lines)
                });
            let (lines, wrote_at, none) = match read {
                Ok((lines, wrote_at)) => (lines, wrote_at, None),
                Err(why) => (Vec::new(), None, Some(why)),
            };
            TailOf {
                session: which.session,
                id: which.id,
                lines,
                wrote_at,
                none,
            }
        };
        Tails {
            items: params.items.into_iter().take(MAX_TAILS).map(one).collect(),
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delegation::Doubt;

    /// A real program that writes to a file is found by its process, read, and left
    /// exactly as it was: nothing here stops a command nor writes to it.
    #[test]
    fn a_running_program_is_read_and_neither_it_nor_its_file_is_touched() {
        use std::os::unix::fs::MetadataExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.txt");
        let file = std::fs::File::create(&path).unwrap();
        let mut child = std::process::Command::new("sh")
            .args(["-c", "echo started; exec sleep 30"])
            .stdout(file)
            .spawn()
            .unwrap();
        let pid = child.id();
        // Until the first line is written.
        for _ in 0..200 {
            if std::fs::metadata(&path).is_ok_and(|about| about.len() > 0) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let before = std::fs::metadata(&path).unwrap();
        let row = process::row_of(pid).expect("the program runs");
        let launched = Launched {
            command: None,
            place: Place::Process { pid, started_at: 0 },
        };
        let (found, runs) = file_of(&launched, ("a test", "of its own"), 1_000);
        assert_eq!(runs, Some(true));
        let found = found.expect("the system says where it writes");
        assert_eq!(found.canonicalize().unwrap(), path.canonicalize().unwrap());
        let read = read::follow(&found, None).unwrap();
        assert_eq!(read.lines[0].text, "started");
        let (last, _) = read::tail(&found, 3).unwrap();
        assert_eq!(last[0].text, "started");
        // The same program still runs, and its file is the same.
        assert_eq!(child.try_wait().unwrap(), None);
        assert_eq!(process::row_of(pid).map(|row| row.start), Some(row.start));
        let after = std::fs::metadata(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"started\n");
        assert_eq!((before.ino(), before.len()), (after.ino(), after.len()));
        assert_eq!(before.modified().unwrap(), after.modified().unwrap());
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn only_an_open_interface_of_the_person_reads_what_a_command_writes() {
        let agent = Caller::Agent("s".to_owned());
        assert_eq!(may_read(&Caller::Person, true), Ok(()));
        for (caller, interface) in [
            (&agent, true),
            (&agent, false),
            (&Caller::Unknown(Doubt::Unread), true),
            (&Caller::Person, false),
        ] {
            let why = may_read(caller, interface).unwrap_err();
            assert!(why.starts_with("refused"), "{why}");
        }
    }
}

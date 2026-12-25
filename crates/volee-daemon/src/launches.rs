//! The launches, changed one at a time and as they are now. A copy read
//! earlier is never written back whole: the mission may be closed since, or
//! somebody else may have noted something on it.

use volee_proto::records::LaunchRecord;
use volee_store::{Store, StoreError};

/// The open launches, the oldest first.
pub(crate) fn open(store: &Store) -> Result<Vec<LaunchRecord>, StoreError> {
    let bodies = store.open_launches()?;
    Ok(bodies
        .iter()
        .filter_map(|body| serde_json::from_str(body).ok())
        .collect())
}

fn body(record: &LaunchRecord) -> Result<String, StoreError> {
    serde_json::to_string(record).map_err(StoreError::Serialize)
}

/// Changes the open launch `id`. `false`, and nothing written, when it was
/// closed: that never opens it again.
pub(crate) fn rewrite(
    store: &Store,
    id: &str,
    change: impl FnOnce(&mut LaunchRecord),
) -> Result<bool, StoreError> {
    let Some(mut record) = open(store)?.into_iter().find(|record| record.id == id) else {
        return Ok(false);
    };
    change(&mut record);
    store.rewrite_launch(id, &body(&record)?)
}

/// Opens the launch of a worker given a place by the launch `coordinator`.
/// `false`, and nothing written, when that one was closed.
pub(crate) fn join(
    store: &Store,
    record: &LaunchRecord,
    coordinator: Option<&str>,
    now: i64,
) -> Result<bool, StoreError> {
    if let Some(id) = coordinator
        && !open(store)?.iter().any(|record| record.id == id)
    {
        return Ok(false);
    }
    store.put_launch(&record.id, &body(record)?, now)?;
    Ok(true)
}

/// Writes what a client says of a launch. What the daemon decided stays as it
/// is: a client gives nobody a branch or a place. `false`, and nothing written,
/// when it was closed while the client started its session.
pub(crate) fn told(store: &Store, mut record: LaunchRecord, now: i64) -> Result<bool, StoreError> {
    if store.launch_is_closed(&record.id)? {
        return Ok(false);
    }
    let known = open(store)?.into_iter().find(|known| known.id == record.id);
    let known = known.unwrap_or_default();
    // An empty list says that its mission has one branch per repository.
    record.trees = known.trees.or(record.trees.map(|_| Vec::new()));
    record.seat = known.seat;
    record.done_at = known.done_at;
    record.session_id = record.session_id.or(known.session_id);
    store.put_launch(&record.id, &body(&record)?, now)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use volee_proto::records::{MissionTree, Seat};

    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("v.db")).unwrap();
        (dir, store)
    }

    fn launch(id: &str) -> LaunchRecord {
        LaunchRecord {
            id: id.to_owned(),
            ..LaunchRecord::default()
        }
    }

    #[test]
    fn a_closed_launch_is_never_opened_again_by_a_change() {
        let (_dir, store) = store();
        assert!(join(&store, &launch("c"), None, 1).unwrap());
        assert!(rewrite(&store, "c", |r| r.done_at = Some(5)).unwrap());
        assert_eq!(open(&store).unwrap()[0].done_at, Some(5));
        store.close_launch("c", 6).unwrap();
        assert!(!rewrite(&store, "c", |r| r.done_at = None).unwrap());
        assert!(!join(&store, &launch("w"), Some("c"), 7).unwrap());
        assert!(!told(&store, launch("c"), 8).unwrap());
        assert_eq!(open(&store).unwrap(), Vec::new());
    }

    #[test]
    fn a_change_keeps_what_was_noted_since() {
        let (_dir, store) = store();
        told(&store, launch("w"), 1).unwrap();
        rewrite(&store, "w", |r| r.session_id = Some("s".to_owned())).unwrap();
        rewrite(&store, "w", |r| r.done_at = Some(5)).unwrap();
        // A client that kept an older copy.
        told(&store, launch("w"), 6).unwrap();
        let kept = &open(&store).unwrap()[0];
        assert_eq!(
            (kept.session_id.as_deref(), kept.done_at),
            (Some("s"), Some(5))
        );
    }

    #[test]
    fn a_client_gives_no_place_and_no_branch() {
        let (_dir, store) = store();
        let made_up = LaunchRecord {
            seat: Some(Seat::default()),
            trees: Some(vec![MissionTree::default()]),
            done_at: Some(1),
            ..launch("w")
        };
        told(&store, made_up, 1).unwrap();
        let kept = &open(&store).unwrap()[0];
        assert_eq!((&kept.seat, kept.done_at), (&None, None));
        assert_eq!(kept.trees, Some(Vec::new()));
    }
}

//! `view.json`, what volee remembers of how the person arranged the views from
//! one start to the next: the detail of the Tree and what is folded in All. It
//! is state, not configuration: losing it loses nothing that matters.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use serde_json::{Map, Value, json};

/// The name of the file inside volee's state directory.
pub const FILE: &str = "view.json";

/// Folds kept for sessions that are not listed now: they may come back.
const ABSENT: usize = 200;

/// How much of each agent the Tree shows, when the person chose it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    /// One line per agent.
    Overview,
    /// Cards, or the outline in a narrow terminal.
    Cards,
}

/// What the file says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// The detail chosen for the Tree; `None` lets volee choose.
    pub detail: Option<Detail>,
    /// The rows folded in All: sessions, and the heading of those on their own.
    pub folded: BTreeSet<String>,
}

/// What the file says; nothing when it is missing or cannot be read.
pub fn load(path: &Path) -> Kept {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Kept::default();
    };
    let map: Map<String, Value> = serde_json::from_str(&text).unwrap_or_else(|error| {
        tracing::warn!("{}: {error}", path.display());
        Map::new()
    });
    Kept {
        detail: match map.get("detail").and_then(Value::as_str) {
            Some("overview") => Some(Detail::Overview),
            Some("cards") => Some(Detail::Cards),
            _ => None,
        },
        folded: map
            .get("folded")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|id| id.as_str().map(str::to_owned))
            .collect(),
    }
}

/// Writes `kept`, whole or not at all.
pub fn save(path: &Path, kept: &Kept) -> io::Result<()> {
    let detail = kept.detail.map(|detail| match detail {
        Detail::Overview => "overview",
        Detail::Cards => "cards",
    });
    let mut text =
        serde_json::to_string_pretty(&json!({ "detail": detail, "folded": kept.folded }))?;
    text.push('\n');
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Another window may write at the same moment.
    let half = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&half, text)?;
    std::fs::rename(&half, path)
}

impl Kept {
    /// Forgets the folds of sessions gone for good, once there are many.
    pub(crate) fn prune(&mut self, listed: impl Fn(&str) -> bool) {
        if self.folded.iter().filter(|id| !listed(id)).count() > ABSENT {
            self.folded.retain(|id| listed(id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_and_a_broken_file_is_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("state").join(FILE);
        assert_eq!(load(&file), Kept::default());
        for detail in [None, Some(Detail::Overview), Some(Detail::Cards)] {
            let kept = Kept {
                detail,
                folded: ["lead".to_owned(), "mission".to_owned()].into(),
            };
            save(&file, &kept).unwrap();
            assert_eq!(load(&file), kept);
        }
        // The half-written file is this window's own.
        std::fs::create_dir(file.with_extension("json.tmp")).unwrap();
        save(&file, &Kept::default()).unwrap();
        std::fs::write(&file, "{ broken").unwrap();
        assert_eq!(load(&file), Kept::default());
    }

    #[test]
    fn folds_of_absent_sessions_stay_until_there_are_many() {
        let mut kept = Kept::default();
        kept.folded.insert("here".to_owned());
        kept.folded.extend((0..ABSENT).map(|n| format!("gone-{n}")));
        kept.prune(|id| id == "here");
        assert_eq!(kept.folded.len(), ABSENT + 1);
        kept.folded.insert("one-more".to_owned());
        kept.prune(|id| id == "here");
        assert_eq!(kept.folded.len(), 1);
    }
}

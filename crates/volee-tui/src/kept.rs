//! `view.json`, what volee remembers of the views from one start to the
//! next: tree or list, the detail of the tree, what is folded in the list, and which results of
//! missions the person read. It is state, not configuration: losing it loses nothing that matters.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::drawer::Shape;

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
    /// Tree or list, when the person chose it; `None` lets volee choose.
    pub shape: Option<Shape>,
    /// The detail chosen for the Tree; `None` lets volee choose.
    pub detail: Option<Detail>,
    /// The rows folded in All: sessions, and the heading of those on their own.
    pub folded: BTreeSet<String>,
    /// For each mission, when what the person last read of it was done, in
    /// milliseconds since the Unix epoch.
    pub read: BTreeMap<String, i64>,
    /// Whether a conversation takes the whole screen, and not a window.
    pub full: bool,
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
        shape: match map.get("shape").and_then(Value::as_str) {
            Some("tree") => Some(Shape::Tree),
            Some("list") => Some(Shape::List),
            _ => None,
        },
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
        read: map
            .get("read")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(mission, at)| Some((mission.clone(), at.as_i64()?)))
            .collect(),
        full: map.get("full").and_then(Value::as_bool).unwrap_or(false),
    }
}

/// Writes `kept`, whole or not at all.
pub fn save(path: &Path, kept: &Kept) -> io::Result<()> {
    let detail = kept.detail.map(|detail| match detail {
        Detail::Overview => "overview",
        Detail::Cards => "cards",
    });
    let shape = kept.shape.map(|shape| match shape {
        Shape::Tree => "tree",
        Shape::List => "list",
    });
    let mut text = serde_json::to_string_pretty(&json!({
        "shape": shape, "detail": detail, "folded": kept.folded, "read": kept.read,
        "full": kept.full,
    }))?;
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
        // The newest reads are those of missions still open.
        while self.read.len() > ABSENT {
            let oldest = self.read.iter().min_by_key(|(_, at)| **at);
            let Some(oldest) = oldest.map(|(mission, _)| mission.clone()) else {
                break;
            };
            self.read.remove(&oldest);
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
                shape: detail.map(|detail| match detail {
                    Detail::Overview => Shape::List,
                    Detail::Cards => Shape::Tree,
                }),
                detail,
                read: BTreeMap::from([("mission-a".to_owned(), 12)]),
                full: detail.is_none(),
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

    /// A file of 0.29 has no shape, and one of a later version may have another.
    #[test]
    fn a_shape_that_is_missing_or_unknown_leaves_the_rest_and_the_choice_to_volee() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        for shape in ["", r#""shape": "globe","#, r#""shape": 3,"#] {
            let text =
                format!(r#"{{ {shape} "detail": "cards", "folded": ["lead"], "full": true }}"#);
            std::fs::write(&file, text).unwrap();
            let kept = load(&file);
            assert_eq!(kept.shape, None, "{shape}");
            assert_eq!(kept.detail, Some(Detail::Cards), "{shape}");
            assert!(kept.full && kept.folded.contains("lead"), "{shape}");
        }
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

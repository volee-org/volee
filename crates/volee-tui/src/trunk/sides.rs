//! `sides.json`: the side of the trunk each mission has, kept from one start to
//! the next and read by the cards and by the great oak of the birds.
//!
//! It only grows by its end: whoever has a place keeps it, and a new mission goes
//! under those of its side. A mission that is gone keeps its place too, so nobody
//! moves when it leaves nor when another one comes. A file that is missing or
//! damaged costs nothing more than the sides: volee 0.29 wrote them in the tree of
//! the birds, where they are read again.

use std::collections::HashSet;
use std::fs::{File, TryLockError};
use std::io;
use std::path::Path;
use std::time::Duration;

use super::{Kept, Side};
use crate::app::App;
use crate::tree;

/// What the branches of the sessions on their own are known by on the oak, then
/// their number.
pub(crate) const OWN: &str = "\u{1}own";
/// The first one: it is on their side of the tree.
pub(crate) const ALONE: &str = "\u{1}own0";
/// The name of the file inside volee's state directory.
const FILE: &str = "sides.json";
/// Held by the window that writes. The system frees it when that window ends,
/// however it ends.
const LOCK: &str = "sides.lock";
/// A longer file is not ours: hundreds of missions take less.
const LONGEST: u64 = 256 * 1024;
/// How many missions that are gone keep their place on a side.
const ABSENT: usize = 200;
/// How often a window that ends asks again for its turn to write.
const TURNS: u32 = 20;
const TURN: Duration = Duration::from_millis(10);

impl Kept {
    pub(crate) fn side_of(&self, key: &str) -> Option<Side> {
        if key == ALONE {
            return self.alone;
        }
        let on = |keys: &[String]| keys.iter().any(|k| k == key);
        if on(&self.left) {
            Some(Side::Left)
        } else {
            on(&self.right).then_some(Side::Right)
        }
    }

    /// Whether it has several missions, all on one side.
    fn leaves_a_half_empty(&self) -> bool {
        let (left, right) = (self.left.len(), self.right.len());
        left.min(right) == 0 && left.max(right) > 1
    }

    /// Whether the missions of `birds` are on both sides here.
    fn parts(&self, birds: &Self) -> bool {
        let keys = || birds.left.iter().chain(&birds.right);
        let has = |side| keys().any(|key| self.side_of(key) == Some(side));
        has(Side::Left) && has(Side::Right)
    }

    /// Adds what only `more` knows, under those of its side. What is here stays.
    fn join(&mut self, more: &Self) {
        let here = self.left.iter().chain(&self.right);
        let mut seen: HashSet<String> = here.cloned().collect();
        for (keys, more) in [(&mut self.left, &more.left), (&mut self.right, &more.right)] {
            let new = more.iter().filter(|key| seen.insert((*key).clone()));
            keys.extend(new.cloned());
        }
        self.alone = self.alone.or(more.alone);
    }

    /// Gives `now` the place of `was`: the same one goes on under another name.
    fn follow(&mut self, was: &str, now: &str) {
        if self.side_of(now).is_some() {
            return;
        }
        let mut keys = self.left.iter_mut().chain(&mut self.right);
        if let Some(key) = keys.find(|key| *key == was) {
            now.clone_into(key);
        }
    }

    /// Forgets those that are gone, from the top, once a side has too many.
    fn prune(&mut self, there: impl Fn(&str) -> bool) {
        for keys in [&mut self.left, &mut self.right] {
            let gone = keys.iter().filter(|key| !there(key)).count();
            let mut more = gone.saturating_sub(ABSENT);
            keys.retain(|key| {
                let stays = more == 0 || there(key);
                more -= usize::from(!stays);
                stays
            });
        }
    }
}

impl App {
    /// Those of `keys` that wait for a side. Nobody else ever changes side, so
    /// while there are none, nothing is to be found again.
    pub(crate) fn without_a_side<'a>(&self, keys: impl Iterator<Item = &'a str>) -> Vec<String> {
        // The sessions on their own have one side, whatever branches they are on.
        let known = |key: &str| self.zoom.sides.side_of(key).is_some();
        let none = |key: &&str| !known(key) && (*key == ALONE || !key.starts_with(OWN));
        let keys: Vec<String> = keys.filter(none).map(str::to_owned).collect();
        // The tree of this snapshot was asked for these ones, and has not them.
        if keys == self.zoom.apart {
            return Vec::new();
        }
        keys
    }

    /// Gives a side to every mission that has none, because `keys` have none. The
    /// cards and the birds both call it when they meet such a one, so it is the
    /// same side on both screens. A filter and the selection change nothing to it.
    pub(crate) fn settle_sides(&mut self, mut keys: Vec<String>) {
        let mut sides = std::mem::take(&mut self.zoom.sides);
        self.follow_sides(&mut sides);
        // The great oak may have shown one before the tree had it, and chosen: it does
        // not cross the trunk there because the tree has it now.
        sides.join(&of_the_oak(self.aviary.oak().as_deref()));
        let filter = std::mem::take(&mut self.filter);
        let selected = self.selected.take();
        let shown = tree::shown(self);
        if shown.spread.is_none() {
            sides.seat(&shown.who);
        }
        self.filter = filter;
        self.selected = selected;
        keys.retain(|key| sides.side_of(key).is_none());
        self.zoom.apart = keys;
        self.zoom.sides = sides;
    }

    /// A lead or a coordinator that goes on in another session keeps its place.
    fn follow_sides(&self, sides: &mut Kept) {
        for agent in &self.snapshot.agents {
            for before in &agent.earlier {
                if self.agent(&before.session).is_none_or(|was| !was.alive) {
                    sides.follow(&before.session, &agent.session_id);
                }
            }
        }
    }

    /// Whether something still goes by this key.
    fn has_a_side(&self, key: &str) -> bool {
        let mut agents = self.snapshot.agents.iter();
        let mut missions = self.snapshot.missions.iter();
        agents.any(|a| a.session_id == key || a.mission.as_deref() == Some(key))
            || missions.any(|m| m.name == key && m.closed_on.is_none())
    }
}

/// What the file says. `None` when it is missing, damaged or not ours.
fn read(view: &Path) -> Option<Kept> {
    let file = view.with_file_name(FILE);
    let found = std::fs::metadata(&file).ok()?;
    if !found.is_file() || found.len() > LONGEST {
        return None;
    }
    let text = std::fs::read_to_string(&file).ok()?;
    match serde_json::from_str::<Kept>(&text) {
        Ok(found) => {
            // Each one once, whatever the file says.
            let mut kept = Kept::default();
            kept.join(&found);
            Some(kept)
        }
        Err(error) => {
            tracing::warn!("{}: {error}", file.display());
            None
        }
    }
}

/// The sides of the tree of the birds, which volee 0.29 kept there.
fn of_the_birds(view: &Path) -> Kept {
    of_the_oak(crate::aviary::shape(view).as_deref())
}

/// The sides the missions have on that great oak.
fn of_the_oak(tree: Option<&str>) -> Kept {
    let mut kept = Kept::default();
    for (side, key) in tree.into_iter().flat_map(crate::birds::sides) {
        let side = Side::from_sign(side);
        match side {
            // The first ones say it for all the sessions on their own.
            _ if key.starts_with(OWN) => {
                if key == ALONE || kept.alone.is_none() {
                    kept.alone = Some(side);
                }
            }
            Side::Left => kept.left.push(key),
            Side::Right => kept.right.push(key),
        }
    }
    kept
}

/// Begins with the sides of the last window.
///
/// The tree of a volee before 0.31 may have every mission on one side, with the
/// sessions on their own in front of them. As the cards have these on one side too,
/// a half of the screen would stay empty for good: that tree is set aside, once, and
/// every mission gets a side by the rule of today.
pub(crate) fn begin(app: &mut App, view: &Path) {
    let first = !view.with_file_name(FILE).exists();
    let written = read(view).unwrap_or_default();
    let mut sides = written.clone();
    let birds = of_the_birds(view);
    // At the next starts too, until the birds are shown and leave a newer tree.
    if birds.leaves_a_half_empty() && (first || written.parts(&birds)) {
        app.aviary.begin(None);
    } else {
        sides.join(&birds);
    }
    app.zoom.sides = sides;
    app.zoom.written = written;
}

/// Another window writes now.
struct Busy;

/// Keeps the other windows from writing, for as long as the file it returns is
/// there. One that shows something does not wait; `last`: it ends, and waits a
/// little.
fn hold(view: &Path, last: bool) -> Result<Option<File>, Busy> {
    let mut options = File::options();
    let Ok(file) = options
        .create(true)
        .append(true)
        .open(view.with_file_name(LOCK))
    else {
        return Ok(None);
    };
    for turn in 0..if last { TURNS } else { 1 } {
        if turn > 0 {
            std::thread::sleep(TURN);
        }
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::WouldBlock) => {}
            // This disk has no locks: better the sides without one than none.
            Err(TryLockError::Error(_)) => return Ok(None),
        }
    }
    Err(Busy)
}

/// Writes the sides, whole or not at all.
fn write(view: &Path, kept: &Kept) -> io::Result<()> {
    let file = view.with_file_name(FILE);
    let mut text = serde_json::to_string_pretty(kept)?;
    text.push('\n');
    let half = file.with_extension(format!("{}.tmp", std::process::id()));
    let wrote = std::fs::write(&half, text).and_then(|()| std::fs::rename(&half, &file));
    if wrote.is_err() {
        let _ = std::fs::remove_file(&half);
    }
    wrote
}

/// Writes the sides of `app` when one was added. Between the moment the file is
/// read again and the one it is written, no other window writes: what they added
/// stays, and a mission they gave a side to first has that one here too. While one
/// of them writes, this one tries again at its next turn.
pub(crate) fn keep(app: &mut App, view: &Path, last: bool) {
    if app.zoom.sides == app.zoom.written {
        return;
    }
    if let Some(dir) = view.parent()
        && let Err(error) = std::fs::create_dir_all(dir)
    {
        tracing::warn!("{}: {error}", dir.display());
    }
    let Ok(_held) = hold(view, last) else {
        return;
    };
    let mut kept = read(view).unwrap_or_default();
    app.follow_sides(&mut kept);
    kept.join(&app.zoom.sides);
    // Before the first answer of the daemon, everybody seems to be gone.
    if !app.snapshot.agents.is_empty() {
        kept.prune(|key| app.has_a_side(key));
    }
    if let Err(error) = write(view, &kept) {
        tracing::warn!("the sides of the missions are not kept: {error}");
    }
    app.zoom.sides.clone_from(&kept);
    // One that failed is tried again at the next change.
    app.zoom.written = kept;
}

#[cfg(test)]
mod tests;

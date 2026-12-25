//! The menu `␣` opens: words, each with its help, grouped. A letter alone does
//! what the panel under the cursor shows and is undone at once (move, open,
//! answer, read); what creates, ranks, closes, ends or changes the interface
//! goes through the menu, where the word and its help come before the action.
//!
//! The menu is data: each action has one entry, and the screens that name a
//! key sequence ("press ␣ a w") read it here.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::app::App;
use crate::can::Do;
use crate::draw::{Frame, boxed, put};
use crate::theme::{self, bold, fg};

/// What an entry does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    NewWorker,
    NewMission,
    NewLead,
    Link,
    Unlink,
    TellRole,
    Write,
    Again,
    Prepare,
    CloseMission,
    SetAside,
    EndAgent,
    /// One of the keys of the work screen: `d`, `r`, `f`, `m`, `e`, `E`.
    Work(char),
    Card,
    Setup,
    Theme,
    Sound,
    Demo,
    Birds,
    Keys,
    Messages,
    Quit,
}

impl Act {
    /// Whether it acts on the session selected.
    pub(crate) fn on_the_selection(self) -> bool {
        !matches!(
            self.needs(),
            None | Some(Do::New | Do::Again | Do::Setup | Do::Demo)
        )
    }

    /// The action [`App::can`] answers for; `None` for what can always be
    /// done.
    pub(crate) fn needs(self) -> Option<Do> {
        Some(match self {
            Self::NewWorker | Self::NewMission | Self::NewLead => Do::New,
            Self::Link => Do::Link,
            Self::Unlink => Do::Unlink,
            Self::TellRole => Do::TellRole,
            Self::Write => Do::Write,
            Self::Again => Do::Again,
            Self::Prepare => Do::Prepare,
            Self::CloseMission => Do::CloseMission,
            Self::SetAside => Do::SetAside,
            Self::EndAgent => Do::EndAgent,
            Self::Work('r') => Do::Review,
            Self::Work('f') => Do::Fix,
            Self::Work('m') => Do::Merge,
            Self::Work('e' | 'E') => Do::Edit,
            Self::Work(_) => Do::Diff,
            Self::Card => Do::Open,
            Self::Setup => Do::Setup,
            Self::Demo => Do::Demo,
            Self::Theme | Self::Sound | Self::Birds | Self::Keys | Self::Messages | Self::Quit => {
                return None;
            }
        })
    }
}

/// What a key of the menu leads to.
#[derive(Clone, Copy, Debug)]
pub(crate) enum To {
    Group(&'static [Entry]),
    Do(Act),
}

/// One line of the menu.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Entry {
    pub(crate) key: char,
    pub(crate) word: &'static str,
    pub(crate) help: &'static str,
    pub(crate) to: To,
}

impl Entry {
    /// Whether the line is in the menu now: its action can be done, or one of
    /// its group can. `Err` is why not.
    pub(crate) fn offered(&self, app: &App) -> Result<(), String> {
        match self.to {
            To::Do(act) => act.needs().map_or(Ok(()), |what| app.can(what)),
            To::Group(entries) => {
                let mut said = entries.iter().map(|entry| entry.offered(app));
                let first = said.next().unwrap_or(Ok(()));
                if first.is_ok() || said.any(|other| other.is_ok()) {
                    return Ok(());
                }
                first
            }
        }
    }
}

const fn go(key: char, word: &'static str, help: &'static str, act: Act) -> Entry {
    Entry {
        key,
        word,
        help,
        to: To::Do(act),
    }
}

const fn group(
    key: char,
    word: &'static str,
    help: &'static str,
    entries: &'static [Entry],
) -> Entry {
    Entry {
        key,
        word,
        help,
        to: To::Group(entries),
    }
}

const AGENTS: &[Entry] = &[
    go('l', "new lead", "a session you talk to", Act::NewLead),
    go(
        'w',
        "new worker",
        "one task, one repository",
        Act::NewWorker,
    ),
    go(
        'm',
        "new mission",
        "one goal, several repositories",
        Act::NewMission,
    ),
    go(
        's',
        "write to it",
        "without opening it, and followed (also w)",
        Act::Write,
    ),
    go(
        'r',
        "resume…",
        "those a restart or a cut ended (also A)",
        Act::Again,
    ),
    go('a', "link…", "put the selected one under a lead", Act::Link),
    go('u', "unlink", "back to: on its own", Act::Unlink),
    go(
        't',
        "tell its role",
        "now, on its socket (your turn)",
        Act::TellRole,
    ),
    go(
        'p',
        "prepare",
        "what runs in a new worktree first",
        Act::Prepare,
    ),
    go(
        'c',
        "close mission",
        "its coordinator is told (asks)",
        Act::CloseMission,
    ),
    go(
        'z',
        "set aside",
        "work nobody took; its branch stays (asks)",
        Act::SetAside,
    ),
    go(
        'k',
        "end agent",
        "asks first, never by typing",
        Act::EndAgent,
    ),
];

const GIT: &[Entry] = &[
    go('d', "changes", "the diff against its base", Act::Work('d')),
    go('r', "review", "the AI pre-review", Act::Work('r')),
    go('f', "fix", "ask for a fix", Act::Work('f')),
    go(
        'm',
        "merge",
        "asks, then merges the tip read",
        Act::Work('m'),
    ),
];

const INTERFACE: &[Entry] = &[
    go('s', "setup", "what volee found, repositories", Act::Setup),
    go('t', "theme", "pick a theme, see it as you move", Act::Theme),
    go('n', "sound", "which sound, how loud, hear it", Act::Sound),
    go(
        'b',
        "birds",
        "every agent a bird in a tree (also b)",
        Act::Birds,
    ),
    go('d', "demo", "the interface on invented agents", Act::Demo),
];

pub(crate) const ROOT: &[Entry] = &[
    group('a', "agents…", "lead, worker, mission, link, end", AGENTS),
    group('g', "git…", "changes, review, fix, merge", GIT),
    go('o', "open", "everything volee knows of it", Act::Card),
    group('u', "interface…", "theme, sound, setup, demo", INTERFACE),
    go('k', "keys", "every key of this screen (also ?)", Act::Keys),
    go(
        'n',
        "messages",
        "your messages, questions first",
        Act::Messages,
    ),
    go('q', "quit", "the daemon keeps running", Act::Quit),
];

/// The menu at the end of `path`, or `None` when the path leads nowhere.
pub(crate) fn at(path: &[char]) -> Option<&'static [Entry]> {
    let mut entries = ROOT;
    for key in path {
        match entries.iter().find(|e| e.key == *key)?.to {
            To::Group(next) => entries = next,
            To::Do(_) => return None,
        }
    }
    Some(entries)
}

/// The key sequence of an action, as written on screen: `␣ a w`.
pub(crate) fn sequence(act: Act) -> String {
    fn walk(entries: &[Entry], act: Act, path: &mut Vec<char>) -> bool {
        for entry in entries {
            path.push(entry.key);
            match entry.to {
                To::Do(found) if found == act => return true,
                To::Group(inner) if walk(inner, act, path) => return true,
                _ => {}
            }
            path.pop();
        }
        false
    }
    let mut path = Vec::new();
    walk(ROOT, act, &mut path);
    let keys: Vec<String> = path.iter().map(char::to_string).collect();
    format!("␣ {}", keys.join(" "))
}

/// The word of a group, for the title of its menu.
fn title(path: &[char]) -> String {
    let mut entries = ROOT;
    let mut words = Vec::new();
    for key in path {
        let Some(entry) = entries.iter().find(|e| e.key == *key) else {
            break;
        };
        words.push(entry.word.trim_end_matches('…'));
        if let To::Group(next) = entry.to {
            entries = next;
        }
    }
    if words.is_empty() {
        "␣ leader · esc closes".to_owned()
    } else {
        let keys: Vec<String> = path.iter().map(char::to_string).collect();
        format!("␣ {} · {}", keys.join(" "), words.join(" · "))
    }
}

/// Draws the menu at the end of `path` in the bottom right of `area`.
pub(crate) fn draw(app: &App, path: &[char], buffer: &mut Buffer, area: Rect) {
    let Some(entries) = at(path) else {
        return;
    };
    let entries: Vec<&Entry> = entries.iter().filter(|e| e.offered(app).is_ok()).collect();
    let height = u16::try_from(entries.len() + 2).unwrap_or(u16::MAX);
    let width = 62.min(area.width.saturating_sub(2));
    let at = Rect::new(
        area.right().saturating_sub(width + 1),
        area.bottom().saturating_sub(height + 1),
        width,
        height.min(area.height),
    );
    for y in at.y..at.bottom() {
        for x in at.x..at.right() {
            buffer[(x, y)].reset();
        }
    }
    let heading = if path.is_empty() {
        title(path)
    } else {
        match app.selected_agent() {
            Some(agent) => format!("{} · applies to {}", title(path), App::name(agent)),
            None => title(path),
        }
    };
    let inside = boxed(buffer, at, &heading, Frame::Plain);
    for (row, entry) in entries.iter().enumerate() {
        let y = inside.y + u16::try_from(row).unwrap_or(0);
        if y >= inside.bottom() {
            break;
        }
        let x = put(
            buffer,
            inside.x + 1,
            y,
            2,
            &entry.key.to_string(),
            bold(theme::LAVENDER),
        );
        let x = put(
            buffer,
            x + 1,
            y,
            16,
            &format!("{:<15}", entry.word),
            fg(theme::TEXT),
        );
        put(
            buffer,
            x,
            y,
            inside.right().saturating_sub(x + 1),
            entry.help,
            fg(theme::DIM),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_never_has_two_meanings_in_one_menu() {
        fn check(entries: &[Entry]) {
            let mut keys: Vec<char> = entries.iter().map(|e| e.key).collect();
            keys.sort_unstable();
            let all = keys.len();
            keys.dedup();
            assert_eq!(all, keys.len(), "{entries:?}");
            for entry in entries {
                if let To::Group(inner) = entry.to {
                    check(inner);
                }
            }
        }
        check(ROOT);
    }

    #[test]
    fn the_sequence_of_an_action_is_read_from_the_menu() {
        assert_eq!(sequence(Act::NewWorker), "␣ a w");
        assert_eq!(sequence(Act::Link), "␣ a a");
        assert_eq!(sequence(Act::Theme), "␣ u t");
        assert_eq!(sequence(Act::Setup), "␣ u s");
        assert_eq!(sequence(Act::CloseMission), "␣ a c");
        assert_eq!(sequence(Act::EndAgent), "␣ a k");
    }

    #[test]
    fn a_path_leads_to_a_group_and_no_further() {
        assert_eq!(at(&[]).map(<[Entry]>::len), Some(ROOT.len()));
        assert!(at(&['a']).is_some());
        assert!(at(&['a', 'w']).is_none());
        assert!(at(&['z']).is_none());
    }
}

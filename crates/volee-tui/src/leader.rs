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
use crate::draw::{put, windows};
use crate::drawer::Drawer;
use crate::theme::{self, bold, fg};

/// What an entry does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    NewWorker,
    NewMission,
    NewLead,
    Link,
    Unlink,
    /// A fresh conversation for a heavy lead, or back to its earlier one.
    Fresh,
    TellRole,
    SendReports,
    Write,
    Again,
    Prepare,
    Rename,
    CloseMission,
    SetAside,
    EndAgent,
    /// One of the keys of the work screen: `d`, `r`, `f`, `m`, `e`, `E`.
    Work(char),
    Card,
    Setup,
    Settings,
    /// The settings of the selected agent.
    Tune,
    Theme,
    Sound,
    Demo,
    Birds,
    Keys,
    /// A window over the tree.
    Open(Drawer),
    /// The tree as a list, and back.
    Turn,
    Filter,
    Quit,
}

impl Act {
    /// Whether it acts on the session selected.
    pub(crate) fn on_the_selection(self) -> bool {
        !matches!(
            self.needs(),
            None | Some(Do::New | Do::Again | Do::Setup | Do::Demo | Do::Filter)
        )
    }

    /// The action [`App::can`] answers for; `None` for what can always be
    /// done.
    pub(crate) fn needs(self) -> Option<Do> {
        Some(match self {
            Self::NewWorker | Self::NewMission | Self::NewLead => Do::New,
            Self::Link => Do::Link,
            Self::Unlink => Do::Unlink,
            Self::Fresh => Do::Fresh,
            Self::TellRole => Do::TellRole,
            Self::SendReports => Do::SendReports,
            Self::Write => Do::Write,
            Self::Again => Do::Again,
            Self::Prepare => Do::Prepare,
            Self::Rename => Do::Rename,
            Self::Tune => Do::Tune,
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
            Self::Filter => Do::Filter,
            Self::Settings
            | Self::Theme
            | Self::Sound
            | Self::Birds
            | Self::Keys
            | Self::Open(_)
            | Self::Turn
            | Self::Quit => return None,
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
    /// Its word and what it says beside: a mission that is over is put away with
    /// the others that are.
    pub(crate) fn said(&self, app: &App) -> (&'static str, &'static str) {
        match self.to {
            To::Do(Act::SetAside) if app.on_one_over() => {
                ("close finished", "every mission that is over (asks)")
            }
            _ => (self.word, self.help),
        }
    }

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
        "new mission",
        "say what: one agent does it all",
        Act::NewWorker,
    ),
    go(
        'm',
        "coordinated",
        "its coordinator starts several agents",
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
        'f',
        "fresh conversation",
        "for a heavy lead, or back to its earlier one (asks)",
        Act::Fresh,
    ),
    go(
        't',
        "tell its role",
        "now, on its socket (your turn)",
        Act::TellRole,
    ),
    go(
        'h',
        "send held reports",
        "those volee holds for it, now (wakes it)",
        Act::SendReports,
    ),
    go(
        'p',
        "prepare",
        "what runs in a new worktree first",
        Act::Prepare,
    ),
    go(
        'n',
        "another name",
        "for its mission, or for a lead",
        Act::Rename,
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
        "after how long they come (b: now)",
        Act::Birds,
    ),
    go('d', "demo", "the interface on invented agents", Act::Demo),
];

pub(crate) const ROOT: &[Entry] = &[
    group('a', "agents…", "lead, mission, link, end", AGENTS),
    group('g', "git…", "changes, review, fix, merge", GIT),
    go('o', "open", "everything volee knows of it", Act::Card),
    group('u', "interface…", "theme, sound, setup, demo", INTERFACE),
    go(
        ',',
        "settings",
        "of volee: who decides, sound (also ,)",
        Act::Settings,
    ),
    go(
        'S',
        "its settings",
        "of the selected agent (also S)",
        Act::Tune,
    ),
    go('k', "keys", "every key of this screen (also ?)", Act::Keys),
    go(
        'M',
        "Messages",
        "who waits for you, and answering",
        Act::Open(Drawer::Messages),
    ),
    go(
        'R',
        "To review",
        "the finished work, one line each",
        Act::Open(Drawer::ToReview),
    ),
    go(
        'J',
        "Journal",
        "what happened, the newest first",
        Act::Open(Drawer::Journal),
    ),
    go(
        'W',
        "Worktrees",
        "what each one weighs, and tidying",
        Act::Open(Drawer::Worktrees),
    ),
    go(
        'H',
        "History",
        "the closed missions, and their result",
        Act::Open(Drawer::History),
    ),
    go('v', "tree or list", "the same agents, as a list", Act::Turn),
    go('/', "filter", "who the tree shows (also /)", Act::Filter),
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
        "␣ leader".to_owned()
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
    let rows = u16::try_from(entries.len() + 2).unwrap_or(u16::MAX);
    let width = 64.min(area.width.saturating_sub(2));
    // The interface is the same for every agent.
    let agent = app.selected_agent();
    let heading = match agent.filter(|_| !matches!(path.first(), None | Some('u'))) {
        Some(agent) => format!("{} · applies to {}", title(path), App::name(agent)),
        None => title(path),
    };
    let inside = windows::in_the_corner(buffer, area, width, rows, &heading);
    for (row, entry) in entries.iter().enumerate() {
        let (word, help) = entry.said(app);
        let y = inside.y + u16::try_from(row).unwrap_or(0);
        if y >= inside.bottom() {
            return;
        }
        let x = put(
            buffer,
            inside.x + 2,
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
            &format!("{word:<15}"),
            fg(theme::TEXT),
        );
        put(
            buffer,
            x,
            y,
            inside.right().saturating_sub(x + 2),
            help,
            fg(theme::DIM),
        );
    }
    let back = if path.is_empty() {
        "esc close"
    } else {
        "esc close   ⌫ back"
    };
    windows::foot(buffer, inside, back);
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
    fn a_window_has_the_same_key_in_the_menu_and_on_the_tree() {
        for drawer in Drawer::ALL {
            let entry = ROOT.iter().find(|e| e.key == drawer.key()).unwrap();
            assert!(matches!(entry.to, To::Do(Act::Open(to)) if to == drawer));
            assert_eq!(entry.word, drawer.name());
        }
    }

    #[test]
    fn the_sequence_of_an_action_is_read_from_the_menu() {
        assert_eq!(sequence(Act::NewWorker), "␣ a w");
        assert_eq!(sequence(Act::Link), "␣ a a");
        assert_eq!(sequence(Act::Theme), "␣ u t");
        assert_eq!(sequence(Act::Setup), "␣ u s");
        assert_eq!(sequence(Act::Settings), "␣ ,");
        assert_eq!(sequence(Act::Tune), "␣ S");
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

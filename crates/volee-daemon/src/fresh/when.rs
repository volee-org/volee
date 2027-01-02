//! When a lead is given a fresh conversation (ADR 0080, section 1): seven
//! conditions, each a fact that was read, and the sentence of each refusal.
//! Pure: [`Facts`] is filled elsewhere, and judged here.
//!
//! A fact that could not be read is never taken as true: it refuses, and says
//! which one.

use volee_proto::tune::ModeMoved;
use volee_proto::weight::{CacheState, tokens};

use super::values::{Ratio, Values};

/// What keeps a lead from being at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Rest {
    /// Its turn ended, and no subagent of it works.
    #[default]
    Rests,
    /// It is in a turn, or a subagent of it works.
    Works,
    /// A question or a permission of its own waits.
    Asks,
}

/// The notes the lead keeps of what the person decided: when they were written,
/// never what they say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Notes {
    /// There is no file.
    #[default]
    Missing,
    /// There is one, and its date cannot be read.
    Unreadable,
    /// When the file system says it was last written, and when the last hook of
    /// the lead said that it wrote it; `None` when no hook did.
    Written { file: i64, hook: Option<i64> },
}

/// Everything that is read of a lead before it is replaced. Times are in
/// milliseconds. `None` is always "could not be read".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Each is one fact that was read.
pub(crate) struct Facts {
    pub(crate) now: i64,
    /// volee started it, and its launch is proven to be of this session.
    pub(crate) ours: bool,
    /// It runs in the background, not in a terminal or a pane of the person.
    pub(crate) background: bool,

    /// The size of its last request.
    pub(crate) tokens: Option<u64>,
    /// Its auto-compact window.
    pub(crate) window: Option<u64>,
    /// Its model, as it runs.
    pub(crate) model: Option<String>,
    /// The state of its cache now.
    pub(crate) cache: Option<CacheState>,
    /// When it last answered, how long its cache lives after an answer, and when
    /// it turns cold: each as it was read, or `None`.
    pub(crate) answered_at: Option<i64>,
    pub(crate) lifetime_ms: Option<i64>,
    pub(crate) cold_at: Option<i64>,

    pub(crate) rest: Rest,
    /// Its last words read as a wait for the person (ADR 0065): a guess that holds
    /// the replacement as a question does.
    pub(crate) waits_in_words: bool,

    /// What its last `Stop` listed as still running; `None` when it gave no list.
    pub(crate) tasks: Option<Vec<String>>,
    /// The prompts its last `Stop` left scheduled; `None` when it gave no list.
    pub(crate) crons: Option<u32>,
    /// The programs proven to be its own that run; `None` when the list of
    /// programs did not answer.
    pub(crate) programs: Option<Vec<String>>,

    /// The agent under it whose question it was told of and has not answered.
    pub(crate) asked_by: Option<String>,
    /// A change of its settings waits for a yes.
    pub(crate) change_waits: bool,

    /// Whether a terminal shows it; `None` when the system does not say, or was
    /// not asked: [`needs_shown`] says when it is.
    pub(crate) shown: Option<bool>,
    /// volee's own view of it is open.
    pub(crate) view_open: bool,
    /// Whether a draft is kept for it; `None` when the file cannot be read.
    pub(crate) draft: Option<bool>,
    /// A message of the person to it waits, or was handed over and is not proven;
    /// `None` when the messages cannot be read.
    pub(crate) letter_on_its_way: Option<bool>,
    /// Its last prompt that is the person's, or not proven to be somebody else's.
    pub(crate) prompted_at: Option<i64>,
    /// The last word of the person to it: that prompt, or their last message
    /// from volee, the later one.
    pub(crate) last_word_at: Option<i64>,

    pub(crate) notes: Notes,

    /// A report or a message of volee to it was sent and is not proven; `None` when
    /// they cannot be read.
    pub(crate) in_flight: Option<bool>,
    /// Something else of volee holds its session.
    pub(crate) claimed: bool,

    /// Its mode was changed in its conversation.
    pub(crate) mode_moved: Option<ModeMoved>,
    /// Whether volee can tell what its temporary folder holds.
    pub(crate) temporary_known: bool,
}

/// Whether the cache is cold: the cheapest moment, since nothing warm is left
/// behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Moment {
    /// Heavy and cold: the one to prefer.
    Cold,
    /// Heavy, and its cache is warm or was not read: only on the person's yes.
    Warm,
}

/// Why a heavy lead is not replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// It is not at rest: nothing is said, its turn ends by itself.
    Works,
    /// Something runs with it.
    RunsWith(String),
    /// It asks something.
    Asks,
    /// Its last words read as a wait for the person: a guess (ADR 0065).
    SeemsToAsk,
    /// This agent asks it something.
    IsAsked(String),
    /// A change of its settings waits for the person.
    ChangeWaits,
    /// The person is writing to it.
    Writing,
    /// The person wrote to it too recently.
    NotQuiet,
    /// A message or a report is on its way.
    OnItsWay,
    /// Something else of volee starts it or ends it.
    Held,
    /// Its notes are missing, or older than the person's last word, at this time.
    Notes(Option<i64>),
    /// Its mode was changed in its conversation.
    Mode(ModeMoved),
    /// It is in a terminal of the person.
    Terminal,
    /// volee did not start it.
    NotOurs,
    /// Nobody can tell whether it has temporary files.
    Temporary,
    /// This fact could not be read.
    Unread(&'static str),
}

impl Refusal {
    /// The sentence, for the line of the lead and for the Journal. `when` writes
    /// a time for a person.
    pub(crate) fn said(&self, when: impl Fn(i64) -> String) -> String {
        let yet = if *self == Self::Works { " yet" } else { "" };
        format!("not replaced{yet}: {}", self.why(when))
    }

    /// The same, without what it holds back.
    pub(super) fn why(&self, when: impl Fn(i64) -> String) -> String {
        match self {
            Self::Works => "it works".to_owned(),
            Self::RunsWith(what) => {
                format!("something still runs with it ({what}), and would end with it")
            }
            Self::Asks => "it asks something".to_owned(),
            Self::SeemsToAsk => "it seems to wait for you (read in its last \
                                 words, a guess). Answer it, or write to it"
                .to_owned(),
            Self::IsAsked(agent) => format!("{agent} asks it something"),
            Self::ChangeWaits => "a change of its settings waits for your yes".to_owned(),
            Self::Writing => "you are writing to it".to_owned(),
            Self::NotQuiet => "you wrote to it a moment ago".to_owned(),
            Self::OnItsWay => "a message to it is on its way and not proven yet".to_owned(),
            Self::Held => "volee starts it or ends it for something else".to_owned(),
            Self::Notes(word) => {
                let word = word.map_or_else(String::new, |at| format!(" ({})", when(at)));
                format!(
                    "its notes are older than your last word to it{word}, or it has \
                     none. What you decided since would be lost"
                )
            }
            Self::Mode(moved) => format!(
                "its mode was changed in its conversation ({}, chosen: {}); a fresh \
                 one would start in {}. Say which",
                moved.now, moved.chosen, moved.chosen
            ),
            Self::Terminal => "it is in a terminal of yours. Its handover is ready: \
                               type `/clear` there"
                .to_owned(),
            Self::NotOurs => "volee did not start it, and does not know the options \
                              it runs with"
                .to_owned(),
            Self::Temporary => "volee cannot tell whether it has temporary files".to_owned(),
            Self::Unread(what) => format!("volee cannot read {what}"),
        }
    }

    /// Whether it ends by itself in a moment: it is then neither said nor
    /// written in the Journal.
    pub(crate) const fn passes(&self) -> bool {
        matches!(self, Self::Works | Self::Held)
    }
}

/// What is to be done of a lead now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Its size is not known: there is neither advice nor replacement.
    Unmeasured,
    /// It is not heavy.
    Light,
    /// It is heavy, and not replaced.
    Refused { tokens: u64, why: Refusal },
    /// It is heavy, and every condition holds.
    Now { tokens: u64, moment: Moment },
}

/// How a lead of `tokens` is said to be heavy.
pub(crate) fn heavy_words(size: u64, moment: Moment) -> String {
    match moment {
        Moment::Cold => format!(
            "its conversation is {} and its cache is cold: its next turn writes all of it again",
            tokens(size)
        ),
        Moment::Warm => format!(
            "its conversation is {}: each turn reads all of it again",
            tokens(size)
        ),
    }
}

/// Judges a lead. `quiet_ms`: how long the person must not have written to it.
pub(crate) fn judge(facts: &Facts, values: &Values, quiet_ms: i64) -> Verdict {
    if facts.tokens.is_none() {
        return Verdict::Unmeasured;
    }
    let Some((tokens, moment)) = heavy(facts, values) else {
        return Verdict::Light;
    };
    match refusal(facts, quiet_ms) {
        Some(why) => Verdict::Refused { tokens, why },
        None => Verdict::Now { tokens, moment },
    }
}

/// The size of a heavy conversation, of a lead or of a worker: one table for all,
/// by model, window and cache. `None`: light, or nobody measured it.
pub(crate) fn heavy(facts: &Facts, values: &Values) -> Option<(u64, Moment)> {
    let size = facts.tokens?;
    let cache = facts.cache.unwrap_or(CacheState::Unknown);
    let from = values.heavy_from(Ratio::of(facts.model.as_deref()), facts.window, cache);
    let moment = match cache {
        CacheState::Cold => Moment::Cold,
        CacheState::Warm | CacheState::Unknown => Moment::Warm,
    };
    (size >= from).then_some((size, moment))
}

/// The size of a lead that only its notes hold back: every other condition
/// holds, and it is heavy, or would be once its cache is cold.
pub(crate) fn only_notes(facts: &Facts, values: &Values, quiet_ms: i64) -> Option<u64> {
    let size = facts.tokens?;
    let ratio = Ratio::of(facts.model.as_deref());
    let from = values.heavy_from(ratio, facts.window, CacheState::Cold);
    let notes = matches!(refusal(facts, quiet_ms), Some(Refusal::Notes(_)));
    (size >= from && notes).then_some(size)
}

/// Whether its cache is warm for sure: a note is asked of no other lead.
pub(crate) fn is_warm(facts: &Facts) -> bool {
    facts.cache == Some(CacheState::Warm)
}

/// Whether the lead is late in its rest and still warm: it has rested for the
/// share of the lifetime of its cache that `note_late` says, and the cache does
/// not turn cold within `note_before_cold_ms`. Each time was read: one that is
/// missing, or a look that comes after that window, and nothing is asked.
pub(crate) fn late_and_warm(facts: &Facts, values: &Values) -> bool {
    let (Some(answered), Some(lifetime), Some(cold_at)) =
        (facts.answered_at, facts.lifetime_ms, facts.cold_at)
    else {
        return false;
    };
    let (part, of) = values.note_late;
    let from = answered + lifetime / of.max(1) * part;
    is_warm(facts) && facts.now >= from && facts.now < cold_at - values.note_before_cold_ms
}

/// What [`refusal`] says while nobody read whether a terminal shows the lead.
const SHOWN: &str = "whether a terminal shows it";

/// Whether [`Facts::shown`] is the one thing left to read: the lead is heavy, or
/// would be once its cache is cold, and every condition before that one holds.
/// Telling it lists every program of the machine. Measured in 0.32.0: read at each
/// look, it was a `ps` of the whole machine twice a second while agents work, for a
/// lead that nothing would replace.
pub(crate) fn needs_shown(facts: &Facts, values: &Values, quiet_ms: i64) -> bool {
    let Some(size) = facts.tokens else {
        return false;
    };
    let ratio = Ratio::of(facts.model.as_deref());
    let from = values.heavy_from(ratio, facts.window, CacheState::Cold);
    size >= from
        && facts.shown.is_none()
        && refusal(facts, quiet_ms) == Some(Refusal::Unread(SHOWN))
}

/// The first condition of a heavy lead that does not hold.
pub(crate) fn refusal(facts: &Facts, quiet_ms: i64) -> Option<Refusal> {
    if !facts.ours {
        return Some(Refusal::NotOurs);
    }
    if !facts.background {
        return Some(Refusal::Terminal);
    }
    let groups = [turn, runs, asked];
    (groups.iter().find_map(|group| group(facts)))
        .or_else(|| written_to(facts, quiet_ms))
        .or_else(|| notes(facts))
        // What is carried.
        .or_else(|| facts.mode_moved.clone().map(Refusal::Mode))
        .or_else(|| temporary(facts))
}

/// 2. It rests. A wait read in its words holds it as a question does.
pub(super) fn turn(facts: &Facts) -> Option<Refusal> {
    match facts.rest {
        Rest::Works => Some(Refusal::Works),
        Rest::Asks => Some(Refusal::Asks),
        Rest::Rests => facts.waits_in_words.then_some(Refusal::SeemsToAsk),
    }
}

/// 3. Nothing runs with it.
pub(super) fn runs(facts: &Facts) -> Option<Refusal> {
    let Some(tasks) = &facts.tasks else {
        return Some(Refusal::Unread("what its last turn left running"));
    };
    let Some(crons) = facts.crons else {
        return Some(Refusal::Unread("the prompts its last turn left scheduled"));
    };
    let Some(programs) = &facts.programs else {
        return Some(Refusal::Unread("which programs run"));
    };
    let mut runs: Vec<String> = tasks.iter().chain(programs).cloned().collect();
    if crons > 0 {
        runs.push(format!("{crons} scheduled"));
    }
    (!runs.is_empty()).then(|| Refusal::RunsWith(runs.join(", ")))
}

/// 4. No question waits.
pub(super) fn asked(facts: &Facts) -> Option<Refusal> {
    if let Some(agent) = &facts.asked_by {
        return Some(Refusal::IsAsked(agent.clone()));
    }
    facts.change_waits.then_some(Refusal::ChangeWaits)
}

/// 5. The person is not writing to it, and 7. nothing of volee is in flight to it.
pub(super) fn written_to(facts: &Facts, quiet_ms: i64) -> Option<Refusal> {
    let Some(shown) = facts.shown else {
        return Some(Refusal::Unread(SHOWN));
    };
    let Some(draft) = facts.draft else {
        return Some(Refusal::Unread("whether you keep a draft for it"));
    };
    if shown || draft || facts.view_open {
        return Some(Refusal::Writing);
    }
    let (Some(letter), Some(in_flight)) = (facts.letter_on_its_way, facts.in_flight) else {
        return Some(Refusal::Unread("the messages to it"));
    };
    if letter {
        return Some(Refusal::OnItsWay);
    }
    let recent = |at: i64| facts.now - at < quiet_ms;
    if facts.prompted_at.is_some_and(recent) {
        return Some(Refusal::NotQuiet);
    }
    if in_flight {
        return Some(Refusal::OnItsWay);
    }
    facts.claimed.then_some(Refusal::Held)
}

/// 6. Its notes are newer than the person's last word: both dates say so.
fn notes(facts: &Facts) -> Option<Refusal> {
    let word = facts.last_word_at;
    match facts.notes {
        Notes::Missing => Some(Refusal::Notes(word)),
        Notes::Unreadable => Some(Refusal::Unread("when its notes were written")),
        Notes::Written { file, hook } => {
            let after = |at: i64| word.is_none_or(|word| at > word);
            (!after(file) || !hook.is_some_and(after)).then_some(Refusal::Notes(word))
        }
    }
}

/// What its temporary folder holds can be told.
pub(super) fn temporary(facts: &Facts) -> Option<Refusal> {
    (!facts.temporary_known).then_some(Refusal::Temporary)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3_600_000;
    const NOW: i64 = 100 * HOUR;

    /// A lead that every condition holds for: heavy, cold, at rest.
    fn ready() -> Facts {
        Facts {
            now: NOW,
            ours: true,
            background: true,
            tokens: Some(260_000),
            window: Some(400_000),
            model: Some("opus".to_owned()),
            cache: Some(CacheState::Cold),
            tasks: Some(Vec::new()),
            crons: Some(0),
            programs: Some(Vec::new()),
            shown: Some(false),
            draft: Some(false),
            prompted_at: Some(NOW - 2 * HOUR),
            last_word_at: Some(NOW - 2 * HOUR),
            notes: Notes::Written {
                file: NOW - 2 * HOUR + 60_000,
                hook: Some(NOW - 2 * HOUR + 59_000),
            },
            temporary_known: true,
            letter_on_its_way: Some(false),
            in_flight: Some(false),
            ..Facts::default()
        }
    }

    fn judged(facts: &Facts) -> Verdict {
        judge(facts, &Values::default(), HOUR)
    }

    fn refused(change: impl FnOnce(&mut Facts)) -> Refusal {
        let mut facts = ready();
        change(&mut facts);
        match judged(&facts) {
            Verdict::Refused { why, .. } => why,
            other => panic!("not refused: {other:?}"),
        }
    }

    fn said(refusal: &Refusal) -> String {
        refusal.said(|at| format!("at {at}"))
    }

    #[test]
    fn a_heavy_lead_at_rest_is_replaced_and_cold_is_the_moment_to_prefer() {
        let tokens = 260_000;
        let cold = Verdict::Now {
            tokens,
            moment: Moment::Cold,
        };
        assert_eq!(judged(&ready()), cold);
        for cache in [Some(CacheState::Warm), Some(CacheState::Unknown), None] {
            let facts = Facts { cache, ..ready() };
            let warm = Verdict::Now {
                tokens,
                moment: Moment::Warm,
            };
            assert_eq!(judged(&facts), warm);
        }
    }

    #[test]
    fn a_light_lead_and_one_nobody_measured_are_left_alone() {
        let light = Facts {
            tokens: Some(130_000),
            cache: Some(CacheState::Warm),
            ..ready()
        };
        assert_eq!(judged(&light), Verdict::Light);
        // The same size is heavy once its cache is cold.
        let cold = Facts {
            cache: Some(CacheState::Cold),
            ..light.clone()
        };
        assert!(matches!(
            judged(&cold),
            Verdict::Now {
                moment: Moment::Cold,
                ..
            }
        ));
        // Nothing is said of a light one, whatever else is true of it.
        let busy = Facts {
            rest: Rest::Works,
            ours: false,
            ..light
        };
        assert_eq!(judged(&busy), Verdict::Light);
        let unknown = Facts {
            tokens: None,
            ..ready()
        };
        assert_eq!(judged(&unknown), Verdict::Unmeasured);
    }

    #[test]
    fn it_is_not_replaced_while_it_works_or_asks() {
        let works = refused(|f| f.rest = Rest::Works);
        assert_eq!(works, Refusal::Works);
        assert!(works.passes());
        let asks = refused(|f| f.rest = Rest::Asks);
        assert_eq!(said(&asks), "not replaced: it asks something");
        assert!(!asks.passes());
        // A wait read in its last words is a guess, and holds it all the same.
        let seems = refused(|f| f.waits_in_words = true);
        assert_eq!(seems, Refusal::SeemsToAsk);
        assert!(said(&seems).contains("a guess") && !seems.passes());
        let asked = refused(|f| f.asked_by = Some("builder".to_owned()));
        assert_eq!(said(&asked), "not replaced: builder asks it something");
        let change = refused(|f| f.change_waits = true);
        assert_eq!(change, Refusal::ChangeWaits);
    }

    #[test]
    fn it_is_not_replaced_while_something_runs_with_it() {
        let runs = refused(|f| {
            f.tasks = Some(vec!["shell: cargo test".to_owned()]);
            f.programs = Some(vec!["server".to_owned()]);
            f.crons = Some(2);
        });
        assert_eq!(
            said(&runs),
            "not replaced: something still runs with it (shell: cargo test, server, 2 scheduled), \
             and would end with it"
        );
    }

    #[test]
    fn a_list_that_was_not_given_is_not_an_empty_list() {
        let tasks = refused(|f| f.tasks = None);
        assert_eq!(
            said(&tasks),
            "not replaced: volee cannot read what its last turn left running"
        );
        let crons = refused(|f| f.crons = None);
        assert_eq!(
            crons,
            Refusal::Unread("the prompts its last turn left scheduled")
        );
        assert_eq!(
            refused(|f| f.programs = None),
            Refusal::Unread("which programs run")
        );
        let shown = refused(|f| f.shown = None);
        assert_eq!(shown, Refusal::Unread("whether a terminal shows it"));
        let draft = refused(|f| f.draft = None);
        assert_eq!(draft, Refusal::Unread("whether you keep a draft for it"));
        for change in [
            (|f: &mut Facts| f.letter_on_its_way = None) as fn(&mut Facts),
            |f| f.in_flight = None,
        ] {
            assert_eq!(refused(change), Refusal::Unread("the messages to it"));
        }
    }

    /// Whether a terminal shows a lead is read from the list of every program:
    /// only once nothing else holds a heavy lead back.
    #[test]
    fn a_terminal_is_looked_for_only_when_nothing_else_holds_a_heavy_lead_back() {
        let values = Values::default();
        let needs = |change: fn(&mut Facts)| {
            let mut facts = Facts {
                shown: None,
                ..ready()
            };
            change(&mut facts);
            needs_shown(&facts, &values, HOUR)
        };
        assert!(needs(|_| {}));
        // Heavy only once its cache is cold: its notes may be asked for, so it is read.
        assert!(needs(|f| {
            f.tokens = Some(160_000);
            f.cache = Some(CacheState::Warm);
        }));
        for held in [
            (|f: &mut Facts| f.tokens = None) as fn(&mut Facts),
            |f| f.tokens = Some(40_000),
            |f| f.ours = false,
            |f| f.background = false,
            |f| f.rest = Rest::Works,
            |f| f.rest = Rest::Asks,
            |f| f.programs = Some(vec!["server".to_owned()]),
            |f| f.asked_by = Some("api".to_owned()),
            |f| f.change_waits = true,
            // Read already.
            |f| f.shown = Some(false),
        ] {
            assert!(!needs(held));
        }
    }

    #[test]
    fn it_is_not_replaced_while_the_person_writes_to_it() {
        for change in [
            (|f: &mut Facts| f.shown = Some(true)) as fn(&mut Facts),
            |f| f.draft = Some(true),
            |f| f.view_open = true,
        ] {
            let writing = refused(change);
            assert_eq!(said(&writing), "not replaced: you are writing to it");
        }
        let recent = refused(|f| f.prompted_at = Some(NOW - HOUR + 1));
        assert_eq!(recent, Refusal::NotQuiet);
        // Never written to by the person, it is quiet.
        let mut never = ready();
        never.prompted_at = None;
        assert!(matches!(judged(&never), Verdict::Now { .. }));
    }

    #[test]
    fn nothing_is_on_its_way_to_it() {
        let sentence = "not replaced: a message to it is on its way and not proven yet";
        assert_eq!(
            said(&refused(|f| f.letter_on_its_way = Some(true))),
            sentence
        );
        assert_eq!(said(&refused(|f| f.in_flight = Some(true))), sentence);
        let held = refused(|f| f.claimed = true);
        assert_eq!(held, Refusal::Held);
        assert!(held.passes());
    }

    #[test]
    fn its_notes_are_newer_than_the_last_word_of_the_person_by_both_dates() {
        let word = NOW - 2 * HOUR;
        let older = [
            Notes::Missing,
            Notes::Written {
                file: word - 1,
                hook: Some(word + 5),
            },
            Notes::Written {
                file: word + 5,
                hook: Some(word - 1),
            },
            // The file moved, and no hook says that the lead wrote it.
            Notes::Written {
                file: word + 5,
                hook: None,
            },
        ];
        for notes in older {
            let refusal = refused(|f| f.notes = notes);
            assert_eq!(refusal, Refusal::Notes(Some(word)), "{notes:?}");
        }
        let sentence = said(&Refusal::Notes(Some(7)));
        assert_eq!(
            sentence,
            "not replaced: its notes are older than your last word to it (at 7), or it has none. \
             What you decided since would be lost"
        );
        let unreadable = refused(|f| f.notes = Notes::Unreadable);
        assert_eq!(unreadable, Refusal::Unread("when its notes were written"));
        // A message from volee after the notes is a word too.
        let later = refused(|f| f.last_word_at = Some(NOW - HOUR));
        assert_eq!(later, Refusal::Notes(Some(NOW - HOUR)));
        // With no word of the person at all, notes are still asked for.
        let none = refused(|f| {
            f.last_word_at = None;
            f.notes = Notes::Missing;
        });
        assert_eq!(none, Refusal::Notes(None));
    }

    #[test]
    fn what_cannot_be_carried_refuses() {
        let moved = ModeMoved {
            chosen: "auto".to_owned(),
            now: "plan".to_owned(),
        };
        let mode = refused(|f| f.mode_moved = Some(moved));
        assert_eq!(
            said(&mode),
            "not replaced: its mode was changed in its conversation (plan, chosen: auto); a fresh \
             one would start in auto. Say which"
        );
        let temporary = refused(|f| f.temporary_known = false);
        assert_eq!(
            said(&temporary),
            "not replaced: volee cannot tell whether it has temporary files"
        );
    }

    #[test]
    fn a_lead_in_a_terminal_or_not_started_by_volee_is_never_replaced() {
        let terminal = refused(|f| f.background = false);
        assert_eq!(
            said(&terminal),
            "not replaced: it is in a terminal of yours. Its handover is ready: type `/clear` there"
        );
        assert_eq!(refused(|f| f.ours = false), Refusal::NotOurs);
    }

    #[test]
    fn heavy_is_said_with_its_size_and_its_cache() {
        assert_eq!(
            heavy_words(260_000, Moment::Cold),
            "its conversation is 260k and its cache is cold: its next turn writes all of it again"
        );
        assert!(heavy_words(1_200_000, Moment::Warm).starts_with("its conversation is 1.2M:"));
    }

    /// A lead whose notes are older than the person's last word, and nothing else.
    fn stale(tokens: u64, cache: CacheState) -> Facts {
        let mut facts = ready();
        facts.tokens = Some(tokens);
        facts.cache = Some(cache);
        facts.notes = Notes::Written {
            file: NOW - 3 * HOUR,
            hook: Some(NOW - 3 * HOUR),
        };
        facts
    }

    #[test]
    fn only_its_notes_hold_a_lead_from_the_cold_size() {
        let values = Values::default();
        let only = |facts: &Facts| only_notes(facts, &values, HOUR);
        // Warm and between the two sizes: not heavy yet, and it would be once cold.
        let between = stale(130_000, CacheState::Warm);
        assert_eq!(judged(&between), Verdict::Light);
        assert_eq!(only(&between), Some(130_000));
        assert_eq!(only(&stale(100_000, CacheState::Warm)), None);
        // Its notes are up to date, or something else holds it: nothing to ask.
        let mut noted = ready();
        noted.tokens = Some(130_000);
        assert_eq!(only(&noted), None);
        for change in [
            (|f| f.rest = Rest::Works) as fn(&mut Facts),
            |f| f.asked_by = Some("w1".to_owned()),
            |f| f.shown = Some(true),
            |f| f.prompted_at = Some(NOW - 60_000),
            |f| f.in_flight = Some(true),
            |f| f.background = false,
        ] {
            let mut held = stale(260_000, CacheState::Warm);
            change(&mut held);
            assert_eq!(only(&held), None, "{held:?}");
        }
        let mut unmeasured = stale(260_000, CacheState::Warm);
        unmeasured.tokens = None;
        assert_eq!(only(&unmeasured), None);
    }

    #[test]
    fn a_note_is_asked_late_in_a_rest_and_only_while_warm() {
        let values = Values::default();
        let at = |rested: i64, cache: CacheState| {
            let mut facts = stale(130_000, cache);
            facts.answered_at = Some(NOW - rested);
            facts.lifetime_ms = Some(HOUR);
            facts.cold_at = Some(NOW - rested + HOUR);
            facts
        };
        let minute = 60_000;
        assert!(!late_and_warm(&at(10 * minute, CacheState::Warm), &values));
        assert!(!late_and_warm(&at(39 * minute, CacheState::Warm), &values));
        assert!(late_and_warm(&at(40 * minute, CacheState::Warm), &values));
        assert!(late_and_warm(&at(58 * minute, CacheState::Warm), &values));
        // Too close to the end, or after it: the look came too late.
        assert!(!late_and_warm(
            &at(59 * minute + 1, CacheState::Warm),
            &values
        ));
        assert!(!late_and_warm(&at(61 * minute, CacheState::Cold), &values));
        assert!(!late_and_warm(
            &at(45 * minute, CacheState::Unknown),
            &values
        ));
        // A time that was not read is not taken as true.
        for forget in [
            (|f| f.answered_at = None) as fn(&mut Facts),
            |f| f.lifetime_ms = None,
            |f| f.cold_at = None,
        ] {
            let mut facts = at(45 * minute, CacheState::Warm);
            forget(&mut facts);
            assert!(!late_and_warm(&facts, &values));
        }
        assert!(is_warm(&at(0, CacheState::Warm)) && !is_warm(&at(0, CacheState::Unknown)));
    }
}

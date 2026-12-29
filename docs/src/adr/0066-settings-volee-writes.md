# 0066. Settings volee writes

- Status: Accepted. Amends [0031](0031-the-lead-answers-for-the-person.md) (where
  `lead.answers` is set) and [0032](0032-sound-when-an-agent-needs-you.md) (who
  writes `sound.json`).
- Date: 2026-12-27, amended on 2026-12-29: a line of `config.lua` is changed in volee
  too (*One order*, *A choice over a line*).

## Context

To let their lead answer for them, or to stop the reviews that use their quota, the
person had to know the name of a key, edit `config.lua` and, for most keys, restart
the daemon. The interface could change four things: the theme, the birds, their
delay and the sounds.

`config.lua` is a program the person writes, with their own comments and
conditions. volee has never written it once it is there and will not: rewriting a
program loses what it means.

A setting changed by volee is also a setting an agent can ask volee to change, and
one of them gives a lead a right of the person's.

## Decision

**A file of its own.** What the person chooses in volee goes to `settings.json`,
beside `config.lua`, unless it already has a file: the theme and the birds stay in
`tui.json`, the sounds in `sound.json`. Each is written whole and put in place at
once, what volee does not know in it is kept, and a file that cannot be read is
left as it is: a change is then refused and says so. One volee at a time reads,
changes and writes, held on the folder, so two at once lose nothing, and the file
keeps its rights.

**One order.** For each setting, what was chosen in volee over the line of
`config.lua`, then `config.lua`, then what was chosen in volee while `config.lua` said
nothing of it, then the default. One pure function (`volee_config::settings`) decides,
and says where the value comes from.

| `config.lua` | Chosen in volee | What holds | Shown as |
| --- | --- | --- | --- |
| nothing | nothing | the default | default |
| nothing | a value | the value chosen | chosen here |
| a line | nothing | the line | `config.lua`, with the line |
| a line | a value, over that line | the value chosen | chosen here, and what `config.lua` says |
| a line | a value, before the line was there | the line | `config.lua`, with the line |

So everything is set in volee, whether or not a line of `config.lua` says it, and volee
still never writes that file. `r` takes the choice away: the line holds again, or the
default when there is none. The commands, the theme picker, the window of the birds and
the sound window follow the same rule. The program that plays the sounds stays by hand
only: a file of volee's never wins over `config.lua` for it.

**A choice over a line is marked.** Up to 0.30.0, `config.lua` always won, so a file of
volee's may hold an older choice that has no effect under a line. It must not start to
count with an update, `lead.answers` above all. A choice made while `config.lua` holds the
setting is therefore written twice in the same file: its value where it always was, and
the same value under its name in `over_config_lua`:

```json
{ "review": { "auto": false }, "over_config_lua": { "review.auto": false } }
```

It wins over the line only when both say the same. A choice with no mark, from an older
volee or edited by hand, does not: it wins once it is chosen again. When `config.lua` does
not load as something is chosen, the mark is written, since the line cannot be ruled out,
but never for the right of the lead. An older volee does not know `over_config_lua`: it
keeps it, and goes by `config.lua` as it always did. If it changes the value, the two no
longer agree and the mark counts for nothing.

**For the right of the lead the mark is not enough.** `lead.answers` on wins over a "no" of
`config.lua` only when the daemon remembers that the person chose it over that very line.
If what `config.lua` says of it changes afterwards, that is forgotten: a "no" written there
later holds. An "off" chosen over an "on" of `config.lua` holds as long as the daemon or the
file says so, so that taking it out of the file does not give the right back. Going back to
an "on" of `config.lua` with `r` gives the right: it is asked twice, as turning it on is.

**The daemon changes them.** The interface and the commands ask it
(`settings.list`, `settings.set`). It reads the files again when one of them
changes, whoever changed it, so every value holds without a restart: reports,
reviews, notifications, the quiet hours, the right of the lead. It looks at them
every two seconds, since an edit by hand tells it nothing. The settings are part of the
snapshot, so every open interface follows. The theme picker, the sound window and the
window of the birds still write their own file: they try things out before they keep
one, and write only what they changed.

The guided start does the same for the review it asks about, and writes no line of it in
`config.lua`. When a line is there already, it shows it and does not ask.

**The automatic review is off until it is chosen.** It spends a quota, and someone who
leaves the guided start before its end never said yes. So its default is off since volee
0.31.0, on a new install. An install that already runs keeps what it has: the first daemon
of this version writes `review.auto` on as chosen in `settings.json`, once, and says it
once in the Journal. `r` then goes back to off.

What proves an install that already runs is in the database, looked at before the daemon
writes there: the settings a volee remembered, or an event of an agent. A file alone proves
nothing: `volee` itself creates the database, and a person may bring a `config.lua` to a new
machine. An install that shows neither never reviewed anything, and is a new one. The
daemon then remembers that this was settled, so a choice taken away later is not written
again.

Nothing is written when the value is said already, in `config.lua` or in `settings.json`:
it holds as before, and the default is off once it is taken away. When `config.lua`,
`settings.json` or the database cannot be read, volee writes no guess. The reviews go by
what is known, off when nothing is, and the daemon looks again when the files are corrected.

**Who may change one.** The daemon looks at who calls, as in
[0059](0059-in-doubt-it-is-not-the-person.md), never at what the call says. "The
person" is a program in a terminal with no agent above it, and "in the interface"
one whose process has an interface open, as the daemon sees it.

| | An agent volee knows | Nobody can tell | The person, with a command | The person, in the interface |
| --- | --- | --- | --- | --- |
| How volee looks and sounds: the theme, the animations, the birds, the sounds | no | yes, among the sounds of the system | yes | yes |
| What decides, spends or warns: the reviews, the reports, the notifications, the reminder, the quiet hours | no | no | yes | yes |
| Whether the lead answers for the person | no | no | no | yes |
| The program that plays the sounds | no | no | no | no: by hand only |

A script without a terminal still changes the theme at night: nothing is lost if an
agent did it. The last right of the third row is asked twice in the window, which
says what the lead can never do.

**A right counts only when volee wrote it.** The daemon keeps in its own database
what the person chose. `lead.answers` written in `settings.json` by anything else
does not count, before or after a restart, and the window and the Journal say so.
Another setting changed in the file counts, since a person may edit it, and the
Journal says it did not go through volee.

**What cannot be read gives nothing away.** When `settings.json` cannot be read, or
`config.lua` does not load, the lead does not answer, whatever the other file says. The
other settings keep what the daemon remembers of the person's choice, and whether it was
made over a line. When it remembers nothing of a file it never read, the reviews
are off, since they spend a quota, and the rest is at its default: a broken file
never cuts the notifications nor the reports. The daemon also remembers what
`config.lua` said when it last loaded: a "no" to the reviews written there still
holds after a restart, and the window says why.

**Only the sounds may fall silent, and never without a word.** Each key of
`sound.json` is read apart, so a wrong one costs no other. Nothing plays while
`enabled`, `quiet_hours` or a whole file, `config.lua` included, cannot be read, and
a kind whose own switch cannot be read is silent alone: someone who cut the sounds
is not woken by a typing mistake. Any other key is at its default,
`notify_unfocused` included, so the notification is never cut by one. The screen
names the file, the key and what it cuts, until it is corrected, and so it does for
the choice of the notification in `settings.json`. A wrong key that `config.lua` sets
cuts nothing. A whole `sound.json` that cannot be read silences whatever `config.lua`
says: a silence may have been chosen over it.

**What came while the notifications were off is not told later.** The daemon counts
it as seen: switched on again, they tell what comes from then on.

**The automatic review follows at once, both ways.** Switched off, no review starts
any more, one that waits for its turn included; one that runs already completes.
Switched on, it
covers what finishes from then on: the works that finished while it was off are
remembered, so that a switch never spends the quota on all of them at once.

**Every change is in the Journal**: what, from what, to what, and from where. It
never says that the person made it: for what decides, spends or warns, it says "from a
terminal, not proven to be you". One found in a file is said without an author, since
the daemon cannot tell who wrote it: that is also so for the theme, the sounds and the
birds kept by their own windows. At the first start with this memory, a lead that
answers already is said to be on, not to be turned on: what it was is not known.

**A lead that answers for the person is on screen as long as it does.** The top line
of every open interface says so, with the key that changes it, and "in config.lua" when
that file gives it. Nothing proves that the person gave this right, so they must see it
without reading the Journal.

**Both are said.** Where a choice wins over a line, the window and `volee config ls` give
the choice, what `config.lua` says and on which line: nobody finds a line without effect
and no reason for it.

## Consequences

- The window lists what the daemon lists. A setting added to the table is there with
  its key as its name, even in an interface that is older.
- The names of the keys are the ones of `config.lua`: what is chosen in the window
  can be moved there word for word, but for the plumage, which is not one.
- `volee theme set` and `volee sound set` go through the daemon, and start it when
  none runs.
- **This guards against an agent that oversteps, not against a program built to
  deceive.** An agent with a shell runs as the user. It can write `lead.answers =
  true` in `config.lua`, which is the person's word: it counts, unless "off" was chosen
  over it in volee, and the Journal says it came from there. It can write the daemon's database, and nothing says so. In a
  terminal of its own, such as a window it opens in the person's tmux, it passes for
  the person ([0059](0059-in-doubt-it-is-not-the-person.md)), and an interface it
  opens there passes for theirs: the parents of such a program are those of any other
  window. The top line of the interface is what tells the person. It can write the player in
  `sound.json`, a program the daemon then runs, which it could as well run itself.
  What closes this is the permission mode and the sandbox of the agent, not volee.

## Alternatives considered

- **Write `config.lua`.** One place to look at, but a program cannot be edited by
  another without losing what its author meant.
- **Let `config.lua` always win**, as up to 0.30.0. The person had to open a file to change
  what they saw in the window, for `lead.answers` first.
- **Let everything in `settings.json` win over `config.lua`.** Shorter to say, but an
  update would bring back choices that had no effect, and a line written after a choice
  would do nothing.
- **Tell an older choice by its date or by the version that wrote the file.** A file is
  written whole: one change would make all it holds recent.
- **Keep the marks in the database only.** The interface and the sounds read their files
  without the daemon, and the choice would not follow the files to another machine.
- **One file for everything**, `tui.json` and `sound.json` moved into it. Tidier, at
  the price of a migration, and an older volee would no longer read them.
- **Keep everything in the database.** Nothing an agent edits by hand, but nothing
  the person can read, copy to another machine or keep with their other files
  either.
- **Sign the file.** The key would be readable by whoever can write the file.

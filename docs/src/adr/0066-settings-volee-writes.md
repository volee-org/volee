# 0066. Settings volee writes

- Status: Accepted. Amends [0031](0031-the-lead-answers-for-the-person.md) (where
  `lead.answers` is set) and [0032](0032-sound-when-an-agent-needs-you.md) (who
  writes `sound.json`).
- Date: 2026-12-27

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

**One order.** For each setting, `config.lua`, then what was chosen in volee, then
the default. One pure function (`volee_config::settings`) decides, and says where
the value comes from. What `config.lua` sets cannot be changed in volee: the window
shows the line and opens it.

**The daemon changes them.** The interface and the commands ask it
(`settings.list`, `settings.set`). It reads the files again when one of them
changes, whoever changed it, so every value holds without a restart: reports,
reviews, notifications, the quiet hours, the right of the lead. It looks at them
every two seconds, since an edit by hand tells it nothing. The settings are part of the
snapshot, so every open interface follows. The theme picker, the sound window and the
window of the birds still write their own file: they try things out before they keep
one, and write only what they changed.

The guided start does the same for the review it asks about: a line it wrote in
`config.lua` would win over whatever the person chooses later.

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

**What cannot be read gives nothing away.** When a file cannot be read, or
`config.lua` does not load, the lead does not answer. The other settings keep what
the daemon remembers of the person's choice. When it remembers nothing, the reviews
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
the choice of the notification in `settings.json`. A key `config.lua` already sets
cuts nothing.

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
of every open interface says so, with the key that changes it, or "in
config.lua" when that file holds it. Nothing proves that the person gave this right, so
they must see it without reading the Journal.

**What `config.lua` holds is said first**, with its line, to whoever asks to change it.
Only the person is told to change it there: an agent is told why it changes nothing.

## Consequences

- The window lists what the daemon lists. A setting added to the table is there with
  its key as its name, even in an interface that is older.
- The names of the keys are the ones of `config.lua`: what is chosen in the window
  can be moved there word for word, but for the plumage, which is not one.
- `volee theme set` and `volee sound set` go through the daemon, and start it when
  none runs.
- **This guards against an agent that oversteps, not against a program built to
  deceive.** An agent with a shell runs as the user. It can write `lead.answers =
  true` in `config.lua`, which is the person's word: it counts, and the Journal says
  it came from there. It can write the daemon's database, and nothing says so. In a
  terminal of its own, such as a window it opens in the person's tmux, it passes for
  the person ([0059](0059-in-doubt-it-is-not-the-person.md)), and an interface it
  opens there passes for theirs: the parents of such a program are those of any other
  window. The top line of the interface is what tells the person. It can write the player in
  `sound.json`, a program the daemon then runs, which it could as well run itself.
  What closes this is the permission mode and the sandbox of the agent, not volee.

## Alternatives considered

- **Write `config.lua`.** One place to look at, but a program cannot be edited by
  another without losing what its author meant.
- **Let `settings.json` win over `config.lua`.** What is chosen last would always
  hold, but the person who wrote a line would find it without effect.
- **One file for everything**, `tui.json` and `sound.json` moved into it. Tidier, at
  the price of a migration, and an older volee would no longer read them.
- **Keep everything in the database.** Nothing an agent edits by hand, but nothing
  the person can read, copy to another machine or keep with their other files
  either.
- **Sign the file.** The key would be readable by whoever can write the file.

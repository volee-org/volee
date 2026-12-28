<!-- Page 12 of plan.md. Written for 0.30.0. Proofs in ../../home-texts/proofs.md,
     "Make it yours". PICTURE: a note for the design says which screen to show. -->

# Make it yours

After this page volee looks the way you like, and rings only when you want it to.

**Try it without risk.** `volee demo` opens the same settings and keeps nothing.

## Change a setting

1. Press `,` from any screen.
2. `↑` `↓` choose a line, `←` `→` change it. It holds at once.
3. `esc` closes.

What a line does is written beside it, with its default. `r` goes back to that default.

<!-- PICTURE: the window of the settings.
     Recorded screen: settings__tests__settings_sound_120x40. -->

## Choose when it calls you

At first, **only a question makes a sound**: one sound, and one more after half an hour if it
still waits.

| You would like | The line to change |
| --- | --- |
| No sound at all | *sounds* |
| A sound for a permission too, or for finished work | *a permission*, *finished work*. `p` plays the sound |
| A softer sound | *volume*, or another sound for *a question* |
| Silence at night | *quiet hours*. What waits stays on the screen, and rings once when they end |
| No second call | *remind me after* |
| No message from your computer | *system notification* |

With *system notification* on *when unseen*, your computer shows a message only when volee is not
in front of you.

Sounds and messages come whether or not volee is open on your screen.

## Choose the colors

`space`, `u`, `t` shows the themes, each on the whole screen as you move. `↵` keeps one, `esc`
goes back.

At first, volee follows your terminal, light or dark, and keeps its background. `b` paints the
background of the theme instead.

## Meet the birds

`b` shows your agents as birds in an oak at night. One weaves its nest: it works. One turns red
and calls: it waits for you. `esc` comes back.

- They come by themselves after five minutes without a key. Any key brings your screen back, and
  does nothing else.
- `r` plays, in half a minute, what happened since you last closed volee.
- `f` changes their feathers.

To choose when they come, or never: `space`, `u`, `b`. To stop everything that moves: *animations*
in the settings.

<!-- PICTURE: the oak with its birds, or the bird animation of the site.
     Recorded screen: aviary__tests__missions_100x30. -->

## Decide who does what without you

These lines change more than the look, under **who decides**:

| Line | At first | What it does |
| --- | --- | --- |
| *the lead answers for me* | off | [Its yes then counts as yours](work-with-a-lead.md#let-it-answer-questions-for-you) |
| *automatic review* | on | A second AI reads each finished work, on your quota. Off, you ask with `r` |
| *reports* | wake | A lead is woken when an agent under it stops |

**No agent can change them through volee.** An agent that can run any command could still edit
the file below: volee shows, on the top line, when the lead answers for you.

<details><summary>Write your settings in a file</summary>

`~/.config/volee/config.lua` holds the same settings, and others. `volee config init` writes a
commented example, and `volee config check` says whether it is right.

**What this file says wins.** The window then shows `config.lua` beside the line, and `e` opens it
there. [Every setting](settings.md).

</details>

<details><summary>The birds look wrong</summary>

They need a terminal with true color, of at least 80 columns and 24 rows. Without that, volee
shows them as a list in words. If you see empty boxes, press `x` until the drawing is right.

</details>

## Next

You know how to do everything volee is for. Keep [When something is
wrong](when-something-is-wrong.md) for the day you need it.

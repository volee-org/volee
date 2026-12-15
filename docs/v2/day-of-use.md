# Day of use: volee v2 next to volee 0.18

For Jeff's machine, where volee 0.18 stays installed (`~/.local/bin/volee`). v2 is
already built and installed in `~/.local/volee-v2/bin`; nothing is published.

**Always type `volee2`, never plain `volee`, for v2.** Plain `volee` is 0.18, with a
database and a daemon of its own. `volee2` keeps everything in
`~/.local/volee-v2/home`, created on first use. (The `config`, `state` and `data`
folders directly under `~/.local/volee-v2` are from an older trial and are not read.)

## First morning

In a Rex pane (tmux and herdr work too), fish:

```fish
fish_add_path --append ~/.local/volee-v2/bin   # --append: plain `volee` must stay 0.18
volee2                                          # starts the daemon and opens the interface
```

Then `q` to leave, and for each repository you want to decide from volee2:

```fish
volee2 doctor --project ~/Developer/Labs/slapeo
```

`doctor` writes volee's hooks in that project's `.claude/settings.local.json` and
nowhere else (the file holds a token: keep it out of git). **Restart `claude` in that
repository**: a session reads its hooks when it starts. Sessions without hooks are
still listed, with their state from `claude agents`, but their permissions and
questions stay in their own terminal. Agents launched from volee2 (`+`) have the
hooks already.

`+` offers the repositories of `config.lua`
(`volee2 config init`, then `repos = { name = { path = "~/..." } }`) and of
volee's `repos.json`.

## Keys

| Key | Does |
| --- | --- |
| `↑↓←→` `hjkl`, `1`-`5`, `/` | move; Tree, All, Messages, Journal, Worktrees; filter |
| `↵` | view the agent inside volee2: what you type goes to it; `ctrl+q` comes back |
| `p` | go to its pane in Rex or tmux (offered when volee2 runs there too; elsewhere it says why not) |
| `o` | open the card: the whole request, or the finished work |
| `y` `a` `n` `r` `t` | permission: allow, always, deny, deny with a reason, leave to the terminal |
| `space`, `↵` | a multiple-choice question: tick, send |
| `d` `r` `f` `m` `e` `E` `R` | finished work: diff, review, fix request, merge, edit file, edit worktree, risk |
| `x` | close the mission of the selected agent (asks for a line first; refused while it works or waits for you) |
| `+` `.` `?` `q` | new agent, show ended and closed missions, help, quit (the daemon keeps running) |

From a shell, `volee2 ls` lists the agents and `volee2 mission ls` the open
missions (`--all` adds the closed ones).

## Settings worth knowing (`volee2 config init`, then restart the daemon)

- **Notifications are on**: a macOS notification when an agent waits for a permission
  or an answer and no volee2 is open. Off: `notifications = { enabled = false }`.
- **Every finished work is reviewed by Claude** (`/code-review`, haiku), which uses
  your quota. Off: `review = { auto = false }`.
- **Animations are on**, and run only while something works or calls you
  ([tui-animations.md](tui-animations.md)). Off: `animations = false`.
- `d` uses git with delta. `diff = "nvim"` opens Diffview. `diff = "lazygit"` shows
  uncommitted changes only: nothing on committed work.

## Expect

- Claude Code runs in **auto mode** on this machine, so permission requests are rare:
  `ask` rules and the dialogs auto mode keeps. Questions and finished work show as usual.
- For a few seconds after the daemon starts, agents have no repository or branch yet.
- `p` to an agent in **another** Rex session focuses its pane but does not switch to
  that session unless Rex's Remote Control is on; volee2 says which one to open.
- A repository Claude Code never worked in asks to trust it in the new tab.
- No Zellij adapter. The view (`↵`) is for Rex and tmux panes; in herdr `↵` goes to the pane.
- In tmux, `Shift+Enter` reaches the agent from the view only with `set -g extended-keys on`.
- Notifications were checked with a stand-in for `osascript`, never seen on screen.

## Stop, update, remove

```fish
volee2 daemon stop                                          # the daemon outlives the interface
volee2 doctor --remove --project ~/Developer/Labs/slapeo    # take the hooks out of a repository
```

Update from a checkout of `v2` (Rust, Node and `dist` needed), then `volee2 daemon stop`:

```sh
export PATH=/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH
(cd ui && npm ci && npm run build) && scripts/install-local.sh
```

To remove v2 altogether: the hooks as above, `volee2 daemon stop`, then delete
`~/.local/volee-v2`. 0.18 is untouched throughout.

## Why `volee2`

Run with the default directories, v2 and 0.18 share `~/.local/state/volee`: on
2026-11-23 v2 migrated a copy of the 0.18 database, and its `daemon stop` stopped the
0.18 daemon. Since then v2 refuses a 0.x database, and `volee2` has its own
directories. The real 0.18 database, found at schema 6 that day, was repaired (copy
kept in `~/.local/state/volee/volee.db.before-v2-repair`).

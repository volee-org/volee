# Configuration

Everything volee reads is in `~/.config/volee/` (or `$XDG_CONFIG_HOME/volee`,
or `$VOLEE_CONFIG_DIR`). Every file is optional.

| File | Holds | Written by | Read |
| --- | --- | --- | --- |
| `config.lua` | The machine's settings | You, or the setup when there is none | When the daemon starts |
| `repos.json` | Repositories added without editing Lua | `volee repos add`, `rm`, the setup | When it changes |
| `rules.lua` | Risk, review, merge and held questions | You | When it changes |
| `tui.json` | The theme chosen in the interface | volee | When the interface starts |

Rules are covered in [Rules files](../reference/rules.md), since a repository
can bring its own. The other files are described here.

```sh
volee config init                          # write a commented example config.lua
volee config init --repo ~/code/api        # or one that lists these repositories
volee config check                         # run it and show what it sets
volee config path                          # where it is
```

Restart the daemon after changing `config.lua` (`volee daemon stop`; the next
command starts it). A `config.lua` written while the daemon runs without one is
picked up as it is.

## config.lua

It is Lua that returns a table, run in the same sandbox as the rules (no `io`,
no `require`, limited time and memory). It is data: a function in it is an
error. Unknown keys are errors, so a typo never becomes a setting that
silently does nothing. When the file fails, the error says the file and the
line, and the daemon runs with the defaults.

```lua
return {
  repos = {
    api = { path = "~/code/api", base = "develop", merge = "squash" },
    web = { path = "~/code/web" },
  },
  hooks = { port = 47835, permission_timeout = 3600 },
  review = { auto = false },
  editors = {
    { name = "nvim", where = "pane", open = "nvim +{line} {file}", open_dir = "nvim {dir}" },
  },
  theme = "nord",
}
```

Because it is Lua, a value can be computed:

```lua
local repos = {}
for _, name in ipairs({ "api", "web", "docs" }) do
  repos[name] = { path = "~/code/" .. name }
end
return { repos = repos }
```

## repos

One entry per repository you want to name. The key is a name made of letters,
digits, `-`, `_` and `.`. volee finds the repository of every session by its
directory whether it is listed or not; an entry adds a name and settings.

| Key | Meaning |
| --- | --- |
| `path` | The main checkout. `~` is expanded. Required. |
| `base` | The branch work is compared with and merged into. When unset, volee reads it from git. |
| `merge` | How a pull request is merged: `"merge"`, `"squash"` or `"rebase"`. When unset, the first the repository allows. A repository without a remote is merged with a merge commit. |

`repos.json`, beside `config.lua`, holds the repositories added with
`volee repos add <path>` or by the setup. An entry of `config.lua` wins over one
of the same name or path, and volee never rewrites `config.lua`.

### The base branch

Every screen and the merge use the same rule. The first of these applies:

1. `repos.<name>.base`;
2. the other branch the branch tracks;
3. the branch its reflog says it was created from;
4. the branch checked out in the main checkout, when it holds the commit the
   branch was created at (where `claude -w` forks from);
5. the default branch of `origin`;
6. else a **guess**: the default branch, or the nearest local branch that is
   not already merged into another.

A guess is shown as `(guess)`. The merge confirmation says it, nothing is
merged by itself on it, and a refused merge asks you to set `base`.

## hooks

| Key | Default | Meaning |
| --- | --- | --- |
| `port` | unset | The port on `127.0.0.1` where the daemon receives Claude Code's hooks. Unset, the daemon takes `47835` or, when that is taken, a free port, and remembers the choice in `hook-port` in the state directory so that it stays the same across restarts. `volee doctor` says which port is in use and why; the setup and `volee doctor` write that port into the hook settings. Set it to choose; a port you set that is taken stops the daemon. |
| `permission_timeout` | `3600` | Seconds a permission request waits for your decision; afterwards only Claude Code's own dialog remains. |

Both are written into the hook settings by `volee doctor`: run it again after a
change. How long a **question** is held is a rule
(`held_question_timeout`, see [rules](../reference/rules.md)), for the same
reason.

## review

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `true` | Whether finished work is reviewed at all. |
| `auto` | `true` | Review as soon as an agent has finished work; `false`: only when you ask (`r`). |
| `timeout` | `300` | Seconds one reviewer may run. |
| `concurrency` | `1` | Reviews running at once. |

The review is Claude Code's `/code-review`, run read-only in the agent's
worktree, and it uses your Claude account. The model and the number of
reviewers come from the [rules](../reference/rules.md).

## claude

| Key | Default | Meaning |
| --- | --- | --- |
| `command` | `"claude"` | The Claude Code program volee runs itself: the review and the resume of a stopped session. Set it when `claude` is not on the daemon's `PATH`. |

## notifications

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `true` | A system notification (`osascript` on macOS, `notify-send` elsewhere) when an agent starts waiting for you and no volee interface is open. |

## diff and editors

```lua
return {
  diff = "delta",  -- "delta", "lazygit", "nvim", or a command line
  editors = {
    { name = "nvim", where = "pane", open = "nvim +{line} {file}", open_dir = "nvim {dir}" },
    { name = "vscode", where = "app", open = "code -g {file}:{line}", open_dir = "code {dir}" },
  },
}
```

`delta` falls back to `less` when it is not installed; `nvim` needs
`diffview.nvim`; `lazygit` shows uncommitted changes only. A command line of
your own receives `{base}`, `{branch}` and `{dir}`.

An editor with `where = "pane"` is a terminal program, `"app"` opens its own
window; `e` uses `open` on a file, `E` uses `open_dir` on a worktree. Commands
are split into words before the placeholders are filled: no shell reads a path
or a branch name. Without `editors`, those of your personal `rules.lua` are
used, then `nvim`. A repository's rules file cannot define editors.

## view

| Key | Default | Meaning |
| --- | --- | --- |
| `view.back` | `"ctrl+q"` | The key that leaves the [live view](interface.md#the-live-view); every other key goes to the agent. `"ctrl+<key>"`, `"alt+<key>"` or `"f1"` to `"f12"`. |

```lua
return { view = { back = "f12" } }
```

## animations and theme

| Key | Default | Meaning |
| --- | --- | --- |
| `animations` | `true` | Cards that unfold, messages that travel, a border that pulses for you, a spinner on a working agent. They run only while something moves. `false`: a still screen. |
| `theme` | unset | A name from `volee theme ls`. It wins over the theme chosen with `T`, which is kept in `tui.json`. Unset and unchosen, the interface [follows the terminal](../reference/themes.md). |

## agents

| Key | Default | Meaning |
| --- | --- | --- |
| `agents.poll_interval` | `5` | Seconds between two listings of Claude Code's sessions, at least 1. A hook event asks for a new listing anyway. |

## tui.json

```json
{ "theme": "nord", "background": "terminal" }
```

`background` is `"terminal"` (keep your terminal's) or `"theme"` (paint the
theme's own). volee writes this file and keeps what else it holds.

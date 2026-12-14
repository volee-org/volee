-- volee configuration (Lua). Every setting is optional.
-- The file returns a table and runs in the same sandbox as the rules.
-- Docs: https://volee-org.github.io/volee/guide/configuration.html
-- Decisions about a change (risk, layers, merge, how long a question is
-- held) are not here: they live in rules.lua next to this file.

return {
  agents = {
    -- How often the daemon lists Claude Code's sessions
    -- (`claude agents --json`), in seconds.
    -- poll_interval = 5,
  },

  -- One entry per repository. The key is the name used on the command line.
  -- repos = {
  --   billing = {
  --     path = "~/code/billing",
  --     base = "develop",      -- the repository's default branch when unset
  --     merge = "squash",      -- "merge", "squash" or "rebase"
  --   },
  -- },

  messages = {
    -- summaries = true,
    -- summary_model = "haiku",
  },

  git = {
    -- Which repositories the daemon fetches in the background:
    -- "launched" (default), "all" or "never".
    -- fetch = "launched",
  },

  review = {
    -- The AI pre-review of finished work (Claude Code's /code-review).
    -- The model and the number of reviewers come from rules.lua.
    -- enabled = true,
    -- auto = true,
    -- timeout = 300,
    -- concurrency = 1,
    -- command = "claude",
  },

  notifications = {
    -- A system notification when an agent waits for a permission or an
    -- answer and no terminal interface is open.
    -- enabled = true,
  },
  -- The live view of an agent (Enter in the terminal interface).
  -- view = {
  --   back = "ctrl+space",   -- the key that leaves it: ctrl+<key>, alt+<key>
  --                          -- or f1 to f12
  -- },

  -- The diff tool of the terminal interface: "delta" (default), "lazygit",
  -- "nvim" (needs diffview.nvim) or your own command line with {base},
  -- {branch} and {dir}.
  -- diff = "delta",

  -- Animations of the terminal interface (cards that unfold, messages that
  -- travel, a border that pulses for you, a working agent that spins). They
  -- run only while something moves. false = a still screen, no frame clock.
  -- animations = true,

  -- Your editors, the first one first. `open` takes a file at a line,
  -- `open_dir` a whole worktree; `where` is "pane" or "app". Without this
  -- list, the editors of your rules.lua are used, then nvim.
  -- editors = {
  --   { name = "nvim", where = "pane", open = "nvim +{line} {file}", open_dir = "nvim {dir}" },
  --   { name = "vscode", where = "app", open = "code -g {file}:{line}", open_dir = "code {dir}" },
  -- },

  -- What `d` opens on a change: "delta" (default), "lazygit" (uncommitted
  -- changes only), "nvim" (Diffview) or a command line with {base},
  -- {branch} and {dir}.
  -- diff = "nvim",

  -- Your editors for `e` (the file) and `E` (the worktree), the first one
  -- first. `where` is "pane" (a terminal program) or "app" (its own window).
  -- editors = {
  --   { name = "nvim", where = "pane", open = "nvim +{line} {file}", open_dir = "nvim {dir}" },
  --   { name = "WebStorm", where = "app", open = "open -a WebStorm {file}", open_dir = "open -a WebStorm {dir}" },
  -- },

  notifications = {
    -- A system notification when an agent waits for a permission or an
    -- answer and no volee interface is open.
    -- enabled = false,
  },

  hooks = {
    -- The port on 127.0.0.1 where the daemon receives Claude Code's hooks.
    -- `volee doctor` writes it into the hook settings: run it again after a
    -- change.
    -- port = 47835,

    -- Seconds a permission request waits for your decision in volee.
    -- permission_timeout = 3600,
  },
}

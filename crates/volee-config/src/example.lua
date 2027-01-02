-- volee configuration (Lua). Every setting is optional.
-- The file returns a table and runs in the same sandbox as the rules.
-- Docs: https://volee-org.github.io/volee/guide/configuration.html
-- What `,` changes in the interface (`volee config ls`) can be set here too:
-- what you then choose there wins over this file, which volee never writes.
-- Decisions about a change (risk, merge, how long a question is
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
  --     base = "develop",      -- pins the base; unset, volee finds it from git (ADR 0018)
  --     merge = "squash",      -- "merge", "squash" or "rebase"
  --     versions = false,      -- its work is not sorted by version, whatever its tags
  --   },
  -- },

  review = {
    -- The AI pre-review of finished work (a session of Claude Code that only reads).
    -- The model and the number of reviewers come from rules.lua.
    -- enabled = true,
    -- As soon as an agent has finished: it uses your quota. The settings change it too.
    -- auto = false,
    -- An explanation of the change, written by the same session: "on_a_key" (only
    -- when you ask), "several_parts" (ahead of time when the work touches several
    -- parts) or "always". Ahead of time uses your quota.
    -- explain = "on_a_key",
    -- timeout = 300,
    -- concurrency = 1,
  },

  descriptions = {
    -- A line on each agent saying what it is for, written by a small model
    -- from its task (it uses a little of your quota: one call per agent, then
    -- one more when its task really changes).
    -- enabled = true,
    -- model = true,          -- false: the first sentence of the task, no call
    -- language = "french",   -- unset: Claude Code's `language`, else the
    --                        -- language of your messages, else the system's
    -- model_name = "haiku",
    -- timeout = 90,
  },

  claude = {
    -- The Claude Code program volee runs itself (the review, the resume of a
    -- stopped session). Set it when `claude` is not on the daemon's PATH.
    -- command = "claude",
    -- The models volee chooses between when a launch names none: for hard work
    -- (unset: "fable" when you started with this choice, else the one of `best`),
    -- for code and any doubt, for what only reads, lists or checks, and for
    -- preparing and tidying.
    -- hard = "fable",
    -- best = "opus",
    -- reads = "sonnet",
    -- light = "haiku",
  },

  notifications = {
    -- A system notification when an agent waits for a permission or an
    -- answer and no terminal interface is open.
    -- enabled = true,
  },

  sound = {
    -- A sound when an agent has a question for you, played by the daemon even
    -- when no interface is open. `space u n` in the interface or `volee sound`
    -- choose and try it, over what is set here too.
    -- enabled = true,        -- false = never a sound
    -- volume = 70,           -- 0 to 100
    -- name = "Glass",        -- a system sound (`volee sound ls`) or a file;
    --                        -- the default of each kind when left out
    -- question   = { enabled = true },
    -- permission = { enabled = false, name = "Ping" },
    -- opinion    = { enabled = false, name = "Purr" },
    -- finished   = { enabled = false, name = "Hero" },
    -- player = "afplay",     -- instead of the system's; it gets the file and
    --                        -- the volume (0 to 100) as its last arguments.
    --                        -- "none" plays nothing.
  },

  -- What volee does of good practice by itself. You are asked once, and you
  -- change it in the settings (`,`): a line here holds unless you choose over
  -- it there. One word for everything, or a table with its scopes; the
  -- narrowest wins, and a practice set apart by its name wins over a scope.
  -- practice = {
  --   position = "propose",  -- "look_after": volee does it and tells you;
  --                          -- "propose": it advises, one key does it;
  --                          -- "never": nothing done, nothing said
  --   apart = { quiet_reports = "never" },
  --   projects = { ["my-app"] = { position = "propose", apart = { auto_merge = "look_after" } } },
  --   missions = { ["fix-login"] = "never" },
  -- },

  reports = {
    -- When a worker or a coordinator finishes, fails or asks, the agent
    -- above it (its coordinator, or its lead) gets a short report: at its
    -- next turn, or at once when it rests (woken on its socket, or resumed
    -- when its session stopped; at most once a minute).
    -- enabled = true,
    -- wake = true,         -- false: the report waits for its next turn
  },

  prepare = {
    -- What prepares each new worktree before its agent (`bun install`, ...)
    -- is not here: you agree to it project by project, in volee or with
    -- `volee prepare`.
    -- minutes = 15,        -- the commands of one worktree are stopped after
  },

  disk = {
    -- Worktrees says it when less than this many GB are free. 0 = never.
    -- warn_below = 20,
  },

  share = {
    -- Only where the practice "share the machine" holds something (settings,
    -- good practice). volee counts the whole test runs its hooks hear: at least
    -- that many run. It delays no command: only the next action of a mission.
    -- at_once = 2,         -- from how many runs a next action waits; 0 = never
    -- first = "nobody",    -- "nobody": all go on together when a run ends;
                            -- "by_hand": you say who, with U;
                            -- "nearest": the mission with the fewest actions left
  },

  limit = {
    -- The limit of your subscription, which Claude Code says to a status line only. volee
    -- gives one to the agents it starts, which runs yours and prints what it prints. It
    -- writes in no file of yours. false: none, and the limit is "unknown".
    -- read = true,
    -- near = 80,           -- percent, of the 5 hours or of the week
  },

  lead = {
    -- true: the lead above an agent may answer, in your place, a question
    -- that agent asks you with its question tool, at any depth. Its yes then
    -- counts as yours, to publish or to install included. You can still
    -- answer first, and the Journal says who did. Tool permissions stay
    -- yours. Read at once; the agents already running keep the instructions
    -- they were started with.
    -- answers = false,
  },

  -- The live view of an agent (Enter in the terminal interface).
  -- view = {
  --   back = "ctrl+q",       -- the key that goes from INSERT to NORMAL, then
  --                          -- closes it: ctrl+<key> or alt+<key>
  --   requests = "alt+n",    -- also opens what waits for you elsewhere, in
  --                          -- INSERT too; taken only while the red badge
  --                          -- shows. Unset: `n`, in NORMAL
  -- },

  -- The mouse: a drag selects and copies, ctrl+click opens a web address.
  -- mouse = {
  --   copy = "wl-copy",      -- gets the text on its standard input; unset,
  --                          -- the system's clipboard program, or over SSH
  --                          -- "terminal": your terminal copies (OSC 52)
  --   open = "firefox",      -- gets the address as its last argument
  -- },

  -- Animations of the terminal interface (cards that unfold, messages that
  -- travel, a border that pulses for you, a working agent that spins). They
  -- run only while something moves. false = a still screen, no frame clock.
  -- animations = true,

  -- After how many minutes without a key or the mouse the birds show by
  -- themselves: 1, 5, 10, 30 or "never". `space u b` in the interface changes it
  -- too.
  -- birds_after = 5,

  -- The theme of the terminal interface (see `volee theme ls`). `space u t`
  -- in the interface changes it too.
  -- theme = "auto",

  -- What `d` opens on a change: "delta" (default), "lazygit" (uncommitted
  -- changes only), "nvim" (Diffview, needs diffview.nvim) or your own command
  -- line with {base}, {branch} and {dir}.
  -- diff = "delta",

  -- Your editors for `e` (the file) and `E` (the worktree), the first one
  -- first. `open` takes a file at a line, `open_dir` a whole worktree;
  -- `where` is "pane" (a terminal program) or "app" (its own window). Without
  -- this list, the editors of your rules.lua are used, then nvim.
  -- editors = {
  --   { name = "nvim", where = "pane", open = "nvim +{line} {file}", open_dir = "nvim {dir}" },
  --   { name = "WebStorm", where = "app", open = "open -a WebStorm {file}", open_dir = "open -a WebStorm {dir}" },
  -- },

  hooks = {
    -- The port on 127.0.0.1 where the daemon receives Claude Code's hooks.
    -- Unset, volee takes 47835 or, when it is taken, a free port, and
    -- remembers it (`volee doctor` says which). `volee doctor` writes it into
    -- the hook settings: run it again after a change.
    -- port = 47835,

    -- Seconds a permission request waits for your decision in volee.
    -- permission_timeout = 3600,
  },
}

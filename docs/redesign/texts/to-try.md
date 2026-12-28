# To try before publishing the texts

The texts come from reading the code (facts.md). What follows is written in them,
or left out of them, and nobody has tried it yet. A clean account, on macOS and on
Linux.

## Written in the texts: must be true on the day

| Where | What to do | What the text promises |
| --- | --- | --- |
| First steps, install | Run the installer, with and without `~/.local/bin` on the `PATH`; list the files before and after | One program, a line in the shell files only when it is needed; the final sentence `Type volee to start` |
| First steps, install; Safe | The same with no `sha256sum` | It skips the check and says so |
| First steps, install | `... \| less` | The script can be read, nothing runs |
| First steps, look around | `volee demo` with no network and no Claude Code | It works, `q` leaves, no file is written |
| First steps, open volee | `setup --dry-run`, `setup`, `status` | Nothing written, then only volee's lines, then `claude: found, current` |
| First steps, first request; Agents | A session with `--permission-mode default`, then one in `auto` | A request appears in volee; none does |
| Agents | `←` at the empty prompt of a session in a plain terminal, then `↵` in volee | It opens in volee |
| Agents | The MCP extract, in an AI volee does not list | Its question appears in volee, and it reads the answer |
| First steps, open volee | `setup --project .`, then `remove --project .`, in a project | Only that project's `.claude/settings.local.json` changes |
| Safe, what it writes | `ls -la` on the state folder | Only the user can open it |
| Safe, secrets | A project with a `.worktreeinclude`, a `.env.local`, a key; launch an agent | The first is copied without a question, the key is refused |
| Safe, never forces | A clean worktree of a merged work with an ignored `out/` holding a file of your own, with nothing beside it; then `target/` beside a `Cargo.toml` | The first keeps the worktree and is named; the second goes with it |
| Safe, never kills | Another effort for a resting agent that left a server running; then the same from its lead | The server is named before the yes; the agent comes back on its conversation |
| Safe, what leaves | A new account that skips the first screens, then a finished work | The review starts by itself: the page says so |
| Safe, details | `volee feedback` with the address `https://example.org@example.net` | It is refused |
| Home, step 1; First steps; Answer an agent | An agent started from volee asks for a permission: `↵`, `i`, allow it there. Again, and refuse it there | Its request leaves Messages in both cases. Read in the code, never tried; after a refusal it may leave only at the next event of the agent |
| Code hosts; Home | A project whose `origin` is on GitLab: `m`, `y`; then merge there, once with a merge commit and once with a squash, `git fetch`, `W` | volee refuses and changes nothing; after the fetch, both copies can go |
| Code hosts | GitHub Enterprise, with `gh` signed in there: `m`, `y` | The pull request is merged |
| Safe, never types | Open an agent, press keys without choosing to write | Nothing reaches the agent |
| Safe, what leaves | `lsof -nP -iTCP -sTCP:LISTEN \| grep volee`, both systems | `127.0.0.1` only (on Linux, `lsof` may have to be installed) |
| Safe, cost | The three lines in `config.lua`, then an agent that finishes | No call to a model by volee itself |
| Safe, who can say yes; How it works | `volee daemon stop` while an agent waits, then while one works | The request stays in the terminal; the agent goes on |
| Safe, remove | Every command, in order, then list the files | Only what the page says is left; a new terminal opens with no error |

## Left out of the texts: not known

| Question | Why it matters |
| --- | --- |
| What does Claude Code show when volee's program was deleted before its lines in the settings? | The page only says "in this order". If the effect is unpleasant, it should say so |
| What is the oldest git that works? | "Written for 2.40" is all the code says |
| How many calls does an ordinary day make for descriptions and reviews? | No figure is given |

First steps does not say how long it takes: time it with someone
who has never seen volee.

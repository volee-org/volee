# To try before publishing the texts

The texts come from reading the code (facts.md). What follows is written in them,
or left out of them, and nobody has tried it yet. A clean account, on macOS and on
Linux.

## Written in the texts: must be true on the day

| Where | What to do | What the text promises |
| --- | --- | --- |
| First steps, 2 | Run the installer, with and without `~/.local/bin` on the `PATH`; list the files before and after | The five steps, in that order; the final sentence `Type volee to start` |
| First steps, 2 | The same with no `sha256sum` | It skips the check and says so |
| First steps, 2 | `... \| less` | The script can be read, nothing runs |
| First steps, 3 | `volee demo` with no network and no Claude Code | It works, `q` leaves, no file is written |
| First steps, 4 | `setup --dry-run`, `setup`, `status` | Nothing written, then only volee's lines, then `claude: found, current` |
| First steps, 5; Agents | A session with `--permission-mode default`, then one in `auto` | A request appears in volee; none does |
| Agents | `←` at the empty prompt of a session in a plain terminal, then `↵` in volee | It opens in volee |
| Agents | The MCP extract, in an AI volee does not list | Its question appears in volee, and it reads the answer |
| First steps, 4 | `setup --project .`, then `remove --project .`, in a project | Only that project's `.claude/settings.local.json` changes |
| Safe, what it writes | `ls -la` on the state folder | Only the user can open it |
| Safe, secrets | A project with a `.worktreeinclude`, a `.env.local`, a key; launch an agent | The first is copied without a question, the key is refused |
| Safe, never forces | A clean worktree of a merged work with an ignored `out/` holding a file of your own | It goes with the worktree today: the page says so |
| Safe, never types | Open an agent, press keys without choosing to write | Nothing reaches the agent |
| Safe, what leaves | `lsof -nP -iTCP -sTCP:LISTEN \| grep volee`, both systems | `127.0.0.1` only (on Linux, `lsof` may have to be installed) |
| Safe, cost | Both lines in `config.lua`, then an agent that finishes | No call to a model by volee itself |
| Safe, who can say yes; How it works | `volee daemon stop` while an agent waits, then while one works | The request stays in the terminal; the agent goes on |
| Safe, remove | Every command, in order, then list the files | Only what the page says is left; a new terminal opens with no error |

## Left out of the texts: not known

| Question | Why it matters |
| --- | --- |
| What does Claude Code show when volee's program was deleted before its lines in the settings? | The page only says "in this order". If the effect is unpleasant, it should say so |
| What is the oldest git that works? | "Written for 2.40" is all the code says |
| How many calls does an ordinary day make for descriptions and reviews? | No figure is given |

The first half of First steps does not say how long it takes: time it with someone
who has never seen volee.

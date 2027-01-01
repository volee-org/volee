# Git

volee reads repositories through the `Git` trait of the `volee-git` crate
([ADR 0005](../adr/0005-git-through-the-cli.md)). Its implementation runs your own
`git` executable, so volee sees what you see, your configuration included.
Code that depends on git is tested against a fake implementation of the
trait; the implementation itself is tested against real temporary
repositories, also under a deliberately hostile git configuration.

## How volee runs git

- Every command runs as `git -C <dir> --no-optional-locks ...` with standard
  input closed. Queries never change a repository, and never refresh the
  index of a worktree an agent is working in.
- git never waits for you, and nothing it starts can read your keystrokes.
  Terminal prompts are disabled (`GIT_TERMINAL_PROMPT=0`,
  `GCM_INTERACTIVE=never`, `SSH_ASKPASS_REQUIRE=never`), ssh runs in batch
  mode for fetches and checkouts unless you chose your own ssh command
  (`GIT_SSH_COMMAND`, `GIT_SSH` or `core.sshCommand`), and each git runs in a
  process group of its own. A fetch that needs credentials fails instead of
  hanging: use a credential helper or an SSH agent.
- Messages are read in English (`LC_ALL=C`) and only machine-readable formats
  are parsed. Your configuration cannot change what volee reads: untracked
  files are always looked for, submodule changes always count, and diffs are
  produced without colors, external diff programs, relative paths or custom
  prefixes.
- Queries time out after 30 seconds, commands that write after 10 minutes. A
  command that times out is stopped with
  everything it started: SIGTERM first, so git can remove its lock files and
  half-made worktrees, then SIGKILL two seconds later. At most four commands
  run at the same time.
- The daemon never fetches: what you fetched is what it sees.
  `volee launch worker` runs `git fetch origin` before the worker starts, so
  that it branches from a recent base.

## The base branch

Which branch that is follows one rule for the whole of volee
([the rule](../content/docs/reference/settings.md#the-base-branch),
[ADR 0018](../adr/0018-base-of-a-branch.md)).

Delivery evidence compares an agent's branch with its base branch (`main`,
`develop`...). volee uses `origin/<base>` when that remote-tracking branch
exists, because agents branch from it and pull requests merge into it, and the
local branch otherwise.

## Delivery evidence

[ADR 0006](../adr/0006-delivery-evidence.md) lets volee remove a
worktree only on evidence. The evidence describes the agent's branch, not
wherever its worktree happens to point: when `HEAD` is detached or another
branch is checked out, volee says so and still reports on the branch. Here is
how each fact is computed:

| Fact | How |
| --- | --- |
| Commits | Commits on the branch that the base branch does not have. Commits the agent pulled from the base branch do not count. |
| Uncommitted changes | Any change to a tracked file, or any untracked file that is not ignored, in the worktree. |
| Diff size | What the branch changes against its merge base with the base branch. When the branch is checked out, uncommitted changes to tracked files count too. |
| Push state | Commits missing from the branch's upstream, or from `origin/<branch>` when the branch was pushed without `-u`. An upstream that is a local branch does not count. Neither: not pushed. |
| Merged | A tip of the branch once seen with commits of its own is now in the base branch. |

Proving a merge needs memory. A branch whose commits were merged has no commit
left that its base branch lacks, exactly like a branch that never had any. So
the evidence records the last tip seen with commits of its own
(`unmerged_tip`), and the next check, given that memory, reports the work as
merged once that commit is part of the base branch. The daemon keeps that
memory in its database. Some consequences are worth knowing:

- A branch never seen with commits of its own is never "merged", even though
  its tip is in the base branch: fast-forwarding an empty branch to a newer
  base proves nothing.
- New commits after a merge are new work: the branch is not merged again
  until they are.
- A branch that was merged and then deleted still counts as merged.
- A squash-merged branch is never in its base's history: its evidence is the
  merged pull request, which comes from the forge. For removing a worktree
  there is a second proof that needs no forge: the branch does change
  something, and merging it into the base would change nothing (`git
  merge-tree --write-tree` gives the base's own tree; it needs git 2.38). A
  merge that conflicts, or a branch with nothing but empty commits, proves
  nothing.

## When the daemon reads git

- **The agents view** reads git for every session whose directory is in a
  repository, with one cheap `git status` per reading and a full reading only
  when something changed (see [the daemon](daemon.md#agents)): repository,
  worktree, branch, base, commits ahead and behind, uncommitted changes,
  merged or not, diff summary.
- **The work screen** reads the diff when you open it, and again after you
  opened an editor.
- **Merge and worktree removal** read the delivery evidence just before and
  just after they act.
- git and the forge never run under the daemon's state lock or on a request
  path that waits for them: they run on background threads, at most four git
  commands at a time. A failure is logged and the next trigger tries again.

## Pull requests

With the [GitHub CLI](https://cli.github.com) installed and signed in, the
daemon looks up the pull request of each agent's branch, in the repository's
directory so `gh` finds the GitHub repository from its remotes, and maps its
state (draft, open, merged, closed) and its checks (passing, pending,
failing, none, not read, not known yet: see
[ADR 0013](../adr/0013-merge-and-fix-requests.md)). A branch is looked up at most once a minute, and again right after
its agent stopped. When `gh` is missing or signed out, pull requests stay
unknown and `volee daemon status` says why. volee never sees a token: `gh`
uses your own sign-in.

A branch name alone does not identify a pull request: the name may have been
used before (an old pull request, merged long ago), and forks may have
branches of the same name. `gh pr list --head <branch> --state all` returns
the ten most recent pull requests with that name, and volee keeps the most
recent one that is really the branch's:

- its head repository is the one `origin` points to (`owner/name`, read from
  `git remote get-url origin`); when `origin` is not a repository on a forge,
  no pull request is the branch's;
- its head commit is the tip of the agent's branch, exactly. A pull request
  whose head is a later commit (someone pushed to it from elsewhere) counts
  once the agent's branch has that commit too.

The pull request records its head commit, and counts as delivery evidence
only while the branch is still at that commit: commits made after it are not
part of it, until the next look-up finds them in it.

## Merging

A merge is the one place volee changes a repository
([ADR 0013](../adr/0013-merge-and-fix-requests.md)).
A repository whose `origin` is on a forge gets its pull request merged through
`gh` (a draft is marked ready; the method is the repository's `merge` setting,
else the first one the forge allows). On a host `gh` does not work with, the merge is refused
([code hosts](../content/docs/reference/code-hosts.md)). Any other repository gets a merge commit of
the branch into its base in the main checkout, which must have the base checked
out and be clean. Nothing is forced and no branch is deleted. A local merge is
verified (the tip is part of the base), a forge merge is verified by asking the
forge again, and a merge that cannot be shown is reported as failed.

## Listing the worktrees

The view shows the worktrees as soon as git names them, then completes each row
([ADR 0049](../adr/0049-worktrees-show-before-they-are-read.md)). It asks the
forge once for each repository (`gh pr list --state all --limit 500`), and for
one branch only when that list does not go back far enough. What it shows is
never the proof of a removal: the worktree is read again first.

## Removing a worktree

Removing a worktree is asked for in the
[Worktrees view](../content/docs/reference/keys.md#worktrees), and volee never forces it. It refuses to remove the main checkout, a locked
worktree, a worktree with uncommitted changes or untracked files, and a detached
`HEAD` that no local branch contains, since those commits could be lost with the
worktree: what `origin` had at the last fetch may be gone from there. The daemon refuses too when a program
runs in it, or when it cannot tell. Ignored files are deleted with it, so
one that holds some a build does not make again
([ADR 0028](../adr/0028-closing-a-mission-tidies.md#what-a-build-makes-again)) is kept too. The branch is always kept here. Closing a mission also deletes the local branch
volee made for a worker, once its work is proven in the base, and the Journal keeps the command that
brings it back ([ADR 0035](../adr/0035-closing-deletes-proven-branches.md)).

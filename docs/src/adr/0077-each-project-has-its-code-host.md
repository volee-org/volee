# 0077. volee knows where each project is hosted, and says what it cannot read there

- Status: Proposed. Would amend [0013](0013-merge-and-fix-requests.md) (who merges when
  no client can), and "the daemon never fetches" of [git and the forge](../architecture/git.md)
- Date: 2026-12-28

## Context

The person asked for this: volee must find where the remote repository is hosted. If it is
GitHub, it is GitHub; if it is anything else, volee must understand it and act accordingly.

Today volee knows one code host. Read in the code at 0.30.0:

- One client, `GhCli`, serves every repository (`cmd/daemon.rs`).
- `RepoSlug::from_remote_url` drops the host and keeps the last two names of the address of
  `origin`. `group/team/app` on GitLab becomes `team/app`.
- An address that ends with an owner and a project is "on a code host", whichever it is. No
  `origin`, a folder, or `git@host:project.git` is "only on this machine", and is merged
  there. A small git server falls on one side or the other by the shape of its path.
- For a project hosted elsewhere, the merge window announces "a merge commit on this machine",
  then `y` refuses with the words of `gh`, which advise `gh auth login`. That cannot help.
- `gh` chooses among the remotes itself. With `origin` on another host and a second remote on
  GitHub that has the same owner and project names, a request of the second could be taken
  for one of the first.
- `gh auth status` fails as soon as one account on any host does. volee then says that `gh` is
  signed out for all of them.
- The daemon never fetches. A merge made on the site is seen only once somebody did.
- The state of the checks is read and shown nowhere. It only refuses a lead's merge.

But for that second remote, nothing false is called merged. What is wrong is what volee says,
and that it stops being useful.

## Decision

### 1. The case of a project

Every screen, message and page uses these three names:

| Case | When | The base branch lives |
| --- | --- | --- |
| **On GitHub**, on GitLab... | The host is known | There |
| **Hosted elsewhere** | There is a remote, and nobody said yet what it is | There |
| **Only on your machine** | No `origin`, a folder, or a git server without pages, once the person said so | Here |

**The address.** `git remote get-url origin`, and `--push` for where the branch goes. Git
applies `insteadOf` and `pushInsteadOf` itself
([git-remote](https://git-scm.com/docs/git-remote)). It becomes a host, a port and a whole
path, subgroups included (GitLab nests them
[up to 20 levels](https://docs.gitlab.com/user/group/subgroups/)).

- **A name or a password in it is dropped while it is read.** The type has no field for them, so
  no screen, log, Journal or database can have them. What git writes in an error goes through
  the same filter.
- **An SSH alias** (`git@work:team/app.git`) is resolved by `ssh -G`, which
  [prints the configuration and exits](https://man.openbsd.org/ssh.1): only its `hostname` line is
  read, in the background, within two seconds. It may run a `Match exec` of the person, as each
  fetch does. An alias that stays unresolved is an unknown host.

**Who the host is.** The first of these that answers:

1. `forge` of the repository in `config.lua`;
2. what the person answered for this project and this host;
3. a public name, compared whole: `github.com`, `ssh.github.com`
   ([port 443](https://docs.github.com/en/authentication/troubleshooting-ssh/using-ssh-over-the-https-port)),
   `*.ghe.com`, `gitlab.com`, `bitbucket.org`, `codeberg.org` (Forgejo), `gitea.com`,
   `dev.azure.com`, `ssh.dev.azure.com` and `*.visualstudio.com`
   ([Azure](https://learn.microsoft.com/en-us/azure/devops/repos/git/use-ssh-keys-to-authenticate));
4. a host one of the person's tools is already signed in to: `gh`, `glab`, `gt`;
5. nobody: the project is "hosted elsewhere", and volee asks once.

A name that only looks like something (`gitlab.example.org`) or a shape (`/_git/`) puts that
answer first in the question. It decides nothing.

**No token goes to a host by our doing.** volee reads no token. Asking a tool about an unknown host
is not harmless: `gh` sends `GH_ENTERPRISE_TOKEN` to any host that is not one of GitHub's own
([environment](https://cli.github.com/manual/gh_help_environment)). So answer 4 is looked for outside any
repository, with the token variables removed. Whoever signs in only by a variable is asked. How
`glab` and `gt` tell a program which hosts they know is not documented: it is tried in step 1a, and a tool
that does not tell answers nothing. No tool
runs in a repository before its host is known, and volee never probes a server to see what
answers.

**The question** is asked by the person's first act that depends on it, never by a window
that opens on its own, and never of an agent. Until then `doctor` and the settings of the
project say that it is not known. "Not now" is kept too. The answer is a setting that decides
([0066](0066-settings-volee-writes.md)): the person changes it, by hand or by a command, and no
agent does. It holds for one project and its host. For the next project of the same host it is
proposed, and the person confirms it: it never applies by itself.

**Special cases:**

- *Several remotes.* `origin` decides, as today. The other remotes of the same host are only
  searched for a request that has exactly our branch and commit. A remote on another host is a mirror:
  nothing is read from it. GitHub keeps the choice made with
  [`gh repo set-default`](https://cli.github.com/manual/gh_repo_set-default).
- *A fork.* The branch is looked for where it is pushed (`pushRemote`, `remote.pushDefault`, else
  `origin`), the request where it goes. Both must match, as today.
- *A project that changes host.* What is known is kept by address, so a new address is judged
  again. The cache of requests gets the host in its key: `#12` of the old host never answers for the
  new one. Proofs already kept say what git shows, and stay.

### 2. What volee can do there

A client says which of four things it can do, for this host, now: **read** the state of a request,
read its **checks**, **merge** it, **open** its page. Screens ask for the capability, never for the
name of a host. Every call names the host and the project (`--repo`), so that no tool chooses.

A client may read only what its tool prints for programs. It may **merge** only when the host itself
refuses another commit than the one that was read, as [0013](0013-merge-and-fix-requests.md) asks.
Without that, a commit pushed between the reading and the yes would go in unread.

| Host | Tool | Read | Checks | Merge | Open |
| --- | --- | --- | --- | --- | --- |
| GitHub | [`gh`](https://cli.github.com/manual/gh_pr_list) | yes | yes | yes, [`--match-head-commit`](https://cli.github.com/manual/gh_pr_merge) | [documented address](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/proposing-changes-to-your-work-with-pull-requests/using-query-parameters-to-create-a-pull-request) |
| GitHub Enterprise | `gh`, [Server 2.20 or later](https://cli.github.com/manual/) | by the documentation, not tried | same | same | same |
| GitLab, and one's own | [`glab`](https://docs.gitlab.com/cli/) | yes, [`mr list --output json`](https://docs.gitlab.com/cli/mr/list/) | not verified: which field has the last pipeline | yes, [`--sha`](https://docs.gitlab.com/cli/mr/merge/) | `glab mr create --web`; an address is not documented |
| Gitea | [`gt`](https://gitea.com/gitea/cli) | yes, `--json`; the fields are not verified | not verified | not until a pin is found | address not verified |
| Forgejo, Codeberg | [`fj`](https://codeberg.org/forgejo-contrib/forgejo-cli/wiki/PRs), contributed | no: no output for programs found | no | no | `fj pr create --web` |
| Azure DevOps Services | [`az repos pr`](https://learn.microsoft.com/en-us/cli/azure/repos/pr?view=azure-cli-latest) | yes, JSON | [`policy list`](https://learn.microsoft.com/en-us/cli/azure/repos/pr/policy?view=azure-cli-latest) | no: no pin among its options | `show --open`; an address is not documented |
| Azure DevOps Server | none: `az` [does not support it](https://learn.microsoft.com/en-us/azure/devops/cli/?view=azure-devops) | no | no | no | not verified |
| Bitbucket | none: [Atlassian's](https://developer.atlassian.com/cloud/acli/reference/commands/) does not list it | no | no | no | address not documented |
| Another git server | none | there is none | there are none | a merge commit here | there is none |

- **Gitea changed its tool.** `tea` is [archived since 2026-10-29](https://gitea.com/gitea/tea), replaced
  by `gt`, which needs Gitea 28. volee does not learn `tea`.
- **GitLab merges now, or not at all.** `glab mr merge` waits for the pipeline by default, so
  volee passes `--auto-merge=false`. The [method](https://docs.gitlab.com/user/project/merge_requests/methods/)
  is a setting of the project there: `merge = "squash"` asks for a squash, `"merge"` for the
  project's own way, and `"rebase"` is refused with the reason, since what the pin protects when the
  branch is rewritten first is not said. A fast-forward may leave no commit of its own: the
  proof is then the squash commit, else the head itself, looked for in the base.
- **Checks that were not read are not "no checks".** At 0.30.0 both are `ChecksState::None`, which
  lets a lead merge. 0.30.1 tells them apart, and an automatic merge waits for the checks from then on:
  step 1c builds on it. Not read refuses a lead and an automatic merge, and the person sees "checks not
  read". So does every host whose checks no client reads. Known checks are shown beside the number of the
  request.
- **Nor is a commit just pushed without checks.** The host takes a moment to write the first one down. An
  empty list says "no checks" only once it is still empty a while after the commit arrived there. Until
  then it is "not known yet", and refuses the same.
- A client that is missing, too old or signed out says so, for its host only, with the command of *that*
  tool.

### 3. Without a tool, git alone

volee stays useful. Agents, questions, missions, diffs and reviews do not depend on the host.

**Pushing.** volee does not push, and has never done so. The person does, or an
agent on their yes. The window shows the command, ready to be opened in a pane where it is typed and not run
([0015](0015-launching-and-proposing.md)).

**Merging.** Where the base lives on a host volee cannot merge on, `m` never offers a merge commit
here: the base here would go another way than the one there. It says what is missing
(the branch is not pushed, no tool can merge there) and opens the page to create the request.
When the address of that page is not documented, volee opens the one of the project, until the other
was seen to work. The address is built from the host and the path only. Only a project "only on
your machine" gets the merge commit, as today, and volee then says that nothing was pushed.

**Seeing the merge: volee fetches the base.** Without it, nothing done on a site is ever seen. A new
exception, as narrow as it can be:

- only the base branch of a project with a remote, while a finished work there waits for its
  proof. It writes `origin/<base>` and nothing else: no branch, no file, no tag;
- at once when the person looks for the proof (a key), and before a merge, a tidying or the
  closing of a mission is judged;
- otherwise every five minutes at most for each repository. After three failures in a row it
  waits to be asked, and says why;
- never a prompt, as for every git volee runs. A setting turns the timed one off, for a key that must be
  touched each time.

**What git proves**, in `origin/<base>`:

| The host did | Proven | How |
| --- | --- | --- |
| A merge commit, a fast-forward | yes | the commit is in the history |
| A rebase, a squash of one commit | yes | the same change is there |
| A squash of several | yes, while nobody changed the same lines | merging the work again would add nothing |
| The same, and the same lines changed since | **no** | only the host knows |
| A merge into another branch | not for this base | it is said when that branch is the default one |

A squash is also looked for as soon as the agent rests, not only once its session has ended: the
proof is about one commit, so a new one starts again from nothing.

**What git cannot say**, and volee then does not either: whether a request exists, its number,
who approved it, its checks, whether the base is protected, or that a request was closed
without being merged.

Without a proof, the person reads "no proof that it is in main", with the time of the last fetch.
Never "merged", never "not merged". The worktree and the branch stay. They can
look again, open the page, or set the work aside, which keeps the branch
([0058](0058-work-nobody-proved.md)). There is no "I merged it" that would count as a proof
([0006](0006-delivery-evidence.md)).

### 4. The words

One source in `volee-core`: for a host, its name, its word for a request, the short form and
the sign of its number.

| Host | Word | Short |
| --- | --- | --- |
| GitLab | merge request | MR `!12` |
| Not known, or no pages | none: "your code host", "merge" | |
| All others | pull request | PR `#12` |

The names in the protocol, the database and `config.lua` do not change: `pull_request` stays, and a
host goes with it. No text outside that source names a request, `gh` or GitHub. A test reads the source
files and refuses a new one. The places today:

- **Screens** (`volee-tui`): `draw/panel.rs`, `act/draw.rs` (the merge window), `act/trees.rs`,
  `close.rs`, `messages/effect.rs` (what a command will do: `glab mr merge`, `gt pr merge` and
  `az repos pr update` are to be known there as `gh pr merge` is), `setup/view.rs`, `demo/scene.rs`.
- **Messages, reports, Journal** (`volee-daemon`): `actions/merge.rs`, `acts.rs`, `landed.rs`,
  `worktrees.rs`, `agents_view.rs`, `reports.rs`; `volee-core/delivery.rs`.
- **What agents are told** (`volee-tui/launch/mod.rs`): the lead is told not to work around a refusal
  with `gh`. It becomes any tool of the host. A worker and a coordinator are told where the project is
  hosted, its word and its tool, when they are known.
- **What volee reads in their words** (`waits/words.rs`): it has `pr`, `prs` and `mr`; `mrs` is missing.
- **Commands** (`volee-cli`): `agents.rs`, `doctor.rs`, `daemon.rs`. `doctor` lists the tools the
  known projects need, not `gh` for everybody.
- **Guided start** (`volee-setup/machine.rs`, `setup/view.rs`): the tools of the hosts it found.
- **Documentation**: the guide (installation, getting started, tour, decisions, interface, concepts,
  configuration, troubleshooting, cli), `reference/rules.md`, `architecture/git.md`, `overview.md` and
  `daemon.md`, the README, and the page "Code hosts" of the new site. Earlier decisions stay as written.

### 5. The order

| Step | What | Size | Files | Tried for real | Needs |
| --- | --- | --- | --- | --- | --- |
| 1a | The address, the host, the question | medium | `volee-git` `remote.rs`, `cli.rs`, `forge.rs` and a new `hosts.rs`; `volee-config`; `volee-store` (the cache); `volee-daemon` `forge_ready.rs`, `evidence.rs`, `server.rs`, `worktrees.rs`, `landed.rs`; `doctor.rs` | addresses, aliases and `insteadOf` in throwaway repositories; that no token leaves, with a local server that notes what it gets | nothing |
| 1b | The words | medium: many files, small changes | those of part 4 | the screens | nothing |
| 1c | Git alone: the merge window, the page, the fetch, the proof at rest, the checks shown | large | `actions/merge.rs`, `actions/mod.rs`, `acts.rs`, `landed.rs`, `agents_view.rs`, `volee-core/delivery.rs`, `volee-proto`, `act/draw.rs`, `draw/panel.rs` | all of it, with a bare repository in a folder served over SSH or `git://` as the host, each way to merge done by hand | nothing |
| 2 | GitLab | large | new `volee-git/src/gitlab.rs` and its tests, `forge.rs`, `cmd/daemon.rs`, `messages/effect.rs` | read, checks, merge, a pin that refuses, a subgroup, a fork | GitLab on this machine; only if it cannot carry it, an account on gitlab.com |
| 3 | Gitea | medium | new `gitea.rs`; the same others | the same | Gitea 28 on this machine; no account elsewhere |
| 4 | Azure DevOps, read only | medium | new `azure.rs`; the same others | read, policies | an organization there |
| later | Forgejo, Bitbucket | | | | a tool that prints for programs, and pins to merge |

Steps 1a, 1b and 1c are the first version: together they make every host correct. GitLab comes next, since
`glab` can do all four. It is tried first with a GitLab on this machine, if the machine can carry it.
Each later step stands alone, and none starts before somebody needs it. GitHub
Enterprise gets no step: it follows from 1a, and stays "not tried" until somebody with one does.

**An account is asked of the person, only when a step needs it, and never made by an agent.** Tests in CI use recorded outputs,
without the names or tokens of anybody.

## To settle before this is accepted

**The timed fetch**, which the person decides. Proposed: yes, as in part 3, on by default, with a setting.
Without it, a merge made on a site is seen only when the person asks, before an act, or at the next worker.
Until then the finished work stays among what waits for them, and its agent and its worktree with it.

## Consequences

- A project on any host is told the truth: where it is, what volee reads there and what it does not.
- volee uses the network on its own, for one more thing than the requests it reads. It is said in the
  page about what volee sends.
- A squash whose lines changed since stays without a proof on a host with no client. Setting it
  aside is the way out.
- One question is asked for a host nobody knows, where volee was silent, and wrong.
- `ssh` joins the programs the daemon runs, for one read-only call.
- Each client is one more tool whose output can change. It is behind the same trait, and a client
  that fails falls back to git alone.

## Alternatives considered

- **Recognize a host by a word in its name.** `gitlab.example.org` may be anything, and an error
  shows later, as a refusal nobody understands.
- **Ask the server what it is** (`/api/v4/version`, `/api/v1/version`). It calls a machine nobody
  asked volee to call.
- **One client of our own for every API.** volee would keep tokens for each host. The tools
  of the hosts already do, and the person already trusts them.
- **Read the text of `fj`.** It is written for people and changes without notice.
- **Merge here, then push the base.** It passes over the reviews and the protection of the base, and it is
  a right to push.
- **Bitbucket and Forgejo through their API.** volee would keep a token for them. They stay on git alone.
- **One answer for a whole host.** Fewer questions, but a mistake reaches every project there.
- **volee pushes.** It is a right over what others see, and one command away for the person.
- **Merge without a pin, after a last reading.** The time between both is short, and it is exactly when an
  agent may push.
- **Never fetch, as today.** The person merges, comes back, and volee says nothing changed.

## Today, and what changes

| Today, at 0.30.0 | What changes | Step |
| --- | --- | --- |
| Only the shape of the address of `origin` counts, not the host | The host is recognized, or asked once | 1a |
| A subgroup is lost: `group/team/app` is read `team/app` | The whole path is kept | 1a |
| A git server is on a host or on the machine by the shape of its path, and nothing says so | The person says once that it has no pages; the window says "merged here, not pushed" | 1a, 1c |
| `gh` signed out on one host counts for all | Each host has its own answer | 1a |
| Hosted elsewhere: the window announces a merge on this machine, then `y` refuses | It says that volee cannot merge there, and opens the page | 1c |
| The reason comes from `gh` and advises `gh auth login` | The reason is about that host and its tool | 1a, 1b |
| "Pull request", "GitHub" and `gh` are written in place | The word of the host, from one source | 1b |
| A merge made on the site is seen after a `git fetch` by hand, or before a worker | volee fetches the base: when asked, before an act, every five minutes at most | 1c |
| After a squash, the line of the agent changes only once its session has ended | As soon as the agent rests | 1c |
| The same lines changed since a squash: proven on GitHub by the pull request, no proof elsewhere | The same on git alone; proven on GitLab too | 2 |
| The checks are read and shown nowhere | Shown on GitHub, "not read" elsewhere; not read, or not known yet, refuses a lead and an automatic merge | 0.30.1, then 1c |
| The checks of a GitLab project are unknown | Shown | 2 |
| GitHub Enterprise should work, never tried | Its host is named to `gh`. Still not tried | 1a |

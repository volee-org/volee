---
title: Code hosts
description: What volee does with your project wherever it is hosted, and what is left for you to do.
---

Your agents, their questions, your messages and your missions work the same everywhere. Only what
follows depends on the host:

| What you do | On GitHub | On GitLab or another host | Only on your machine |
| --- | --- | --- | --- |
| Read the work | Yes | Yes | Yes |
| Merge from volee | Yes, through `gh` | **No**: you merge it there | Yes |
| State of the checks | Not shown | Not shown | There are none |
| Tidy up | Yes | Yes, after a `git fetch` | Yes |

**How volee tells.** It reads the address of the remote called `origin`, and no other.

| `origin` | For volee, the project is |
| --- | --- |
| `git@host:owner/project.git`, `https://host/owner/project` | On a code host, whichever it is |
| None, a folder, or an address with no owner, such as `git@host:project.git` | Only on your machine |

## On GitHub

### Read the work

Nothing to install. With `gh`, GitHub's own command, volee also shows the number of the pull
request.

**Signed out on one host, `gh` counts as signed out on all.** The list of agents then shows no pull
request, whatever the project. `volee daemon status` says it, on its line *forge*. You can still
merge where `gh` is signed in.

### Merge

volee merges a pull request, and no other way. It needs:

- `gh`, signed in: `gh auth login`.
- An open pull request that holds the commit you read. An agent started from volee does not push
  by itself: ask it to "push your branch and open a pull request".

A draft is marked ready first. volee uses the merge method you [set for this
project](settings.md), or else the first one that GitHub allows there. The main branch on your
machine does not move: `git pull` when you want it.

**Without `gh`**, volee refuses to merge. Merge on the site, then do as for a project [hosted
elsewhere](#on-gitlab-or-another-host).

**GitHub Enterprise.** volee does not look at the name of the host, it asks `gh`. So it is made to
work once `gh` is signed in there: `gh auth login --hostname <your host>`. We have not tried it.

### State of the checks

<!-- re-read with the next release: an automatic merge will wait for the checks of the pull request: refused when a
check fails or cannot be read, done once those that run pass, after two readings a minute apart (the Journal says once
that it waits). Right after a push, volee waits two minutes before it says that a project has no checks. A lead is
held to the same, and a merge you ask for does not change. "It does not wait for the checks" becomes wrong, and the
advice to make them required is read again. Known limit: a check listed for the first time more than a minute after
the others passed is not waited for, unless the host requires it. -->

volee does not show it: look at the pull request before you merge. Your own merge, and an
[automatic one](../guides/read-and-merge.md), do not wait for the checks. What GitHub itself requires still
holds. A [lead](../guides/work-with-a-lead.md) is refused while they fail or still run. When GitHub shows volee no
check, the lead is not refused.

**Before you turn on automatic merging**, make these checks required on GitHub, for the base branch.
Then nothing goes in without them.

### Tidy up

volee asks GitHub if the pull request is merged. It is enough, squashed or not: there is nothing to
fetch.

## On GitLab or another host

GitLab, Bitbucket, Codeberg, a server of your own: volee treats them all the same way.

### Read the work

The same as everywhere. The number of the merge request is not shown.

### Merge

**volee cannot do it.** `m` opens its window, which says *a merge commit on this machine*. Then `y`
refuses, and nothing has changed. The reason it shows comes from `gh` and tells you to sign in.
Signing in changes nothing here: `gh` only knows GitHub.

1. Press `w` and ask the agent: "push your branch". It does not push by itself.
2. Open the merge request, and merge it on your host.
3. In your project, run `git fetch`. volee does it only before it starts a worker there.

volee then reads in git that the work is merged. If your host squashed or rebased the commits, the
line of the agent says so only once its session has ended.

**No page to merge on?** Merge with git in your main folder, then push: there is nothing to fetch.

### State of the checks

volee knows nothing of it. Look on your host.

### Tidy up

After the `git fetch`, `W` lists the copies whose work is in the base branch, and they [can
go](../guides/tidy-up.md). Squashed or rebased commits count too: volee compares the changes, not the commits.

One case stays without a proof: the commits were squashed or rebased, and somebody changed the same lines
since. The copy then stays. Once its mission is closed, `s` puts it away, and the branch is kept.

## Only on your machine

### Read the work

The same as everywhere.

### Merge

`y` makes a merge commit in your main folder. That folder must be on the base branch, with nothing
uncommitted. No pull request is needed.

volee pushes nothing. If your `origin` is a folder or a small server, push when you want.

### State of the checks

There are none. The work of an agent shows [the last tests it ran](../guides/read-and-merge.md).

### Tidy up

At once: the merge is in your main branch.

## Next

[Read and merge its work](../guides/read-and-merge.md). Then [tidy up](../guides/tidy-up.md).

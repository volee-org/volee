---
title: Update and go back
description: How to update volee while your agents work, and how to go back to an older version.
---

## Update

Run the installer again, then start the background part of volee, the daemon, again:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
volee daemon stop && volee daemon start
```

Your agents go on. While the daemon is stopped, an agent that needs you asks in its own terminal.

Then quit each open volee with `q`, and open it again. Until you do, it runs the older version, and
says `STALE` at the top.

Read [What's new](../project/whats-new.md) first: some versions change a key, or how the memory of volee
is kept.

:::note
From volee 0.22.0 or older, `volee daemon stop` answers before the daemon has stopped. Wait a few
seconds before you start it again.
:::

## Before you update, if you may want to go back

Some versions change the database when they first open it. An older volee then refuses to start, and
says that the database is newer than what it supports. So copy volee's memory **before** you update,
with every volee closed. `volee --version` says the version you have: put its number in the names, here
`0.29.0`.

```sh
volee daemon stop
cp -Rp ~/.local/state/volee/daemon ~/volee-state-0.29.0
cp -Rp ~/.config/volee ~/volee-config-0.29.0
```

**Never copy to a name that exists already**: the new copy would go inside the old one, without a word,
and going back would give you the old one.

The versions that change it are 0.22.0, 0.23.0, 0.24.0, 0.26.0, 0.30.0 and 0.32.0. Between two of them nothing
changes: 0.30.0 opens the database of 0.31.0, and 0.32.0 opens the one of 0.33.0 and of 0.34.0. No version before
0.32.0 opens the database of 0.32.0: it says `the database schema is version 19, newer than the version 17 this
volee supports`.

## Going back to an older version

1. Close every volee, then stop the daemon: `volee daemon stop`.
2. If one of the versions above is between the two, put your copies back in place of the two folders. Here, from 0.30.0 to 0.29.0. The first two names must
   not exist yet:

   ```sh
   mv ~/.local/state/volee/daemon ~/volee-state-0.30.0
   mv ~/.config/volee ~/volee-config-0.30.0
   cp -Rp ~/volee-state-0.29.0 ~/.local/state/volee/daemon
   cp -Rp ~/volee-config-0.29.0 ~/.config/volee
   ```

3. Run the installer of the version you want. Its number is in the address:

   ```sh
   curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/download/v0.29.0/volee-cli-installer.sh | sh
   ```

4. Type `volee`.

What volee noted since the copy is lost. Your agents, your projects and your branches are not touched.

An older volee does not know what a newer one added, and says nothing of it:

- **Before 0.34.0**, the explanations of a change and the language of the AI you chose are ignored. They are kept
  in files beside the database. The review session of these versions has a shell:
  [what that means](../start/security.md#from-0190-to-0330-update-if-you-use-the-ai-review).
- **Before 0.33.0**, a [lead](../guides/roles.md) you gave another name is shown with the name of its launch again, and the files you
  marked read and your remarks stay where they are, unread.
- **Before 0.31.0**, a setting you chose in volee over a line of `config.lua` does not count: the line wins. An
  installation made with 0.31.0 or later has the automatic review on again.
- **Before 0.25.0**, avoid going back while missions are open: they may lose their actions.

An older volee also ignores a whole `config.lua` that has a name it does not know, such as `ai`, `practice` or
`share`.

An older volee refuses a `config.lua` with a setting it does not know, and then works with the
defaults. `volee config check` names the line to take out.

:::caution
Do not go back to a version before 0.25.0 while missions are open: they may lose their list of actions.
:::

## Remove volee

[Everything volee wrote](../start/security.md#remove-everything), and how to take it away.

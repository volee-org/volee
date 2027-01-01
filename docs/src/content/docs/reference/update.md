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

<!-- re-read with the next release: the next release does not change the database: its number does not join this list.
-->

The versions that change it are 0.22.0, 0.23.0, 0.24.0, 0.26.0 and 0.30.0.

## Going back to an older version

<!-- re-read with the next release: going back from the next release: still stop the daemon and copy the folder first.
The version before does not know a setting chosen in volee over a line of config.lua, so that choice does not count
there; and an installation made with the next release has the automatic review on again under the version before. -->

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

An older volee refuses a `config.lua` with a setting it does not know, and then works with the
defaults. `volee config check` names the line to take out.

:::caution
Do not go back to a version before 0.25.0 while missions are open: they may lose their list of actions.
:::

## Remove volee

[Everything volee wrote](../start/security.md#remove-everything), and how to take it away.

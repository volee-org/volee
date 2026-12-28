<!-- REPLACED by ../../home-texts/first-steps.en.md: do not publish.
     Page 5 of plan.md. Facts: sections 3, 5, 7, 8. Written up to the moment volee
     opens. Checks to run before publishing: ../to-try.md -->

# First steps

At the end of this page volee is installed, you have seen it with invented
agents, and it knows your Claude Code sessions. Each step can be undone.

## 1. What you need

- macOS, or Linux with glibc 2.35 or later (Ubuntu 22.04, Debian 12).
- Claude Code 2.1.330 or later. To see yours: `claude --version`.
- git. volee is written for 2.40 or later.
- To merge through GitHub: its command, `gh`, signed in. Without it, volee
  merges on your machine.

You need no account, no key, and no tool such as tmux. volee is free and open: [its
code](https://github.com/volee-org/volee), under the MIT or Apache 2.0 license.

## 2. Install

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

Prefer to read it first? Replace `sh` at the end with `less`.

**What the script does**

1. It downloads volee for your system from its GitHub release.
2. It compares the file with the SHA-256 written in the script. On a machine
   without the `sha256sum` command it skips this, and says so.
3. It puts one program, `volee`, in `~/.local/bin` (or in `$XDG_BIN_HOME`, if you
   set it).
4. It writes down what it installed in `~/.config/volee-cli`.
5. If `~/.local/bin` is not on your `PATH`, it adds one line to your shell files.
   To prevent that, put `VOLEE_CLI_NO_MODIFY_PATH=1` before the last `sh`.

It asks for no administrator password, starts nothing, and does not touch Claude
Code. The checksum finds a damaged download. It would not find a forged release:
script and program come from the same place.

**You should see** `Type volee to start`. Then, in a new terminal:

```sh
volee --version
```

If the command is not found, `~/.local/bin` is not on your `PATH` yet.

## 3. Look around, with nothing at stake

```sh
volee demo
```

**You should see** a team of invented agents, some at work, some waiting for you.
Answer them, open them, merge their work: none of it exists. The demo starts no
agent, contacts nobody and costs nothing. `q` leaves.

## 4. Connect Claude Code

For volee to see a request, Claude Code has to tell it. Claude Code has a place
for that in its settings, called hooks. See what would be written, without
writing it:

```sh
volee agents setup --dry-run
```

Then write it:

```sh
volee agents setup
```

volee adds its own lines to `~/.claude/settings.json` and leaves the others as
they are. It makes no backup; to have one, copy the file first:
`cp ~/.claude/settings.json ~/.claude/settings.json.bak`. Sessions already open are
connected at their next turn: there is nothing to restart.

**Not ready to connect your whole account?** Connect one project, from its folder. The
lines then go in that project's `.claude/settings.local.json`:

```sh
volee agents setup --project .
```

**And if volee is not running, or breaks down?** Claude Code works as if volee did not
exist: it asks in its own terminal.

```sh
volee agents status
```

**You should see** a line that starts with `claude: found, current`.

To undo it, at any time: `volee agents remove` (with `--project .` for one project).

## 5. Will Claude Code ask you anything?

It depends on its permission mode. In `auto` mode, which many people use, Claude Code
answers its own permission requests and volee has none to show. To see one arrive, start a
session in a mode that asks:

```sh
claude --permission-mode default
```

## 6. Open volee

```sh
volee
```

> **TO BE WRITTEN WITH 0.30.0.** This version changes the screen. The rest of
> this page will show the first opening, your first agent, and your first
> answer.

## If you stop here

[Remove everything](security.md#remove-everything): a few commands, and what is
left behind is said.

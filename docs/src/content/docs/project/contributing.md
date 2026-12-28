---
title: Contributing
description: The ways to help volee, and where to start.
---

You can help without writing a line of Rust.

| You want to | Go to |
| --- | --- |
| Say that something is wrong, or missing | [A new issue](https://github.com/volee-org/volee/issues/new/choose) |
| Ask, or share an idea | [The discussions](https://github.com/volee-org/volee/discussions) |
| Correct a page of this site | The pages are in [`docs/src/content/docs`](https://github.com/volee-org/volee/tree/main/docs/src/content/docs), in Markdown |
| Change the program | [The guide for contributors](../../../../../CONTRIBUTING.md) |
| Report a security problem | [In private](../../../../../SECURITY.md), never in an issue |

## Say what is wrong

A good report has three lines: what you did, what you expected, what you saw. Add what these say:

```sh
volee --version
volee doctor
```

Read what you paste: `volee doctor` shows paths of your machine.

## Change the program

1. For something large, open an issue first, so that we agree before you spend time on it.
2. Read [how volee is built](../../../architecture/overview.md). It is short.
3. [CONTRIBUTING.md](../../../../../CONTRIBUTING.md) says what to install and what to run before you
   open a pull request.

Changes written with coding agents are welcome. Yours will read
[AGENTS.md](../../../../../AGENTS.md) by itself. You answer for what it wrote.

## Add an adapter

An [adapter](../reference/multiplexers.md) teaches volee one terminal multiplexer.

1. [Open an issue](https://github.com/volee-org/volee/issues/new/choose) with the name of the tool, and how a
   program can ask it for its panes.
2. An adapter answers a short list of questions: is it there, which pane is this agent in, show it, open a
   tab. The list is the `Multiplexer` trait, in
   [`crates/volee-mux/src/lib.rs`](https://github.com/volee-org/volee/blob/main/crates/volee-mux/src/lib.rs).
3. The one for tmux, in
   [`tmux.rs`](https://github.com/volee-org/volee/blob/main/crates/volee-mux/src/tmux.rs) beside it, is a good
   example to follow.

By taking part, you agree to the [Code of Conduct](../../../../../CODE_OF_CONDUCT.md).

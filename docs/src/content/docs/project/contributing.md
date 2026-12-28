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

By taking part, you agree to the [Code of Conduct](../../../../../CODE_OF_CONDUCT.md).

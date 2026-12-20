# Roadmap

What volee does not do yet. Nothing here is promised, and each item needs a
decision before it is built.

- **More multiplexers.** Zellij has no adapter, and the live view works with
  Rex and tmux only.
- **More packages.** Releases carry binaries for macOS and Linux and a shell
  installer; there is no Homebrew formula and no crates.io package.
- **Windows.** Not supported: the daemon and its clients use Unix sockets.
- **Other harnesses.** Agents of other tools can
  [ask you a question](../reference/mcp.md), and `volee link` places their
  sessions; volee does not observe them otherwise.

## Not planned

- Holding the agents' terminals. volee observes: it starts an agent only when
  you ask, and types into one only in the live view, what you type there.
- Merging what nobody decided to merge, in a repository you did not list, or a
  high risk change.

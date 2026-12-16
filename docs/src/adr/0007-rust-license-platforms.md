# 0007. Rust, dual MIT/Apache-2.0, Unix first

- Status: Accepted
- Date: 2026-11-06

## Context

volee is a long-running daemon and an interactive terminal interface, handed
to developers who expect one binary installed in seconds.

## Decision

- **Rust**, edition 2024: ratatui for the interface, tokio for IO, bundled
  SQLite for storage, rmcp for the MCP server. The MSRV is declared in
  `Cargo.toml` and tested in CI.
- **License**: MIT OR Apache-2.0, the usual dual license of the Rust
  ecosystem.
- **Platforms**: macOS and Linux. Windows is out of scope for now (Unix
  sockets); contributions are welcome later.
- **Language**: English for code, documentation and interface.

## Consequences

One binary per platform, prebuilt by CI, installed by a shell installer.
Contributors need a Rust toolchain and nothing else.

## Alternatives considered

- **Go with Bubble Tea.** Quick to write, a fine terminal ecosystem. Rust won
  on control and memory use of the daemon.
- **TypeScript.** Requires a JavaScript runtime on every machine.

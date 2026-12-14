# Probes behind the live view measurements

Throwaway scripts, kept so that the numbers of
[`../live-view-measure.md`](../live-view-measure.md) can be taken again. Python
3.9 or later, standard library only. They are not part of volee.

## Rex

Make a session of your own whose name starts with `rc-test-` (the scripts
refuse any other), with a Claude Code in it, and point the scripts at it:

```sh
rex new rc-test-volee-live -c <a trusted repository> --json -- claude --model haiku
export RS=session:<uuid> RB=block:<uuid>
cd docs/v2/live-view-measure
python3 -u rex_cost.py
```

Close the session when done. Captures are written to `$OUT` (the temporary
directory by default), never here. The prompts some scripts send are answered
by the agent you started, on your account.

| Script | Measures or shows |
| --- | --- |
| `rexws.py` | the control and data connections the others use |
| `rex_look.py` | what `format=vt` and the stream hold |
| `rex_cost.py` | cost of a read |
| `rex_stream.py` | the stream, idle and while answering |
| `rex_latency.py` | key to screen |
| `rex_cpu.py` | CPU of polling loops (about 9 minutes) |
| `rex_keys.py`, `rex_keyevents.py`, `rex_escape.py` | what each key does |
| `rex_edges.py` | wheel, long scrollback, a pane that closes |
| `rex_frame.py` | saves a screen for the emulator bench |

## tmux

Runs on its own server and kills it:

```sh
python3 -u tmux_probe.py <a trusted repository>
python3 -u tmux_shift_enter.py <a trusted repository>
```

## Emulators

`claude-frame.vt` and `claude-frame.txt` are the captured screen (the home
directory renamed). The `ghostty` feature reuses 0.18's `volee-term` and needs
Zig 0.15:

```sh
cp -r docs/v2/live-view-measure/emubench /tmp/emubench
mkdir /tmp/emubench/vt018
git archive main crates/volee-term | tar -x -C /tmp/emubench/vt018
```

Then replace `vt018/crates/volee-term/Cargo.toml` with one that does not
inherit from the workspace (`libghostty-vt = "=0.2.2"`, `ratatui = "0.30"`,
`thiserror = "2"`), and:

```sh
cd /tmp/emubench
cargo run --release --features ghostty -- <repo>/docs/v2/live-view-measure/claude-frame.vt 200 50 <repo>/docs/v2/live-view-measure/claude-frame.txt
```

Without the feature, only `vt100` and `alacritty_terminal` run.

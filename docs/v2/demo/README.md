# Demo GIF of the terminal interface

Records `volee2` with captions (in French: the recording is for a French
speaker) from a real stage: an isolated daemon, a private tmux server and real
Claude Code sessions on the `haiku` model in a sandbox repository. The GIF
itself is not kept in git.

Needs `vhs`, `tmux`, `jq`, `claude`, an installed `volee2`, and a sandbox
repository that Claude Code already trusts, on `main`
(`DEMO_REPO`, default `~/Developer/Labs/cockpit-sandbox/beta`).

```sh
work="$(mktemp -d)"
sh docs/v2/demo/setup.sh "$work/demo"   # then wait for the agents to settle
cp docs/v2/demo/demo.tape "$work/"
sh docs/v2/demo/drive.sh "$work/demo" &
(cd "$work" && vhs demo.tape)           # writes volee2-demo.gif
sh docs/v2/demo/cleanup.sh "$work/demo"
```

Run `setup.sh` and `vhs` outside any multiplexer, or with its variables unset.

- `setup.sh` puts a `claude` of its own first on the `PATH`: it lists only the
  sessions of the demo, so nothing else of the machine shows, and it sets their
  permission mode.
- Wait until one agent asks for a permission, another has committed, and its
  review is done (about a minute) before recording.
- `drive.sh` plays the scenes and their captions; one recording consumes the
  stage (the permission gets answered), so build a new one for a new take.

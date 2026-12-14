# Records the demo of the terminal interface. See README.md next to this file.
# Run from a directory holding the stage as `demo/` (see setup.sh), with
# drive.sh already waiting.
Output volee2-demo.gif

Set Shell "bash"
Set FontSize 15
Set Width 1648
Set Height 874
Set Padding 8
Set Framerate 8
Set Theme "Catppuccin Mocha"
Set TypingSpeed 0

Hide
Type "exec sh demo/env.sh tmux -L volee-demo attach -t volee"
Enter
Sleep 2s
Show
Wait+Screen@150s /Fin de la démo/
Sleep 5s

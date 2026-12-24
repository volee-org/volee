# The birds, then the film of the night. A smaller window than the other tapes, without
# their header, and frames that render.sh puts together: everything moves here.
Output "/private/tmp/volee-docs-demo/frames/"
Set Shell "bash"
Set FontFamily "JetBrainsMono Nerd Font"
Set FontSize 13
Set Width 700
Set Height 430
Set Padding 4
Set Theme "Catppuccin Mocha"
Set TypingSpeed 80ms
Set Framerate 6

Hide
Type@4ms "export PS1='$ ' COLORTERM=truecolor HOME=/private/tmp/volee-docs-demo/home PATH=/private/tmp/volee-docs-demo/bin:$PATH; cd ~; clear"
Enter
Sleep 400ms
Type "volee demo"
Enter
Sleep 3s
Type "b"
Sleep 500ms
Show
Sleep 3s
Type "r"
Sleep 32s

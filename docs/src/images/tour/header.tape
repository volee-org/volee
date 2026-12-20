# Shared by every tape of the tour: window, theme, and a shell that sees
# nothing of the machine it runs on (an empty home, only the volee binary).
Set Shell "bash"
Set FontFamily "JetBrainsMono Nerd Font"
Set FontSize 14
Set Width 1040
Set Height 600
Set Padding 8
Set Theme "Catppuccin Mocha"
Set TypingSpeed 80ms
Set Framerate 10

Hide
Type@4ms "export PS1='$ ' HOME=/private/tmp/volee-docs-demo/home PATH=/private/tmp/volee-docs-demo/bin:$PATH; cd ~; clear"
Enter
Sleep 400ms
Show

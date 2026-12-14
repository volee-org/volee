#!/bin/sh
# Plays the demo in the stage built by setup.sh, while demo.tape records it:
# the keys of each scene, and its caption in tmux's status bar.
#
#   docs/v2/demo/drive.sh DIR
#
# It waits for the recording's tmux client, so start it just before `vhs`.
set -eu

dir="${1:?usage: drive.sh DIR}"
tm() { sh "$dir/env.sh" tmux -L volee-demo "$@"; }

caption() {
    tm set -g @title "$1"
    tm set -g @text "$2"
}
key() { tm send-keys -t volee:tui "$@"; }
# Types a text the way a person does.
text() {
    rest="$1"
    while [ -n "$rest" ]; do
        next="${rest#?}"
        tm send-keys -t volee:tui -l -- "${rest%"$next"}"
        rest="$next"
        sleep 0.03
    done
}
screen() { tm capture-pane -p -t volee:tui; }
# Moves down the list until the panel is about this agent.
select_agent() {
    n=0
    until screen | grep -q "▸ worker · $1"; do
        n=$((n + 1))
        [ "$n" -lt 12 ] || { echo "cannot select $1" >&2; exit 1; }
        if [ "$n" -lt 6 ]; then key Down; else key Up; fi
        sleep 0.4
    done
}

card() {
    tm kill-window -t volee:card 2>/dev/null || true
    {
        printf '\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n'
        for line in "$@"; do
            width=${#line}
            printf '%*s%s\n\n' $(((160 - width) / 2)) '' "$line"
        done
    } >"$dir/card.txt"
    tm new-window -d -n card "cat '$dir/card.txt'; printf '\033[?25l'; sleep 600"
}

# Before the recording: a bare shell behind the title card.
key Escape
key q
sleep 1
key -l "PS1='$ '; clear"
key Enter
card "volee" "Une tour de contrôle pour vos agents Claude Code" "Démo : un lead et ses workers, en vrai, dans tmux"
caption "volee" "quelques agents de démonstration (modèle haiku), un dépôt bac à sable"
tm select-window -t volee:card

n=0
until [ -n "$(tm list-clients)" ]; do
    n=$((n + 1))
    [ "$n" -lt 200 ] || exit 1
    sleep 0.3
done
sleep 4

caption "Une commande : volee2" "l'écran est là tout de suite"
tm select-window -t volee:tui
sleep 1
text volee2
sleep 0.8
key Enter
sleep 2

caption "1  Arbre : qui travaille, qui a fini, qui vous attend" \
    "le lead et ses workers ; à droite, ce qui est pour vous ; en bas, ce que demande l'agent choisi"
sleep 6

caption "2  Tous : une ligne par agent, le plus urgent d'abord" \
    "état, dépôt, branche, modèle, contexte utilisé, changements"
key 2
sleep 4

select_agent tag-release
caption "Un agent attend une permission" \
    "Entrée vous emmène dans son vrai terminal, ici un onglet tmux"
sleep 4
key Enter
sleep 1
caption "Le vrai terminal de l'agent" \
    "volee ne l'émule pas et n'y tape rien : la boîte de Claude Code est toujours là (Ctrl+b l pour revenir)"
sleep 5
tm select-window -t volee:tui
if screen | grep -q 'see tag-release'; then key Escape; fi

caption "Mais on peut décider sans quitter volee" \
    "la commande entière est affichée en bas : y autoriser, a toujours, n refuser"
sleep 4
key y
caption "y : autorisé, une seule touche" \
    "la décision repart par le hook de Claude Code et l'agent reprend"
sleep 5

caption "3  Messages : ce qui vous attend, puis ce qui est à lire" \
    "un worker a terminé son travail"
key 3
sleep 3
select_agent greet-helper
sleep 3
key o
caption "o : le travail terminé, en clair" \
    "résumé, niveau de risque, relecture IA (un avis, jamais un blocage), fichiers et commits"
sleep 8
caption "Puis, à la demande" \
    "d le diff, f demander une correction, m fusionner (avec confirmation), e ouvrir l'éditeur"
sleep 4
key Escape

key 1
caption "+  Lancer un worker depuis volee" \
    "une tâche, un dépôt, son propre worktree ; la commande exacte est montrée avant de partir"
sleep 2
key +
sleep 2
text "doc-usage"
sleep 0.5
key Tab
text "Add a short Usage section to README.md"
sleep 0.5
key Tab
key Right
sleep 1
key Tab
key Right
sleep 0.4
key Right
sleep 4
key Enter
caption "Le worker démarre dans un nouvel onglet" \
    "volee n'ouvre un agent que si vous le demandez"
sleep 5
key Escape
caption "Il apparaît sous le lead" \
    "sans rafraîchir : l'écran ne bouge que quand quelque chose change"
sleep 6

key '?'
caption "?  Les touches de l'écran" \
    "peu de touches, pas de leader ni d'accords"
sleep 5
key Escape

card "volee observe vos agents, vous prévient, et vous laisse décider" \
    "Le daemon ne tient aucun terminal ; q ferme l'écran, il continue" \
    "Fin de la démo"
caption "volee" "version v2 (branche v2), pas encore publiée"
tm select-window -t volee:card
sleep 6

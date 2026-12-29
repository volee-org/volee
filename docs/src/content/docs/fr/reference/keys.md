---
title: Les touches
description: Toutes les touches de volee, écran par écran.
---

Quatre touches suffisent pour commencer. Les autres sont ici quand vous les cherchez, et `?` montre celles de l'écran où
vous êtes.

**Pour fusionner :** sélectionnez un agent qui a fini et tapez `m` : son travail s'ouvre, pour que vous le lisiez. Un
second `m` montre ce qui serait fusionné, et `y` le fusionne.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↵` | Ouvre un agent, pour le lire. Là, `i` lui écrit |
| `M` | Ouvre Messages, où vous répondez aux agents qui vous attendent |
| `L` | Met une session que vous avez lancée vous-même sous un lead ou dans une mission |
| `espace` | Ouvre le menu : tout ce qui sert à créer, à clore ou à arrêter |

Une majuscule se tape avec `maj` : `M`, c'est `maj` et `m`. `l` et `L` font des choses différentes. `espace a w` veut dire une
touche après l'autre.

Une fenêtre qui vient de s'ouvrir ignore les touches un instant, pour éviter une réponse involontaire.

## L'arbre et la liste

<!-- re-read with the next release: `0` does nothing on the tree any more: the overview stays until `+`, from one
start to the next. `s` changes the order of the list: most urgent first, latest first, by name. `+` goes closer and
`-` back: from the overview to the cards, then into a lead, a mission or a worker. In the list, `←` and `→` fold and
unfold a row. `x` also works from the open conversation. -->

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓` `←` `→`, ou `k` `j` `h` `l` | Se déplacer |
| `g` `G` | Le premier agent, le dernier |
| `n` `N` | L'agent suivant, ou le précédent, qui vous attend |
| `↵` | Ouvre la conversation de l'agent, pour la lire |
| `i` | Ouvre la conversation de l'agent, pour y écrire |
| `p`, ou `maj+entrée` | Va à l'agent [dans votre multiplexeur](multiplexers.md) |
| `o` | Ouvre ce qui compte maintenant pour l'agent : sa demande, son travail fini, ou sa carte |
| `w` | Écrit à l'agent, sans l'ouvrir |
| `M` `J` `W` | Ouvre ou ferme Messages, le Journal, Worktrees |
| `b` | Ouvre [les oiseaux](#les-oiseaux) |
| `v` | Montre l'arbre sous forme de liste, et inversement |
| `+` `-` | Rapproche ou éloigne l'arbre |
| `0` | Laisse volee choisir la distance |
| `/` | Ne montre que certains agents |
| `.` | Montre ou cache les agents terminés |
| `tab` `maj+tab` | Passe à la liste de gauche, ou en revient |
| `L` | [Relie](../guides/work-with-a-lead.md#mettre-vos-propres-sessions-sous-ses-ordres) la session à un lead ou à une mission |
| `A` | Montre les agents coupés, pour les reprendre |
| `x` | Indique que l'agent ne vous attend pas, quand ce n'était qu'une supposition de volee |
| `Z` | [Ignore tout un projet](#ignorer-un-projet). `P` montre ceux que vous ignorez |
| `P` | Liste vos projets. Dans cette liste, `Z` ignore un projet et `z` le fait revenir |
| `u` | Annule votre dernière réponse, pendant les 5 secondes qui suivent |
| `d` `r` `f` `m` | Pour [un travail fini](#un-travail-fini) : voir les changements, demander une relecture, demander une correction, fusionner (`m` ouvre le travail, un second `m` demande confirmation, `y` fusionne) |
| `e` `E` | Ouvre le dossier de l'agent dans votre éditeur |
| `espace` | Ouvre [le menu](#menu) |
| `,` | Ouvre [les réglages](#les-réglages) |
| `?` | Montre les touches de cet écran |
| `esc` | Ferme la fenêtre, efface le filtre, ou éloigne l'arbre |
| `q` | Ferme la fenêtre. Dans l'arbre, quitte volee |
| `ctrl+c` | Quitte volee |

Quitter volee ne met fin à aucun de vos agents.

### Ignorer un projet

volee cache alors ses sessions, et **ne retient aucune de leurs demandes** : leurs autorisations et leurs questions ne sont
posées que dans leur propre terminal. Cela vaut aussi pour les copies du projet, jusqu'à ce que vous le fassiez revenir.

## Menu

`espace` l'ouvre. Chaque lettre dit ce qu'elle fait avant que vous la tapiez, et `retour arrière` revient d'un pas.

| Touche | Ce qu'elle fait |
| --- | --- |
| `espace a l` | Lance un lead |
| `espace a w` | Lance une mission avec un seul agent |
| `espace a m` | Lance une mission avec un coordinateur |
| `espace a s` | Écrit à l'agent, comme `w` |
| `espace a r` | Reprend les agents coupés, comme `A` |
| `espace a a` | Relie la session à un lead ou à une mission, comme `L` |
| `espace a u` | Retire son rôle à l'agent |
| `espace a t` | Annonce tout de suite son rôle à l'agent |
| `espace a p` | Montre ce qui [prépare les copies](#préparer-un-projet) du projet |
| `espace a n` | Renomme la mission |
| `espace a c` | Clôt (ferme) la mission |
| `espace a z` | Met de côté le travail que personne n'a pris, ou range toutes les missions finies |
| `espace a k` | Arrête l'agent, après confirmation |
| `espace g d` `espace g r` `espace g f` `espace g m` | Pour un travail fini : voir les changements, demander une relecture, demander une correction, fusionner |
| `espace o` | Montre tout ce que volee sait de l'agent |
| `espace u s` | Rouvre le premier démarrage : ce que volee a trouvé, et vos projets |
| `espace u t` | Change le thème |
| `espace u n` | Règle le son |
| `espace u b` | Règle quand les oiseaux viennent |
| `espace u d` | Ouvre la démo |
| `espace ,` | Ouvre les réglages, comme `,` |
| `espace k` | Montre les touches, comme `?` |
| `espace M` `espace J` `espace W` | Ouvre Messages, le Journal, Worktrees |
| `espace v` | Montre l'arbre sous forme de liste, et inversement |
| `espace /` | Ne montre que certains agents |
| `espace q` | Quitte volee |

<!-- re-read with the next release: in `?`, the key will read "x   it does not wait for you: sets a guess aside", and
volee then says "Set aside: <name> does not wait for you." x will also work from the open conversation of the agent, in NORMAL, and a key that only works in the tree will say so. -->

## Conversation

En mode NORMAL, les touches commandent volee. En mode INSERT, elles vont toutes à l'agent.

| Touche | Ce qu'elle fait |
| --- | --- |
| `i`, ou `a` | NORMAL : passe en INSERT, pour écrire |
| `ctrl+q` | INSERT : arrête d'écrire. NORMAL : ferme la conversation. [Vous pouvez changer cette touche](settings.md#view) |
| `j` `k`, ou `↓` `↑` | NORMAL : parcourt ce que l'agent a écrit avant |
| `ctrl+d` `ctrl+u`, ou `page bas` `page haut` | NORMAL : parcourt la conversation par demi-écran |
| `n`, `N` ou `M` | NORMAL : va à ce qui vous attend chez les autres agents |
| `d` | NORMAL : montre les changements de l'agent |
| `,` | NORMAL : ouvre [les réglages de l'agent](#les-réglages-dun-agent) |
| `]` `[` | NORMAL : passe à l'agent suivant, au précédent |
| `f` | NORMAL : montre la conversation en plein écran, ou dans une fenêtre |
| `u` | NORMAL : annule votre dernière réponse |
| `?` | NORMAL : montre les touches de cet écran |
| `q`, ou `esc` | NORMAL : ferme la conversation. L'agent continue |

:::caution
En INSERT, `esc` et `ctrl+c` vont aussi à l'agent et l'interrompent. Prenez `ctrl+q` pour arrêter d'écrire.
:::

Si la conversation est coupée, `esc` ferme la fenêtre et `r` essaie de nouveau de joindre l'agent.

<!-- re-read with the next release: Messages and the conversation will say "docs-fix left this list: merged into
main." (also ": working.", ": its mission is closed.", ": volee lists it no more."), and "m works in the tree, not
here: esc goes back to it." -->

## Messages : For you (pour vous)

| Touche | Ce qu'elle fait |
| --- | --- |
| `1` à `9` | Choisit une réponse |
| `↑` `↓`, ou `k` `j` | Va à la réponse du dessus ou du dessous |
| `espace` | Coche la réponse, quand vous pouvez en choisir plusieurs |
| `↵` | Envoie la réponse choisie. Si vous n'avez rien choisi, rien n'est envoyé |
| `i` | Répond avec vos propres mots. Sur une demande d'autorisation, refuse et dit pourquoi |
| `u` | Annule votre réponse, pendant les 5 secondes qui suivent |
| `←` `→`, ou `h` `l` | Va aux autres questions de la même demande |
| `ctrl+d` `ctrl+u`, ou `page bas` `page haut` | Fait défiler un texte long |
| `c` | Montre ou cache ce que l'agent a dit juste avant |
| `o` | Ouvre la conversation de l'agent |
| `e` | Sur une demande d'avis : ouvre ce que l'agent vous montre |
| `x` | Met de côté une demande d'avis ou une supposition |
| `n` `N` | Va à la demande suivante, à la précédente |
| `tab` | Va à [Between agents](#messages--between-agents-entre-agents) |
| `esc`, ou `q` | Ferme Messages |

`y`, `a` et `t` choisissent *allow* (autoriser), *always allow* (toujours autoriser) et *answer in the terminal* (répondre
dans le terminal), là où ces choix sont proposés. Elles n'envoient rien : c'est `↵` qui envoie.

## Messages : Between agents (entre agents)

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `g` `G` | Le premier message, le dernier |
| `ctrl+d` `ctrl+u` | Se déplacer plus vite |
| `↵` | Déplie une action. Sur un message, ouvre toute la conversation |
| `i` | Écrit à l'agent qui a envoyé le message |
| `←` `→`, ou `h` `l` | Dans une conversation : écrit à l'autre agent |
| `/` | Montre une seule mission, un seul agent, ou les messages qui ne sont pas arrivés |
| `o` | Ouvre la carte de l'agent qui a envoyé le message |
| `tab` | Revient à [For you](#messages--for-you-pour-vous) |
| `esc`, ou `q` | Ferme la conversation, puis le filtre, puis la fenêtre |

## Un travail fini

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Passe d'un fichier à l'autre, puis fait défiler |
| `d` | Montre les changements |
| `r` | Demande une relecture |
| `f` | Demande une correction à l'agent |
| `m`, puis `y` | Fusionne le travail |
| `R` | Change le niveau de risque du travail |
| `e` | Ouvre le fichier dans votre éditeur |
| `E` | Ouvre tout le dossier de l'agent dans votre éditeur |
| `↵` | Ouvre la conversation de l'agent, pour la lire |
| `i` | Ouvre la conversation de l'agent, pour y écrire |
| `esc`, ou `q` | Ferme la fenêtre |

Si vous avez plusieurs éditeurs, une fenêtre les liste : choisissez avec `1` à `9`.

## Les changements

`d` vous laisse choisir l'outil qui montre les changements.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, `k` `j`, ou `tab` | Choisit la vue de volee, ou `lazygit` |
| `↵` | Ouvre l'outil choisi |
| `esc`, `q` ou `d` | Ferme la fenêtre |

Les touches sont ensuite celles de l'outil choisi : `q` le quitte, pas `esc`. S'il ne répond pas, tapez `ctrl+q` deux fois pour
l'arrêter.

## Les actions d'une mission

Sur une mission, `+` montre ses actions : ce qu'elle a à faire.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓` | Choisit une action |
| `s` | Lance l'action |
| `o` | Ouvre le résultat de l'action en entier |
| `a` | Demande une action de plus |
| `V` | Montre la version que la mission prépare, et comment la publier |
| `y` | Clôt la mission, une fois sa version publiée |

Dans la fenêtre d'un résultat :

| Touche | Ce qu'elle fait |
| --- | --- |
| `1` à `9` | Choisit une action proposée |
| `↵` | Lance l'action choisie |
| `e` | Change le modèle et le niveau d'effort de l'action |
| `←` `→`, ou `h` `l` | Après `e` : change la valeur. `tab` passe à l'autre ligne |
| `a` | Demande autre chose |
| `o` | Ouvre la conversation |
| `i` | L'ouvre, pour écrire |
| `d` `r` `f` `m` | Voir les changements, demander une relecture, demander une correction, fusionner |
| `w` | Écrit à l'agent, sans ouvrir sa conversation |
| `c` | Clôt la mission |
| `n` | Va à l'agent suivant qui vous attend |
| `j` `k` | Fait défiler le résultat |
| `esc`, ou `q` | Ferme la fenêtre |

## Worktrees

Un worktree est la copie d'un projet où travaille un agent.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `g` `G` | La première copie, la dernière |
| `ctrl+d` `ctrl+u` | Se déplacer plus vite |
| `←` `→`, ou `h` `l` | Plie ou déplie un groupe |
| `↵` | Montre tout ce que volee sait de la copie |
| `/` | Cherche une copie |
| `d` | Montre les changements que contient la copie |
| `e`, ou `E` | Ouvre la copie dans votre éditeur |
| `c`, puis `y` | Supprime la copie |
| `C`, puis `y` | Supprime toutes les copies qui peuvent l'être |
| `s`, puis `y` | Met de côté un travail que personne n'a pris. Sa branche reste |
| `z`, puis `y` | Supprime ce que les compilations ont produit dans la copie |
| `Z`, puis `y` | Fait la même chose dans toutes les copies où il n'y a pas d'agent |
| `p` | Montre ce qui [prépare](#préparer-un-projet) le projet |
| `esc`, ou `q` | Ferme Worktrees |

Le Journal a les mêmes touches pour se déplacer, chercher et ouvrir une ligne.

## Un nouvel agent

La fenêtre de `espace a w`, `espace a m` et `espace a l`.

| Touche | Ce qu'elle fait |
| --- | --- |
| `tab` `maj+tab`, ou `↓` `↑` | Passe au champ suivant, au précédent |
| `←` `→` | Change la valeur du champ : le projet, le modèle, l'effort |
| `espace` | Coche un projet |
| `tab` | Sur un chemin : le complète. Sur un nom déjà pris : prend le nom que volee propose |
| `ctrl+o` | Montre tout le texte, quand il est long |
| `↵` | Lance l'agent |
| `esc` | Ferme la fenêtre, sans rien lancer |

## Le texte

Là où vous écrivez un message, une correction ou une raison.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↵` | Envoie le texte |
| `maj+entrée`, `alt+entrée` ou `ctrl+j` | Va à la ligne, dans un message à un agent |
| `ctrl+u` | Efface le texte |
| `ctrl+r` | Annule l'envoi de votre dernier message à cet agent, si le message n'est pas encore parti |
| `esc` | Ferme la fenêtre. Un message que vous n'avez pas envoyé est gardé |

## Clore une mission

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓` | Choisit une des copies que la clôture supprimerait |
| `tab` `maj+tab` | Décide si cette copie est supprimée avec ses fichiers, ou gardée |
| `↵` | Clôt la mission |
| `esc` | Ne change rien |

La ligne que vous écrivez est conservée avec la mission.

## Relier une session

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, `k` `j`, ou `1` à `9` | Choisit un rôle |
| `↵` | Relie la session. Pour une nouvelle mission, volee en demande d'abord le nom |
| `t` | Annonce tout de suite son rôle à la session, si ce n'est pas encore fait |
| `esc` | Ne change rien |

## Reprendre des agents

La fenêtre de `A`.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `g` `G` | Le premier agent, le dernier |
| `↵` | Reprend l'agent sélectionné |
| `a`, puis `y` | Reprend tous les agents, sauf ceux que vous avez peut-être arrêtés vous-même |
| `x` | Retire l'agent de la liste |
| `esc`, ou `q` | Ferme la fenêtre |

## Préparer un projet

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Parcourt les commandes qui seraient lancées |
| `g` `G` | Va au début du texte, à la fin |
| `y` | Accepte ces commandes, une fois que tout a été affiché |
| `i` | Ajoute ou retire les scripts que les paquets lancent pendant leur installation |
| `e` | Vous laisse écrire les commandes vous-même |
| `1` à `9` | Choisit si ce fichier est copié ou non |
| `tab` `maj+tab`, puis `espace` | Fait la même chose pour les fichiers après le neuvième |
| `N` | Ne prépare jamais ce projet |
| `esc`, ou `q` | Ferme la fenêtre, sans rien accepter |

Sur un agent dont la préparation attend ou a échoué, `↵` ouvre une fenêtre :

| Touche | Ce qu'elle fait |
| --- | --- |
| `r` | Relance la préparation |
| `s` | Lance l'agent sans préparation |
| `x` | Renonce à l'agent : il ne démarrera pas |
| `c` | Arrête la préparation en cours |
| `y` | Montre ce qui a changé, pour l'accepter |

## Les réglages

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Passe à un autre réglage |
| `←` `→`, `h` `l`, ou `espace` | Change le réglage, aussitôt |
| `y` | Confirme *the lead answers for me* (le lead répond pour moi), le seul réglage qui demande une confirmation |
| `r` | Remet le réglage à sa valeur de départ |
| `p` | Joue le son choisi sur cette ligne |
| `e` | Ouvre `config.lua` à la ligne de ce réglage |
| `tab` | Passe aux réglages de l'agent sélectionné |
| `esc`, `,` ou `q` | Ferme les réglages |

<!-- re-read with the next release: the keys of the settings: "←→ change   e open it" on a line held by config.lua,
"←→ change   r config.lua   e open it" on a line chosen over it, "r default" elsewhere. Going back with r to an "on"
of config.lua for the lead will ask "Let the lead answer in your place, even to publish or to install?  y yes, I let
it   esc no". -->

## Les réglages d'un agent

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Passe à un autre réglage |
| `←` `→`, `h` `l`, ou `espace` | Change la valeur |
| `↵` | Garde le changement |
| `r` | Oublie ce que vous avez choisi pour cet agent |
| `x` | Abandonne un changement en attente |
| `tab` | Passe aux réglages de volee |
| `esc`, `,` ou `q` | Ferme les réglages |

## Les thèmes

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Montre un autre thème |
| `g` `G` | Le premier thème, le dernier |
| `b` | Prend le fond du thème, ou celui de votre terminal |
| `↵` | Garde ce thème |
| `esc`, ou `q` | Revient au thème précédent |

## Le son

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Passe à une autre ligne |
| `←` `→`, ou `h` `l` | Change le volume, ou le son |
| `espace` | Active ou désactive le son de cette ligne |
| `p`, ou `t` | Joue le son |
| `↵` | Garde les changements |
| `esc`, ou `q` | Ferme, sans rien changer |

## Les oiseaux

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓` `←` `→`, ou `k` `j` `h` `l` | Passe à un autre oiseau |
| `↵` | Ouvre la conversation de l'agent, pour la lire |
| `i` | Ouvre la conversation de l'agent, pour y écrire |
| `p`, ou `maj+entrée` | Va à l'agent dans votre multiplexeur |
| `m` | Montre en entier le message de la bulle |
| `n`, ou `N` | Va à ce qui vous attend |
| `u` | Annule votre dernière réponse |
| `r` | Joue [la rediffusion](../guides/birds.md#voir-ce-que-vous-avez-manqué) de ce qui s'est passé, *FILM* à l'écran |
| `+` `-` | Allonge ou raccourcit la période que montre la rediffusion |
| `f` | Change le plumage des oiseaux |
| `x` | Change la façon de dessiner les oiseaux |
| `,` | Ouvre les réglages |
| `?` | Montre les touches de cet écran |
| `b`, `esc` ou `q` | Quitte les oiseaux |

Dans la rediffusion, `espace` met en pause, `←` `→` vont au moment d'avant ou d'après, `0` recommence, et `↵` ouvre l'agent ou le
message du moment.

## Le premier démarrage

| Touche | Ce qu'elle fait |
| --- | --- |
| `↵` | Continue, ou accepte ce que montre l'écran |
| `y` | Accepte, là où l'écran le demande |
| `espace` | Coche ou décoche la ligne |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `←` | Revient à l'écran précédent |
| `b` | Sur les couleurs : prend le fond du thème, ou celui de votre terminal |
| `D` | Essaie volee avec des agents inventés |
| `c` | Regarde de nouveau votre machine |
| `o` | Sur les choix : montre en entier le fichier qui sera écrit |
| `m` | Vous laisse choisir vos projets vous-même, sans IA |
| `Z` | Sur un projet : ignore ce projet |
| `←` `→` | Sur une session : change son rôle |
| `tab` | Sur une session : choisit pour quel lead ou quelle mission elle travaille |
| `m` `e` | Sur le lead : change son modèle, son nom |
| `esc` | Ferme cet écran. Vous y revenez avec `espace u s` |
| `q` | Quitte volee |

Plus tard, sur le même écran :

| Touche | Ce qu'elle fait |
| --- | --- |
| `espace` | Ajoute le dossier où vous êtes |
| `x` | Oublie un projet |
| `s` | Cherche d'autres projets, avec une IA |
| `g` | Relie votre agent à volee, si ce n'est pas encore fait |

## La souris

| Geste | Ce qu'il fait |
| --- | --- |
| Clic | Sélectionne une ligne. Un deuxième clic sur la même ligne l'ouvre |
| Molette | Se déplace, ou parcourt ce qu'un agent a écrit |
| Glisser | Sélectionne un texte et le copie |
| Double clic | Copie le mot. Un chemin ou une adresse web compte pour un mot |
| Triple clic | Copie toute la ligne |
| `ctrl`+clic, ou `alt`+clic | Ouvre l'adresse web sous le pointeur |

Pour sélectionner comme le fait votre terminal, gardez `maj` appuyée dans la plupart d'entre eux, ou `option` dans iTerm2. Le
réglage [`mouse`](settings.md#en-haut-du-fichier) rend la souris à votre terminal, ou change la façon de copier de volee.

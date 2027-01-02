---
title: Les touches
description: Toutes les touches de volee, selon l'endroit où elles marchent.
---

Quatre touches suffisent pour commencer. Les autres sont ici quand vous les cherchez. Dans volee, `?` montre celles de
l'écran où vous êtes, et la dernière ligne d'une fenêtre nomme celles qui font quelque chose maintenant. Une touche
qui ne peut pas agir dit pourquoi en une ligne, et ne fait rien.

**Pour fusionner :** sélectionnez un agent qui a fini et tapez `m` : son travail s'ouvre, pour que vous le lisiez. Un
second `m` montre ce qui serait fusionné, et `y` le fusionne.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↵` | Ouvre un agent, pour le lire. Là, `i` lui écrit |
| `M` | Ouvre Messages, où vous répondez aux agents qui vous attendent |
| `L` | Met une session que vous avez lancée vous-même sous un [lead](../guides/roles.md) ou dans une mission |
| `espace` | Ouvre le menu : tout ce qui sert à créer, à clore ou à arrêter |

Une majuscule se tape avec `maj` : `M`, c'est `maj` et `m`. `s` et `S` font des choses différentes. `espace a w` veut dire
une touche après l'autre, et `ctrl+d` veut dire `ctrl` et `d` ensemble.

Une fenêtre qui vient de s'ouvrir ignore les touches un instant, pour éviter une réponse involontaire.

volee est [en bêta](../start/what-volee-is.md#volee-est-en-bêta) : des touches peuvent changer d'une version à la
suivante, et [Les nouveautés](../project/whats-new.md) disent lesquelles.

## Si vous venez de la 0.32.0

| Touche | Dans la 0.32.0 | Maintenant |
| --- | --- | --- |
| `S` | Les réglages d'un agent étaient derrière `,` | Les réglages de l'agent sélectionné, dans leur propre fenêtre. `,` garde les réglages de volee |
| `]` `[` | | L'onglet du lead suivant, du précédent |
| `1` à `9` | | Dans l'arbre, l'onglet de ce numéro |
| `R` | Sur un travail ouvert, le risque | To review (à relire) : le travail fini, depuis tous les écrans |
| `K` | | Sur un travail ouvert, le risque réglé à la main |
| `n` `N` | Qui attend, puis le travail fini | Qui attend, puis qui demande un avis. Le travail fini est dans To review |
| `o` | Sur un agent qui a fini, son travail par-dessus Messages | Son travail, par-dessus To review |
| `d` | Sur un travail fini, votre outil de diff | Sur un travail fini, la fenêtre de relecture |
| `D` | | Dans la fenêtre de relecture, votre propre outil de diff |
| `espace` | | Dans la fenêtre de relecture, marque un fichier comme lu |
| `c` `C` | | Dans la fenêtre de relecture, une remarque sur la ligne ou le fichier, sur tout le changement |
| `s` | | Dans la fenêtre de relecture, envoie les remarques en une seule demande de correction, après avoir demandé |

## Partout

Sur l'arbre, sur la liste et dans les cinq fenêtres qui s'ouvrent par-dessus. Une seule fenêtre est ouverte à la fois.

| Touche | Ce qu'elle fait |
| --- | --- |
| `M` | Messages : qui vous attend, et de quoi répondre. La même touche la ferme |
| `R` | To review (à relire) : le travail fini, une ligne par travail |
| `J` | Le Journal : ce qui s'est passé, le plus récent d'abord |
| `W` | Worktrees : ce que pèse chaque copie, et de quoi ranger |
| `H` | History (l'historique) : les missions closes, et leur résultat |
| `n` `N` | Qui vous attend : le suivant, le précédent |
| `u` | Annule votre dernière réponse, pendant les 5 secondes qui suivent |
| `esc` | Ferme la fenêtre |
| `q` | Ferme la fenêtre. Sur l'arbre, quitte volee : le daemon continue |
| `ctrl+c` | Quitte volee |

Quitter volee n'arrête aucun de vos agents.

## L'arbre et la liste

Ces touches marchent aussi dans une fenêtre ouverte par-dessus l'arbre, quand cette fenêtre ne se sert pas elle-même de
la touche.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓` `←` `→`, ou `k` `j` `h` `l` | Se déplacer, en suivant les liens |
| `g` `G` | Le premier agent, le dernier |
| `v` | Montre l'arbre sous forme de liste, et inversement |
| `tab` `maj+tab` | Passe à la liste de gauche (le rail), ou en revient. Sous 100 colonnes, ouvre le rail comme un panneau ; `tab` ou `↵` le ferme |
| `←` `→` | Dans la liste et dans le rail : replie, déplie |
| `↵` | Sur un titre de la liste ou une partie du rail : replie, déplie |
| `s` | Dans la liste : change l'ordre. Le plus urgent d'abord, le plus récent d'abord, par nom |
| `+` `-` | Dans l'arbre : rapproche, ou éloigne. De la vue d'ensemble aux cartes, puis dans un lead, une mission ou un [worker](../guides/roles.md). Une mission vue de près dit en phrases où elle en est, au-dessus de ses agents ; un agent vu de près a ce qu'il fait tourner et ses dernières actions. Sur une mission qu'un seul agent fait, `+` montre ses actions |
| `.` | Montre ou cache les sessions terminées |
| `/` | Ne montre que certains agents. Voir [le filtre](#le-filtre) |
| `esc` | Efface le filtre ; sinon quitte le zoom ; sinon revient du rail |
| `espace` | Ouvre [le menu](#le-menu-sur-espace) |
| `?` | Montre toutes les touches de cet écran. `↑` `↓` font défiler, toute autre touche ferme |
| `,` | Ouvre [les réglages de volee](#les-réglages-de-volee-sur-la-virgule) |
| `b` | Ouvre [les oiseaux](#les-oiseaux) |
| `!` | Ouvre le conseil de la ligne placée sous la ligne du haut, avec ses réponses |
| `U` | Laisse partir l'action suivante d'une mission qui attend la machine |
| `P` | Ouvre [Projects](#projects-sur-p) : les projets que volee liste, et ceux que vous ignorez |
| `A` | Montre les agents coupés, pour les [reprendre](#reprendre) |

Un chiffre ne fait rien sur l'arbre quand il n'y a pas d'onglets, et dit quelles touches ouvrent les fenêtres. `0` ne
change plus la distance de l'arbre : la vue d'ensemble reste jusqu'à `+`, d'un lancement au suivant.

## Les onglets des leads

Dans l'arbre, dès que deux leads ou plus ont un onglet.

| Touche | Ce qu'elle fait |
| --- | --- |
| `]` `[` | L'onglet du lead suivant, du précédent |
| `1` à `9` | L'onglet de ce numéro |

Un clic sur un onglet le montre aussi. Un onglet cache des agents et rien d'autre : la liste les a tous.

## L'agent sélectionné

Sur l'arbre, sur la liste et sur un travail ouvert. Par-dessus le Journal et History, ces lettres ne font rien et le
disent : `esc` revient aux agents. Seule `O` y ouvre ce qu'a lancé l'agent sélectionné derrière la liste.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↵` | Ouvre la conversation de l'agent, pour la lire : [la conversation d'un agent](#la-conversation-dun-agent) |
| `i` | Ouvre la conversation de l'agent, pour y écrire |
| `p`, ou `maj+entrée` | Va à l'agent [dans votre multiplexeur](multiplexers.md) |
| `o` | Ouvre ce qui compte maintenant pour l'agent : sa demande, son travail fini, ou sa carte |
| `w` | Écrit à l'agent, sans l'ouvrir |
| `x` | Indique que l'agent ne vous attend pas, quand ce n'était qu'une supposition de volee |
| `L` | [Relie](../guides/work-with-a-lead.md#mettre-vos-propres-sessions-sous-ses-ordres) la session à un lead ou à une mission |
| `S` | Ouvre [ses réglages](#les-réglages-dun-agent-sur-s) : modèle, niveau d'effort, autorisations |
| `O` | Ouvre [ce qu'il a lancé](#ce-quun-agent-a-lancé-sur-o), et ce qu'écrit la commande choisie |
| `d` | Ses changements. Travail fini : [la fenêtre de relecture](#la-fenêtre-de-relecture-sur-d). Travail en cours : votre outil de diff, avec ce qui n'est pas dans un commit |
| `r` | Travail fini : demande la relecture par IA |
| `f` | Travail fini : demande une correction à l'agent |
| `m` | Travail fini : la fusion. Le premier `m` ouvre le travail, le suivant demande confirmation, `y` fusionne |
| `K` | Travail fini : règle le risque à la main |
| `e` `E` | Votre éditeur : le fichier, le dossier de l'agent |
| `Z` | [Ignore tout son projet](#ignorer-un-projet). Demande confirmation : `y` ignore, `esc` annule |

`y`, `a` et `t` ne répondent à rien d'ici : `M` ouvre la demande, pour que vous la lisiez d'abord.

### Ignorer un projet

volee cache alors les sessions de ce projet et **ne retient plus aucune de leurs demandes** : leurs demandes
d'autorisation et leurs questions ne sont posées que dans leur propre terminal. Cela vaut aussi pour les copies du
projet, jusqu'à ce que vous le fassiez revenir.

## Un travail ouvert

Ce que `o` ouvre sur un travail fini.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Passe d'un fichier à l'autre, puis fait défiler |
| `d` | Ouvre [la fenêtre de relecture](#la-fenêtre-de-relecture-sur-d) |
| `r` | Demande la relecture par IA |
| `f` | Demande une correction à l'agent |
| `m` | La fusion : demande confirmation, `y` fusionne, `esc` annule |
| `K` | Règle le risque à la main : un niveau plus haut, puis retour aux règles |
| `e` `E` | Votre éditeur : le fichier sous le curseur, tout le dossier |
| `↵` | Ouvre la conversation de l'agent |
| `i` | Ouvre la conversation de l'agent, pour y écrire |
| `w` | Écrit à l'agent, sans l'ouvrir |
| `esc`, ou `q` | Ferme la fenêtre |

Si vous avez plusieurs éditeurs, une fenêtre en donne la liste : `1` à `9` choisit.

## Messages, sur M

Une demande d'autorisation, une question ou un avis, à lire en entier et à traiter. Le travail fini n'est pas ici : il
est dans [To review](#to-review-sur-r), et la première ligne de Messages dit combien il y en a.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j`, ou `1` à `9` | Choisit une réponse |
| `espace` | Coche la réponse, quand vous pouvez en choisir plusieurs |
| `↵` | Envoie ce qui est choisi. Sans choix, n'envoie rien |
| `i` | Répond avec vos propres mots. Sur une demande d'autorisation : refuse, et dit pourquoi |
| `y` `a` `t` | Sur une demande d'autorisation, choisissent : autoriser cette fois, autoriser sans redemander, répondre dans son propre terminal. Elles n'envoient rien : c'est `↵` qui envoie |
| `←` `→`, ou `h` `l` | Passe aux autres questions de la même demande |
| `u` | Annule la réponse, pendant les 5 secondes qui suivent |
| `ctrl+d` `ctrl+u`, ou `page bas` `page haut` | Fait défiler un texte long |
| `c` | Montre ou cache ce que l'agent a dit juste avant |
| `e` | Sur une demande d'avis : ouvre ce que l'agent vous montre |
| `x` | Met de côté un avis demandé, ou une attente que volee supposait |
| `o` | Ouvre la conversation de l'agent |
| `n` `N` | La demande suivante, la précédente. Celle-ci reviendra |
| `tab` | Passe à [Between agents](#between-agents-entre-agents) |
| `esc`, ou `q` | Revient à l'arbre |

Quand ce que vous regardiez quitte la liste, volee dit pourquoi en une ligne, tel qu'il le voit : `merged into main`
(fusionné dans main), `working` (au travail), `its mission is closed` (sa mission est close).

### Avec vos propres mots

Après `i`.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↵` | Envoie votre réponse |
| `esc` | Revient aux réponses. Vos mots restent |
| `ctrl+u` | Efface tout |

### Between agents (entre agents)

Après `tab` : ce que les agents se sont dit.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `g` `G` | Le premier message, le dernier |
| `ctrl+d` `ctrl+u` | Se déplacer plus vite |
| `↵` | Déplie une action. Sur un message, ouvre toute la conversation |
| `i` | Écrit à l'auteur du message |
| `/` | Ne montre qu'une mission, qu'un agent, ou que ce qui n'est pas arrivé |
| `o` | Montre la carte de l'auteur du message |
| `tab` | Revient à ce qui vous attend |
| `esc`, ou `q` | Ferme la conversation, puis le filtre, puis la fenêtre |

Dans une conversation que `↵` a ouverte là, `←` `→` ou `h` `l` montrent l'autre agent de l'échange, et `i` écrit à
l'agent montré.

## To review, sur R

Le travail fini, une ligne par travail : son sujet, depuis combien de temps il est là, et dessous le nom de son agent,
la taille de son changement et la [preuve de sa vérification](signs.md#la-preuve-dun-travail). À côté, le travail en trois parties : ce qui
était **demandé**, ce que l'agent dit avoir **fait**, et ce que volee a vérifié lui-même, **à savoir** avant de lire.
Une ligne de touches dit ce que vous pouvez faire ; celles qui ne tiennent pas partent par la droite.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Le travail suivant, le précédent |
| `↵`, ou `d` | Lit le changement : [la fenêtre de relecture](#la-fenêtre-de-relecture-sur-d). La relecture se finit là, avec `d` |
| `a` | L'explication du changement : la fenêtre de relecture, ouverte dessus. Rien n'est demandé à une IA avant `↵` là-bas |
| `v` | Toute la demande, telle qu'elle a été écrite. `v` ou `esc` de nouveau pour les trois parties, `y` la copie |
| `m` | La fusion : le premier `m` ouvre le travail, le suivant demande confirmation |
| `f` `r` | Demande une correction, demande la relecture par IA |
| `i` | Écrit à l'agent |
| `o` | Ouvre sa conversation |
| `x` | Vu : le range |
| `z` | Le garde pour plus tard, et passe au suivant |
| `u` | Annule cela |
| `ctrl+d` `ctrl+u`, ou `page bas` `page haut` | Fait défiler un texte long |
| `esc`, ou `q` | Revient à l'arbre |

Les chiffres ne choisissent rien sur un travail fini, et le disent. Le résultat d'une action d'une mission, qui n'a pas
de changement à lire, garde ses choix numérotés.

`u` annule ici la dernière réponse, et choisit une ou deux colonnes dans la fenêtre de relecture : qu'une lettre ait là
deux sens est une limite connue de la 0.34.0.

## La fenêtre de relecture, sur d

Le changement d'un travail fini, fichier par fichier. `?` y montre ces touches.

| Touche | Ce qu'elle fait |
| --- | --- |
| `tab` `maj+tab` | Le fichier suivant dans l'ordre de lecture, le précédent |
| `]` `[` | Le changement suivant, le précédent. Continue dans le fichier suivant |
| `↑` `↓`, ou `k` `j` | Une ligne. Dans l'arbre du changement, un fichier |
| `page haut` `page bas` | Un écran |
| `g` `G`, `début`, `fin` | La première ligne, la dernière |
| `t` | L'arbre du changement : `↑` `↓` choisissent un fichier, `↵` l'ouvre, `t` en revient |
| `←` `→`, ou `h` `l` | Dans l'arbre du changement : replie un dossier, le déplie |
| `T` | Tous les fichiers par leur chemin, ou l'ordre de lecture |
| `u` | L'ancien et le nouveau côte à côte, ou une seule colonne |
| `espace` | Marque le fichier comme lu, jusqu'à ce qu'il change. Une deuxième fois retire la marque |
| `c` | Une remarque sur cette ligne. Depuis l'arbre du changement, sur le fichier |
| `C` | Une remarque sur tout le changement |
| `s` | Envoie toutes les remarques en une seule demande de correction : la montre et demande d'abord |
| `↵` | Montre un fichier replié, ou charge la suite d'un long diff |
| `D` | Votre propre outil de diff, quand il y en a un d'installé. La relecture est de nouveau là quand vous le quittez |
| `v` | Toute la demande telle qu'elle a été écrite, puis tout le compte rendu de l'agent, ce que volee a vérifié, ce qui reste à faire, les commits et vos remarques |
| `d` | Finit la relecture : rien à signaler, rien à signaler et fusionner, ou envoyer vos remarques. Une fois approuvé : fusionner, ou retirer l'approbation |
| `w` | Sur un travail revenu après votre approbation : seulement ce qui a changé depuis, ou de nouveau tout le changement |
| `a` | [L'explication](#lexplication-sur-a) d'une IA, à la place du diff. Elle ne demande rien d'elle-même |
| `r` | La relecture par IA, dans le même panneau que `a`. Rien ne part avant `↵` |
| `?` | Les touches de la relecture. N'importe quelle touche les ferme, et ne fait rien d'autre |
| `esc`, ou `q` | Ferme la fenêtre |

- **Une ligne plus longue que sa colonne finit par `…`.** `u` montre une seule colonne, deux fois plus large, et `D`
  ouvre votre propre outil de diff. L'aide de la fenêtre (`?`) ne le dit pas encore : c'est une limite connue de la
  0.34.0.
- **Pendant que vous écrivez une remarque :** chaque touche est une lettre, `retour arrière` efface, `↵` garde le
  brouillon, `esc` revient et le brouillon reste. `↵` sur un texte vide retire une remarque qui était là.
- **Avant l'envoi des remarques :** `↑` `↓` ou `1` à `3` choisissent (les envoyer, ajouter d'abord un mot sur tout le
  changement, pas encore), `↵` fait ce qui est choisi, `page bas` montre la suite de la demande, `esc` pas encore.
  Seul `↵` sur le premier choix envoie.
- **La fin d'une relecture, sur `d` :** `↑` `↓` ou `1` à `3` choisissent, `↵` fait ce qui est choisi, `esc` pas encore.
  Les fichiers qui ne sont pas lus y sont nommés, et ne bloquent rien. Fusionner de là demande la même confirmation que
  `m` sur un travail ouvert : `y` fusionne, `esc` annule.
- **Toute la demande, sur `v` :** `j` `k`, `page haut` et `page bas` font défiler, `g` revient en haut, `y` copie la
  demande, toute autre touche ferme.

### L'explication, sur a

[Ce qu'est l'explication, et ce qu'elle envoie](../guides/ai-review.md#lexplication-dun-changement).

Avant de la demander : `↑` `↓` ou `1` à `3` choisissent (l'explication et la relecture en une passe, l'explication
seule, la relecture seule), chacune avec son coût, `↵` demande, `esc` revient au diff. Rien ne part avant `↵`. Pendant
qu'elle s'écrit : `esc` revient au diff et l'écriture continue, `ctrl+x` l'arrête. Une fois écrite :

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Un endroit à regarder d'abord. Sur le parcours, une de ses étapes |
| `↵` | Ouvre cette ligne dans le diff |
| `←` `→`, `h` `l`, ou `tab` `maj+tab` | Le texte, les parties touchées, le parcours |
| `page haut` `page bas` | Un écran |
| `y` | Copie les dessins en texte Mermaid |
| `a` | Redemande : les trois choix et leur coût, d'abord |
| `esc`, ou `q` | Revient au diff |

Dans le dessin des parties, le mot d'une flèche peut être coupé, et une partie qui n'est pas touchée mais dépend d'une
partie touchée n'est pas dessinée : ce sont des limites connues de la 0.34.0.

## Les actions d'une mission

Dans l'arbre, `+` sur une mission montre ses actions : ce qu'elle a à faire.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓` | Choisit une action |
| `↵` | Ouvre la conversation de son agent |
| `o` | Ouvre tout le résultat de l'action |
| `a` | Demande une action de plus, ou la première |
| `s` | Lance l'action sous le curseur |
| `V` | La version que la mission prépare, et son numéro |
| `y` | Clôt la mission, une fois sa version sortie |
| `w` | Écrit à l'agent |
| `esc` | Revient |

### Le résultat d'une action

Après `o`.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Fait défiler jusqu'à la suite |
| `1` à `9` | Choisit une action proposée |
| `↵` | Lance celle qui est choisie |
| `e` | Change son modèle et son niveau d'effort : `←` `→` ou `h` `l` une autre valeur, `tab` l'autre ligne, `↵` c'est fait |
| `a` | Demande autre chose |
| `o` | Ouvre la conversation de l'agent |
| `i` | Ouvre la conversation de l'agent, pour y écrire |
| `d` `m` `r` `f` `w` | Ses changements, la fusion, une relecture, une correction, un message à l'agent |
| `c` | Clôt la mission |
| `n` `N` | Ferme ceci et va à qui attend |
| `esc`, ou `q` | Plus tard |

Pour ajouter une action, un numéro ou un nom : tapez, `tab` ou `↓` passe à la ligne suivante, `↵` envoie, `ctrl+u`
efface, `esc` annule. Une version prête demande confirmation avant d'être publiée : `y` la publie, `esc` attend.

## Ce qu'un agent a lancé, sur O

Les commandes que l'agent sélectionné a lancées, et ce qu'écrit celle qui est choisie, en direct. La fenêtre
s'appelle `launched by` suivi du nom de l'agent. Sa liste est en haut, chaque ligne avec son état, comme `✗ 2 min`.
En dessous viennent la commande telle qu'elle a été tapée, comment elle a fini et quand elle a écrit pour la
dernière fois, puis ce qu'elle écrit.

| Touche | Ce qu'elle fait |
| --- | --- |
| `tab`, `→` ou `l` | La commande suivante |
| `maj+tab`, `←` ou `h` | La précédente |
| `↑` `↓`, ou `k` `j` | Remonte dans le texte, ligne par ligne |
| `page haut` `page bas`, `u` `d`, ou `espace` | Une page |
| `g`, ou `début` | Le début |
| `G`, ou `fin` | De nouveau la fin |
| `v` `V` | Sélectionne : par caractères, par lignes |
| `o`, ou `↵` | Ouvre la conversation de l'agent |
| `esc`, ou `q` | Revient |

### Pendant une sélection

| Touche | Ce qu'elle fait |
| --- | --- |
| `h` `j` `k` `l`, `w` `b`, ou `←` `↓` `↑` `→` | Se déplacer |
| `e`, `0` `$`, `{` `}`, `g` `G`, `ctrl+u` `ctrl+d`, `page haut` `page bas`, `début`, `fin` | Se déplacer plus loin |
| `o` | L'autre bout de la sélection |
| `v` `V` | Une autre sorte de sélection |
| `y` | Copie |
| `esc` | Quitte la sélection |

## Le Journal et History, sur J et H

Le Journal, c'est ce qui s'est passé. History, ce sont les missions closes, une ligne chacune, avec leur résultat.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `g` `G` | La première ligne, la dernière |
| `ctrl+d` `ctrl+u` | Une demi-page |
| `/` | Cherche une ligne : tapez, `↑` `↓` choisissent, `↵` garde, `ctrl+u` les montre toutes, `esc` comme avant |
| `↵` | Journal : toute la ligne. History : tout le résultat |
| `y` | History : copie le lien |
| `c` | History : reprend ce que la mission a laissé |
| `esc`, ou `q` | Revient à l'arbre |

Un chiffre ne choisit rien dans ces listes. Sur une ligne ouverte : `↑` `↓` font défiler, `g` `G` vont aux bouts,
`ctrl+d` `ctrl+u` avancent d'une demi-page, `y` copie le lien (History), et `esc`, `↵` ou `q` reviennent à la liste.

La ligne de History dit encore `not proven to be in its base` (pas prouvé dans sa base) pour une copie gardée pour une
autre raison : Worktrees dit la vraie raison. C'est une limite connue.

## Worktrees

Un worktree est la copie d'un projet dans laquelle un agent travaille.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `g` `G` | La première ligne, la dernière |
| `ctrl+d` `ctrl+u` | Se déplacer plus vite |
| `←` `→`, ou `h` `l` | Replie ou déplie un groupe |
| `↵` | Ouvre la ligne, avec tout ce que volee sait. Sur un groupe : le déplie |
| `/` | Cherche une ligne, comme dans le Journal |
| `d` | Montre les changements de cette copie |
| `e`, ou `E` | Ouvre la copie dans votre éditeur |
| `c`, puis `y` | Supprime la copie |
| `C`, puis `y` | Supprime toutes celles qui peuvent partir |
| `s`, puis `y` | Met de côté le travail que personne n'a repris. Sa branche reste |
| `z`, puis `y` | Supprime ce que ses compilations ont produit |
| `Z`, puis `y` | Supprime les compilations de toutes les copies où il n'y a pas d'agent |
| `p` | Montre ce qui [prépare](#préparer) son projet |
| `esc`, ou `q` | Revient à l'arbre |

Sur une ligne ouverte, ses lettres agissent aussi. La raison d'une ligne est coupée dès que le poids du dossier est
affiché : `c` la dit en entier. Sous 90 colonnes, `not committed` décale la raison pour laquelle une copie reste. Ce sont
deux limites connues de la 0.34.0.

## Projects, sur P

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Choisit |
| `Z` | [Ignore le projet](#ignorer-un-projet). Demande confirmation : `y` ignore, `esc` annule |
| `z` | Le fait revenir |
| `esc`, `q` ou `P` | Ferme la fenêtre |

## Le menu, sur espace

Des mots, chacun avec son aide : ce qui crée, classe, clôt, arrête ou change l'interface. Une lettre entre dans un
groupe ou fait ce que dit le mot, `retour arrière` revient d'un pas, `esc` ferme. Un mot n'est dans le menu que quand
il peut se faire maintenant.

| Touches | Mot | Ce qu'il fait |
| --- | --- | --- |
| `espace a l` | *new lead* | Une session à qui vous parlez |
| `espace a w` | *new mission* | Dites quoi : un seul agent fait tout |
| `espace a m` | *coordinated* | Son [coordinateur](../guides/roles.md) lance plusieurs agents |
| `espace a s` | *write to it* | Écrit à l'agent sans l'ouvrir, comme `w` |
| `espace a r` | *resume…* | Reprend ceux qu'un redémarrage ou une coupure a arrêtés, comme `A` |
| `espace a a` | *link…* | Met l'agent sélectionné sous un lead, comme `L` |
| `espace a u` | *unlink* | Le remet seul |
| `espace a f` | *fresh conversation* | Pour un lead devenu lourd, ou pour revenir à sa conversation d'avant. Demande confirmation |
| `espace a t` | *tell its role* | Lui dit son rôle maintenant, quand cela attend |
| `espace a h` | *send held reports* | Envoie maintenant les comptes rendus que volee retient pour lui. Cela réveille l'agent |
| `espace a p` | *prepare* | Ce qui est lancé d'abord dans une nouvelle copie |
| `espace a n` | *another name* | Un autre nom pour sa mission, ou pour un lead |
| `espace a c` | *close mission* | Son coordinateur est prévenu. Demande confirmation |
| `espace a z` | *set aside* | Le travail que personne n'a repris ; sa branche reste. Sur une mission finie : toutes les missions finies. Demande confirmation |
| `espace a k` | *end agent* | Demande d'abord, jamais en tapant dans sa session |
| `espace g d` | *changes* | Le diff par rapport à sa base |
| `espace g r` | *review* | La relecture par IA |
| `espace g f` | *fix* | Demande une correction |
| `espace g m` | *merge* | Demande confirmation, puis fusionne ce que vous avez lu |
| `espace o` | *open* | Tout ce que volee sait de l'agent |
| `espace u s` | *setup* | Ce que volee a trouvé, et vos projets |
| `espace u t` | *theme* | Choisir un thème, montré quand vous passez dessus |
| `espace u n` | *sound* | Quel son, à quel volume, et l'écouter |
| `espace u b` | *birds* | Après combien de temps ils viennent |
| `espace u d` | *demo* | L'interface avec des agents inventés |
| `espace ,` | *settings* | Les réglages de volee, comme `,` |
| `espace S` | *its settings* | Les réglages de l'agent sélectionné, comme `S` |
| `espace k` | *keys* | Toutes les touches de cet écran, comme `?` |
| `espace M` | *Messages* | Qui vous attend, et de quoi répondre |
| `espace R` | *To review* | Le travail fini, une ligne par travail |
| `espace J` | *Journal* | Ce qui s'est passé, le plus récent d'abord |
| `espace W` | *Worktrees* | Ce que pèse chaque copie, et de quoi ranger |
| `espace H` | *History* | Les missions closes, et leur résultat |
| `espace v` | *tree or list* | Les mêmes agents, en liste |
| `espace /` | *filter* | Qui l'arbre montre, comme `/` |
| `espace q` | *quit* | Le daemon continue |

## Les réglages de volee, sur la virgule

`,` les ouvre depuis tous les écrans, une conversation comprise.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Passe à un autre réglage |
| `←` `→`, `h` `l`, ou `espace` | Change le réglage, aussitôt |
| `y` | Confirme *the lead answers for me* (le lead répond pour moi), le seul réglage qui demande une confirmation. Toute autre touche : non |
| `r` | Retire votre choix : retour à ce que dit `config.lua`, ou à la valeur de départ. Sur la langue de l'IA : retour à la supposition |
| `↵` | Sur la langue de l'IA : tapez-la. Ensuite `↵` la garde, `retour arrière` efface, `esc` la laisse comme avant, et chaque lettre est du texte |
| `p` | Joue le son choisi sur cette ligne |
| `e` | Ouvre `config.lua` à la ligne de ce réglage. Sur vos consignes : le fichier |
| `tab` | Passe aux bonnes pratiques, puis de nouveau aux réglages |
| `esc`, `,` ou `q` | Ferme les réglages |

Une ligne que règle `config.lua` se change ici aussi : [votre choix l'emporte](settings.md#ce-que-vous-choisissez-dans-volee-lemporte), les deux valeurs sont
affichées, et `r` revient au fichier.

### Les bonnes pratiques

Après `tab`. [Ce que fait chaque pratique](../guides/good-practice.md).

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Passe à une autre ligne |
| `←` `→`, `h` `l`, ou `espace` | Change qui s'en occupe |
| `r` | Retire votre choix |
| `s` | Une autre portée : tout, un projet, une mission |
| `g` | Rend une pratique que vous avez fait taire |
| `tab` | Revient aux réglages de volee |
| `esc`, `,` ou `q` | Ferme les réglages |

La première ligne, `what volee does`, est votre position : `looks after`, `proposes`, `never`, ou `not chosen`.
En dessous, une ligne par pratique dit ce que volee en fait (`does it`, `at a launch`, `proposes`, `nothing`, et
`always` pour celle qui protège le travail) et d'où cela vient, comme `everything` ou `chosen here`. `s` change
aussi le titre : `FOR EVERYTHING`, puis le projet ou la mission de l'agent sélectionné.

- **La question des bonnes pratiques** s'ouvre une fois toute seule, à un moment calme : `↑` `↓` choisissent, `↵`
  garde, `esc` pas maintenant. Après `esc`, elle ne revient pas : ces réglages y répondent.
- **Un conseil**, sur `!` : `y` oui, `a` toujours, `n` pas maintenant, `esc` plus tard.
- **La langue de l'IA** est demandée une fois aussi, après une mise à jour, à un moment calme et jamais par-dessus une
  question qui attend : tapez-la, `↵` garde ce qui est écrit comme votre choix, `retour arrière` efface, `esc` garde la
  supposition. Chaque lettre y est du texte. Elle ne revient pas : la ligne *language of the AI* des réglages la change.

Sur un petit écran (80 colonnes, 24 lignes), la dernière phrase de deux lignes de cette page est coupée, avec un `…`
qui le dit : élargissez la fenêtre, ou lancez `volee practice`. Un conseil peut arriver une à deux minutes en retard
quand rien ne bouge à l'écran. Ce sont deux limites connues.

## Les réglages d'un agent, sur S

Son modèle, son niveau d'effort, ses autorisations, si le lead répond pour lui et, pour un lead ou un coordinateur,
son nom. Deux colonnes : `today` (aujourd'hui) et `to apply` (à appliquer). Rien ne change avant `↵`.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Passe à un autre réglage |
| `←` `→`, `h` `l`, ou `espace` | Change la valeur |
| `↵` | Garde le changement. Sur la ligne de son nom : un autre nom. Quand volee redemande : oui, quand même |
| `r` | Remet ce qu'il avait. Quand la lecture a échoué : relit |
| `x` | Annule le changement en route, ou abandonne un changement qui n'est plus là |
| `esc`, `S` ou `q` | Ferme les réglages |

## La conversation d'un agent

La conversation d'un agent, sur `↵`. Elle a deux modes, affichés en bas à gauche. La touche de retour est `ctrl+q`,
sauf si [`view.back`](settings.md#view) en nomme une autre.

En NORMAL, les touches sont celles de volee :

| Touche | Ce qu'elle fait |
| --- | --- |
| `i`, ou `a` | Écrit à l'agent : c'est INSERT |
| `↑` `↓`, ou `k` `j` | Parcourt ce que l'agent a écrit avant |
| `ctrl+d` `ctrl+u`, ou `page bas` `page haut` | Parcourt la conversation par demi-écran |
| `n`, `N` ou `M` | Ce qui vous attend ailleurs, dans une fenêtre par-dessus celle-ci |
| `d` | Montre les changements de son travail |
| `O` | Ouvre [ce qu'il a lancé](#ce-quun-agent-a-lancé-sur-o), et ce que cela écrit |
| `x` | Indique que l'agent ne vous attend pas, quand ce n'était qu'une supposition de volee |
| `S` | Ouvre [ses réglages](#les-réglages-dun-agent-sur-s) |
| `,` | Ouvre [les réglages de volee](#les-réglages-de-volee-sur-la-virgule) |
| `]` `[` | L'agent suivant, le précédent |
| `f` | Tout l'écran, ou une fenêtre : volee s'en souvient |
| `u` | Annule votre dernière réponse, pendant les 5 secondes qui suivent |
| `?` | Montre ces touches |
| `q`, `esc` ou `ctrl+q` | Ferme la conversation. L'agent continue |

Toute autre lettre ne va à personne, et volee le dit. Une touche qui ne marche que dans l'arbre le dit aussi : `esc` y
revient.

En INSERT, chaque touche va à l'agent, sauf la touche de retour : `ctrl+q` arrête d'écrire, et une deuxième fois ferme.
Tant que la pastille rouge est affichée, `F2` ouvre ce qui vous attend ailleurs
([`view.requests`](settings.md#view) nomme une autre touche).

:::caution
En INSERT, `esc` et `ctrl+c` vont à l'agent : elles l'interrompent. Pour arrêter d'écrire, tapez `ctrl+q`.
:::

Ce qui vous attend, par-dessus une conversation, a les touches de [Messages](#messages-sur-m).

Quand l'agent est parti, ou qu'on ne peut pas le joindre : `↵` ou `esc` reviennent, et `r` réessaie. S'il est parti
pendant que vous écriviez, votre texte reste pour être copié : `esc` ferme, et le texte part avec.

## Les petites fenêtres

Une fenêtre qui demande avant d'agir :

| Fenêtre | Oui | Non |
| --- | --- | --- |
| Fusionner, supprimer, mettre de côté, libérer de la place, ignorer, arrêter un agent | `y` | `esc` |
| Clore une mission | `↵` | `esc` |
| Clore toutes les missions finies | `y` | `esc` |
| Publier une version | `y` | `esc` attend |
| Une conversation neuve | `y` | Toute autre touche |

`n` n'y répond à rien : `y` confirme, `esc` annule.

### Écrire à un agent

`w`, ou `i` dans Messages. Une demande de correction (`f`) a les mêmes touches.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↵` | Envoie le texte |
| `maj+entrée`, `alt+entrée` ou `ctrl+j` | Va à la ligne, dans un message à un agent |
| `ctrl+u` | Efface le texte |
| `ctrl+r` | Reprend votre dernier message à cet agent, tant que volee le tient encore ou s'il n'est pas arrivé |
| `esc` | Ferme la fenêtre. Un message que vous n'avez pas envoyé est gardé |

### Un nouveau lead ou une nouvelle mission

La fenêtre de `espace a l`, `espace a w` et `espace a m`.

| Touche | Ce qu'elle fait |
| --- | --- |
| `tab`, ou `↓` | Le champ suivant. Sur un chemin : le complète d'abord. Sur un nom déjà pris : prend celui qui est proposé |
| `maj+tab`, ou `↑` | Le champ précédent. Sur un chemin avec des propositions : en choisit une |
| `←` `→` | Change le choix : le projet, le modèle, le niveau d'effort |
| `espace` | Coche un projet, ou une case |
| `d` | Sur le modèle ou le niveau d'effort : garde le vôtre, ou suit la tâche |
| `ctrl+o` | Montre toute la commande. `esc` revient aux champs |
| `ctrl+n` | Sous `SAME SUBJECT` : ouvre une autre mission, ou rejoint finalement celle qui est ouverte |
| `↑` `↓`, ou `1` à `9` | Sous `NOT SURE` : dit si c'est le même sujet. `↵` y va d'abord |
| `↵` | Lance l'agent. Sur un chemin tapé pour une mission : l'ajoute |
| `esc` | Ferme la fenêtre, sans rien lancer |

### Relier

La fenêtre de `L`.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, `k` `j`, ou `1` à `9` | Choisit un rôle |
| `↵` | Relie la session. Une nouvelle mission demande d'abord son nom : lettres, chiffres, `.` `_` `-` |
| `t` | Dit tout de suite son rôle à la session, quand cela attend |
| `esc` | Ne change rien |

### Reprendre

La fenêtre de `A`.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `g` `G` | Le premier agent, le dernier |
| `↵` | Reprend cet agent |
| `a`, puis `y` | Les reprend tous, sauf ceux que vous avez peut-être arrêtés vous-même |
| `x` | Retire l'agent de la liste |
| `esc`, ou `q` | Ferme la fenêtre |

### Le filtre

La fenêtre de `/` : tapez ce que vous cherchez, `↑` `↓` choisissent, `↵` garde, `esc` laisse comme avant.

### Préparer

`espace a p`, ou `p` dans Worktrees : ce qui est lancé dans une nouvelle copie d'un projet.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Parcourt les commandes qui seraient lancées |
| `g` `G` | Va au début du texte, à la fin |
| `y` | Accepte ces commandes, une fois que tout a été affiché |
| `i` | Ajoute ou retire les scripts que les paquets lancent pendant leur installation |
| `e` | Vous laisse écrire les commandes vous-même : `↵` c'est fait, `ctrl+j` va à la ligne, `ctrl+u` efface |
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

### Clore une mission

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓` | Passe à une autre des copies qui seraient supprimées |
| `tab` `maj+tab` | Supprime cette copie avec ses fichiers, ou la garde |
| `↵` | Clôt la mission |
| `esc` | Ne change rien |

Le texte est la ligne gardée avec la mission.

### Votre outil de diff

Sur un travail en cours, `d` vous laisse choisir ce qui montre les changements, quand `config.lua` ne nomme aucun outil
de diff et que `lazygit` est installé.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, `k` `j`, ou `tab` | Choisit entre l'affichage de volee et `lazygit` |
| `↵` | Ouvre l'outil choisi |
| `esc`, `q` ou `d` | Ferme la fenêtre |

Les touches sont ensuite celles de l'outil : `q` le quitte, `esc` non. S'il ne répond plus, `ctrl+q` deux fois l'arrête
sans rien enregistrer.

### Les thèmes

`espace u t`.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Passe à un autre thème, montré aussitôt |
| `g` `G` | Le premier thème, le dernier |
| `b` | Prend le fond du thème, ou celui de votre terminal |
| `↵` | Garde ce thème |
| `esc`, ou `q` | Revient au thème d'avant |

### Le son

`espace u n`.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Passe à une autre ligne |
| `←` `→`, ou `h` `l` | Change le volume, ou le son |
| `espace` | Active ou désactive |
| `p`, ou `t` | Joue le son |
| `↵` | Garde le réglage |
| `esc`, ou `q` | Ne change rien |

### Quand les oiseaux viennent

`espace u b` : `↑` `↓` choisissent, `b` les montre maintenant, `↵` garde, `esc` revient.

## Les oiseaux

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓` `←` `→`, ou `k` `j` `h` `l` | Passe à un autre oiseau |
| `↵` | Ouvre son agent |
| `i` | Ouvre son agent, pour y écrire |
| `p`, ou `maj+entrée` | Va à l'agent dans votre multiplexeur |
| `m` | Montre tout le message de sa bulle |
| `n`, ou `N` | Ce qui vous attend, un avis demandé aussi |
| `u` | Annule votre dernière réponse, pendant les 5 secondes qui suivent |
| `r` | [Le film](../guides/birds.md#voir-ce-que-vous-avez-manqué) de ce qui s'est passé, *FILM* à l'écran |
| `+` `-` | Allonge ou raccourcit la durée du film |
| `f` | Change de plumage |
| `x` | Change la façon de les dessiner |
| `,` | Ouvre les réglages de volee |
| `S` | Ouvre les réglages de l'agent sélectionné |
| `?` | Montre ces touches |
| `b`, `esc` ou `q` | Revient en arrière |

Dans le film, `espace` met en pause, `←` `→` ou `h` `l` vont au moment d'avant ou d'après, `0` recommence, `↵` ouvre
l'agent ou le message du moment, et `esc` ou `q` le quittent.

Quand les oiseaux sont venus tout seuls, n'importe quelle touche fait revenir volee.

## Le premier démarrage

Il s'ouvre au premier lancement, et `espace u s` l'ouvre de nouveau.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↵` | Continue, ou accepte ce que montre l'écran : la dernière ligne dit quoi |
| `y` | Accepte, là où l'écran le demande |
| `espace` | Coche ou décoche la ligne |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `←` | Revient à l'écran précédent |
| `c` | Regarde de nouveau votre machine |
| `D` | Essaie volee avec des agents inventés |
| `esc` | Passe, ou ferme cet écran. Vous y revenez avec `espace u s` |
| `q` | Quitte volee |

Seulement sur une étape :

| Étape | Touche | Ce qu'elle fait |
| --- | --- | --- |
| La langue de l'IA | une lettre | L'écrit : aucune lettre n'est un raccourci là |
| La langue de l'IA | `↵` | Garde ce qui est écrit comme votre choix |
| La langue de l'IA | `retour arrière` | Efface |
| La langue de l'IA | `esc` | Passe cette étape : la supposition reste une supposition |
| La langue de l'IA | `ctrl+c` | Quitte volee : `q` est une lettre là |
| Ce qu'il a trouvé | `←` | Revient à la langue de l'IA, quand elle a été demandée |
| Les couleurs de volee | `↑` `↓` | Regarde un thème |
| Les couleurs de volee | `b` | Prend le fond du thème, ou celui de votre terminal |
| Les couleurs de volee, les bonnes pratiques | `↵` | Garde |
| Vos choix | `o` | Montre les fichiers que volee écrirait |
| Vos choix | `↵` | Écrit ce qui est coché. Demande confirmation : `y` oui, toute autre touche non |
| Le choix de votre IA | `↵` | Ouvre sa session, ou la relance |
| Le choix de votre IA | `t` | Ouvre Claude Code là, quand il demande si vous faites confiance au dossier |
| Le choix de votre IA | `m` | Vous laisse choisir vos projets vous-même, sans IA |
| Votre IA travaille | `↵` | Retourne dans la session, ou montre le résultat maintenant |
| Votre IA travaille | `n` | Montre le résultat maintenant |
| Vos projets | `Z` | Ignore un projet |
| Vos projets | `↵` | Valide |
| Vos sessions | `←` `→` | Change son rôle |
| Vos sessions | `tab` | Choisit pour quel lead ou quelle mission elle travaille |
| Vos sessions | `e` `m` | Pour un lead : son nom, son modèle |
| Vos sessions | `↵` | Applique tout |
| Tout est prêt | `↵` | Va dans volee |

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

Pour sélectionner comme le fait votre terminal, gardez `maj` appuyée dans la plupart des terminaux, ou `option` dans iTerm2. Le
réglage [`mouse`](settings.md#en-haut-du-fichier) rend la souris à votre terminal, ou change la façon de copier de volee.

---
title: Les touches
description: Toutes les touches de volee, écran par écran.
---

Quatre touches suffisent pour commencer. Les autres sont ici quand vous les cherchez, et `?` montre celles de l'écran où
vous êtes.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↵` | Ouvre un agent, pour le lire. Là, `i` lui écrit |
| `M` | Ouvre Messages, où vous répondez aux agents qui vous attendent |
| `L` | Met une session que vous avez lancée vous-même sous un lead ou dans une mission |
| `espace` | Ouvre le menu : tout ce qui crée, clôt ou met fin |

Une majuscule se tape avec `maj` : `M`, c'est `maj` et m. `l` et `L` font des choses différentes. `espace a w` veut dire une
touche après l'autre.

Ce qui vient d'apparaître ne prend aucune touche pendant un instant, pour qu'une touche destinée à autre chose n'y réponde
pas.

## L'arbre et la liste

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓` `←` `→`, ou `k` `j` `h` `l` | Se déplacer |
| `g` `G` | Le premier, le dernier |
| `n` `N` | Le suivant, ou le précédent, de ceux qui vous attendent |
| `↵` | Ouvre la conversation de l'agent, pour la lire |
| `i` | L'ouvre, pour écrire |
| `p`, ou `maj+entrée` | Va à l'agent [dans votre multiplexeur](multiplexers.md) |
| `o` | Ouvre ce qui compte maintenant : sa demande, son travail fini, ou sa carte |
| `w` | Écrit à l'agent, sans l'ouvrir |
| `M` `J` `W` | Ouvre ou ferme Messages, le Journal, Worktrees |
| `b` | Ouvre [les oiseaux](#les-oiseaux) |
| `v` | L'arbre en liste, et inversement |
| `+` `-` | Plus près, ou plus loin |
| `0` | Laisse volee choisir la distance |
| `/` | Ne montre que certains agents |
| `.` | Montre ou cache ceux qui sont terminés |
| `tab` `maj+tab` | La liste de gauche, et retour |
| `L` | [Relie](../guides/work-with-a-lead.md#mettre-vos-propres-sessions-sous-ses-ordres) la session à un lead ou à une mission |
| `A` | Montre les agents coupés, pour les reprendre |
| `x` | Dit qu'il ne vous attend pas, quand volee l'a seulement deviné |
| `Z` | [Ignore tout un projet](#ignorer-un-projet). `P` montre ceux que vous ignorez |
| `P` | Liste vos projets : là, `Z` en ignore un et `z` le fait revenir |
| `u` | Reprend votre dernière réponse, pendant 5 secondes |
| `d` `r` `f` `m` | [Un travail fini](#un-travail-fini) : les changements, une relecture, une correction, la fusion |
| `e` `E` | Ouvre le dossier de l'agent dans votre éditeur |
| `espace` | [Le menu](#menu) |
| `,` | [Les réglages](#les-réglages) |
| `?` | Ces touches |
| `esc` | Ferme la fenêtre, efface le filtre, ou s'éloigne |
| `q` | Ferme la fenêtre. Dans l'arbre, quitte |
| `ctrl+c` | Quitte |

Quitter volee ne met fin à aucun de vos agents.

### Ignorer un projet

volee cache alors ses sessions, et **ne retient aucune de leurs demandes** : leurs autorisations et leurs questions ne sont
posées que dans leur propre terminal. Cela vaut aussi pour les copies du projet, jusqu'à ce que vous le fassiez revenir.

## Menu

`espace` l'ouvre. Chaque lettre dit ce qu'elle fait avant que vous la tapiez, et `retour arrière` revient d'un pas.

| Touche | Ce qu'elle fait |
| --- | --- |
| `espace a l` | Nouveau lead |
| `espace a w` | Nouvelle mission, avec un seul agent |
| `espace a m` | Nouvelle mission, avec un coordinateur |
| `espace a s` | Écrit à l'agent, comme `w` |
| `espace a r` | Reprend ceux qui ont été coupés, comme `A` |
| `espace a a` | Relie la session, comme `L` |
| `espace a u` | Lui retire son rôle |
| `espace a t` | Lui dit son rôle maintenant |
| `espace a p` | Ce qui [prépare les copies](#préparer-un-projet) de son projet |
| `espace a n` | Donne un autre nom à la mission |
| `espace a c` | Clôt la mission |
| `espace a z` | Met de côté le travail que personne n'a pris, ou range toutes les missions finies |
| `espace a k` | Met fin à l'agent, après une question |
| `espace g d` `espace g r` `espace g f` `espace g m` | Les changements, une relecture, une correction, la fusion |
| `espace o` | Tout ce que volee sait de l'agent |
| `espace u s` | La mise en place : ce que volee a trouvé, et vos projets |
| `espace u t` | Le thème |
| `espace u n` | Le son |
| `espace u b` | Quand les oiseaux viennent |
| `espace u d` | La démo |
| `espace ,` | Les réglages, comme `,` |
| `espace k` | Les touches, comme `?` |
| `espace M` `espace J` `espace W` | Messages, le Journal, Worktrees |
| `espace v` | L'arbre en liste, et inversement |
| `espace /` | Ne montre que certains agents |
| `espace q` | Quitte |

## Conversation

En NORMAL, les touches sont à volee. En INSERT, toutes les touches vont à l'agent.

| Touche | Ce qu'elle fait |
| --- | --- |
| `i`, ou `a` | NORMAL : écrire, c'est-à-dire INSERT |
| `ctrl+q` | INSERT : arrête d'écrire. NORMAL : ferme. [Vous pouvez la changer](settings.md#view) |
| `j` `k`, ou `↓` `↑` | NORMAL : parcourt ce qu'il a écrit avant |
| `ctrl+d` `ctrl+u`, ou `page bas` `page haut` | NORMAL : pareil, par demi-écran |
| `n`, `N` ou `M` | NORMAL : ce qui vous attend ailleurs |
| `d` | NORMAL : les changements de son travail |
| `,` | NORMAL : [ses réglages](#les-réglages-dun-agent) |
| `]` `[` | NORMAL : l'agent suivant, le précédent |
| `f` | NORMAL : tout l'écran, ou une fenêtre |
| `u` | NORMAL : reprend votre dernière réponse |
| `?` | NORMAL : ces touches |
| `q`, ou `esc` | NORMAL : ferme. L'agent continue |

:::caution
En INSERT, `esc` et `ctrl+c` sont à l'agent : elles l'interrompent. Prenez `ctrl+q` pour arrêter d'écrire.
:::

Quand l'agent est parti, `esc` ferme, et `r` essaie de nouveau de le joindre.

## Messages : For you (pour vous)

| Touche | Ce qu'elle fait |
| --- | --- |
| `1` à `9` | Choisit une réponse |
| `↑` `↓`, ou `k` `j` | Va à la réponse du dessus ou du dessous |
| `espace` | La coche, quand vous pouvez en choisir plusieurs |
| `↵` | Envoie ce qui est choisi. Si rien n'est choisi, n'envoie rien |
| `i` | Répond avec vos propres mots. Sur une autorisation : refuse, et dit pourquoi |
| `u` | Reprend la réponse, pendant 5 secondes |
| `←` `→`, ou `h` `l` | Les autres questions de la même demande |
| `ctrl+d` `ctrl+u`, ou `page bas` `page haut` | Fait défiler ce qui est long |
| `c` | Montre ou cache ce que l'agent a dit juste avant |
| `o` | Ouvre sa conversation |
| `e` | Sur un avis : ouvre ce qu'il vous montre |
| `x` | Met de côté un avis ou une supposition |
| `n` `N` | La demande suivante, la précédente |
| `tab` | Va à [Between agents](#messages--between-agents-entre-agents) |
| `esc`, ou `q` | Ferme |

`y`, `a` et `t` choisissent *allow* (autoriser), *always allow* (toujours autoriser) et *answer in the terminal* (répondre
dans le terminal), là où ces choix sont proposés. Elles n'envoient rien : c'est `↵` qui envoie.

## Messages : Between agents (entre agents)

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `g` `G` | Le premier, le dernier |
| `ctrl+d` `ctrl+u` | Se déplacer plus vite |
| `↵` | Déplie une action. Sur un message, ouvre toute la conversation |
| `i` | Écrit à celui qui a écrit le message |
| `←` `→`, ou `h` `l` | Dans une conversation : écrit à l'autre |
| `/` | Montre une seule mission, un seul agent, ou ce qui n'est pas arrivé |
| `o` | La carte de celui qui l'a écrit |
| `tab` | Revient à [For you](#messages--for-you-pour-vous) |
| `esc`, ou `q` | Ferme la conversation, puis le filtre, puis la fenêtre |

## Un travail fini

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Va de fichier en fichier, puis fait défiler |
| `d` | Ouvre les changements |
| `r` | Demande une relecture |
| `f` | Demande une correction à l'agent |
| `m`, puis `y` | Fusionne |
| `R` | Change le niveau de risque |
| `e` | Ouvre le fichier dans votre éditeur |
| `E` | Ouvre tout le dossier dans votre éditeur |
| `↵` | Ouvre la conversation |
| `i` | L'ouvre, pour écrire |
| `esc`, ou `q` | Ferme |

Avec plusieurs éditeurs, une fenêtre les liste : `1` à `9` choisit.

## Les changements

`d` vous laisse choisir ce qui les montre.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, `k` `j`, ou `tab` | La vue de volee, ou `lazygit` |
| `↵` | L'ouvre |
| `esc`, `q` ou `d` | Ferme |

Les touches sont ensuite celles de l'outil, et `q` en sort. S'il ne répond pas, `ctrl+q` deux fois l'arrête.

## Les actions d'une mission

Sur une mission, `+` montre ses actions : ce qu'elle a à faire.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓` | Choisit une action |
| `s` | La lance |
| `o` | Ouvre son résultat en entier |
| `a` | En demande une de plus |
| `V` | La version qu'elle prépare, et sa publication |
| `y` | Clôt la mission, une fois sa version publiée |

Dans la fenêtre d'un résultat :

| Touche | Ce qu'elle fait |
| --- | --- |
| `1` à `9` | Choisit une action proposée |
| `↵` | La lance |
| `e` | Change son modèle et son niveau d'effort |
| `←` `→`, ou `h` `l` | Après `e` : une autre valeur. `tab` passe à l'autre ligne |
| `a` | Demande autre chose |
| `o` | Ouvre la conversation |
| `i` | L'ouvre, pour écrire |
| `d` `r` `f` `m` | Les changements, une relecture, une correction, la fusion |
| `w` | Écrit à l'agent, sans l'ouvrir |
| `c` | Clôt la mission |
| `n` | Le suivant qui vous attend |
| `j` `k` | Fait défiler |
| `esc`, ou `q` | Ferme |

## Worktrees

Un worktree est la copie d'un projet où travaille un agent.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `g` `G` | La première, la dernière |
| `ctrl+d` `ctrl+u` | Se déplacer plus vite |
| `←` `→`, ou `h` `l` | Plie ou déplie un groupe |
| `↵` | Ouvre la ligne, avec tout ce que volee sait |
| `/` | Cherche une ligne |
| `d` | Les changements qu'elle contient |
| `e`, ou `E` | L'ouvre dans votre éditeur |
| `c`, puis `y` | La supprime |
| `C`, puis `y` | Supprime toutes celles qui peuvent partir |
| `s`, puis `y` | Met de côté un travail que personne n'a pris. Sa branche reste |
| `z`, puis `y` | Supprime ce que ses compilations ont fabriqué |
| `Z`, puis `y` | Supprime les compilations de toutes celles où il n'y a pas d'agent |
| `p` | Ce qui [prépare](#préparer-un-projet) son projet |
| `esc`, ou `q` | Ferme |

Le Journal a les mêmes touches pour se déplacer, chercher et ouvrir une ligne.

## Un nouvel agent

La fenêtre de `espace a w`, `espace a m` et `espace a l`.

| Touche | Ce qu'elle fait |
| --- | --- |
| `tab` `maj+tab`, ou `↓` `↑` | Le champ suivant, le précédent |
| `←` `→` | Change le choix : le projet, le modèle, l'effort |
| `espace` | Coche un projet |
| `tab` | Sur un chemin : le complète. Sur un nom déjà pris : prend celui qui est proposé |
| `ctrl+o` | Montre tout le texte, quand il est long |
| `↵` | Lance l'agent |
| `esc` | Ferme, ne lance rien |

## Le texte

Là où vous écrivez un message, une correction ou une raison.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↵` | Envoie |
| `maj+entrée`, `alt+entrée` ou `ctrl+j` | Va à la ligne, dans un message à un agent |
| `ctrl+u` | Efface le texte |
| `ctrl+r` | Reprend votre dernier message à cet agent, s'il n'est pas parti |
| `esc` | Ferme. Un message que vous n'avez pas envoyé est gardé |

## Clore une mission

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓` | Une des copies qu'elle supprimerait |
| `tab` `maj+tab` | Supprime cette copie avec ses fichiers, ou la garde |
| `↵` | Clôt la mission |
| `esc` | Ne change rien |

Le texte est la ligne gardée avec la mission.

## Relier une session

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, `k` `j`, ou `1` à `9` | Choisit un rôle |
| `↵` | La relie. Pour une nouvelle mission, demande d'abord son nom |
| `t` | Dit maintenant son rôle à la session, quand cela attend |
| `esc` | Ne change rien |

## Reprendre des agents

La fenêtre de `A`.

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `g` `G` | Le premier, le dernier |
| `↵` | Reprend celui-ci |
| `a`, puis `y` | Reprend tous ceux dont volee est sûr que vous ne les avez pas arrêtés |
| `x` | Le retire de la liste |
| `esc`, ou `q` | Ferme |

## Préparer un projet

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Parcourt ce qui serait lancé |
| `g` `G` | Son début, sa fin |
| `y` | Accepte, une fois que tout a été affiché |
| `i` | Ajoute les scripts que les paquets lancent quand on les installe, ou les enlève |
| `e` | Vous laisse écrire les commandes vous-même |
| `1` à `9` | Copie ce fichier, ou non |
| `tab` `maj+tab`, puis `espace` | Pareil, pour les fichiers après le neuvième |
| `N` | Ne prépare jamais ce projet |
| `esc`, ou `q` | Ferme, n'accepte rien |

Sur un agent dont la préparation attend ou a échoué, `↵` ouvre une fenêtre :

| Touche | Ce qu'elle fait |
| --- | --- |
| `r` | Réessaie |
| `s` | Lance l'agent sans préparation |
| `x` | Renonce à l'agent |
| `c` | Arrête une préparation en cours |
| `y` | Montre ce qui a changé, pour l'accepter |

## Les réglages

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Une autre ligne |
| `←` `→`, `h` `l`, ou `espace` | La change, tout de suite |
| `y` | Confirme *the lead answers for me* (le lead répond pour moi), la seule qui demande |
| `r` | Revient à sa valeur de départ |
| `p` | Joue le son de la ligne |
| `e` | Ouvre `config.lua` à la ligne qui la règle |
| `tab` | Les réglages de l'agent où vous êtes |
| `esc`, `,` ou `q` | Ferme |

## Les réglages d'un agent

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Une autre ligne |
| `←` `→`, `h` `l`, ou `espace` | Une autre valeur |
| `↵` | Garde le changement |
| `r` | Oublie ce que vous avez choisi ici |
| `x` | Abandonne un changement qui attend |
| `tab` | Les réglages de volee |
| `esc`, `,` ou `q` | Ferme |

## Les thèmes

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Un autre thème, montré aussitôt |
| `g` `G` | Le premier, le dernier |
| `b` | Son fond, ou celui de votre terminal |
| `↵` | Le garde |
| `esc`, ou `q` | Revient au précédent |

## Le son

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓`, ou `k` `j` | Une autre ligne |
| `←` `→`, ou `h` `l` | Le volume, ou un autre son |
| `espace` | Active ou désactive |
| `p`, ou `t` | Le joue |
| `↵` | Le garde |
| `esc`, ou `q` | Ne change rien |

## Les oiseaux

| Touche | Ce qu'elle fait |
| --- | --- |
| `↑` `↓` `←` `→`, ou `k` `j` `h` `l` | Un autre oiseau |
| `↵` | Ouvre son agent |
| `i` | L'ouvre, pour écrire |
| `p`, ou `maj+entrée` | Va à lui dans votre multiplexeur |
| `m` | Le message entier de sa bulle |
| `n`, ou `N` | Ce qui vous attend |
| `u` | Reprend votre dernière réponse |
| `r` | [Le film](../guides/birds.md) de ce qui s'est passé |
| `+` `-` | Plus de temps dans le film, ou moins |
| `f` | D'autres plumes |
| `x` | Une autre façon de les dessiner |
| `,` | Les réglages |
| `?` | Ces touches |
| `b`, `esc` ou `q` | Revient |

Dans le film, `espace` met en pause, `←` `→` vont au moment d'avant ou d'après, `0` recommence, et `↵` ouvre l'agent ou le
message du moment.

## Le premier démarrage

| Touche | Ce qu'elle fait |
| --- | --- |
| `↵` | Continue, ou accepte ce que montre l'écran |
| `y` | Accepte, là où l'écran le demande |
| `espace` | Coche |
| `↑` `↓`, ou `k` `j` | Se déplacer |
| `←` | L'écran d'avant |
| `b` | Sur les couleurs : le fond du thème, ou celui de votre terminal |
| `D` | Essaie volee avec des agents inventés |
| `c` | Regarde de nouveau votre machine |
| `o` | Sur les choix : montre le fichier entier |
| `m` | Vous laisse choisir vos projets vous-même, sans IA |
| `Z` | Sur un projet : l'ignore |
| `←` `→` | Sur une session : son rôle |
| `tab` | Sur une session : pour quoi elle travaille |
| `m` `e` | Sur le lead : son modèle, son nom |
| `esc` | Ferme. Vous y revenez avec `espace u s` |
| `q` | Quitte |

Plus tard, sur le même écran :

| Touche | Ce qu'elle fait |
| --- | --- |
| `espace` | Ajoute le dossier où vous êtes |
| `x` | Oublie un projet |
| `s` | En cherche d'autres, avec une IA |
| `g` | Relie votre agent, quand il ne l'est pas |

## La souris

| Geste | Ce qu'il fait |
| --- | --- |
| Clic | Sélectionne. Un deuxième sur la même ligne l'ouvre |
| Molette | Se déplace, ou parcourt ce qu'un agent a écrit |
| Glisser | Sélectionne un texte et le copie |
| Double clic | Copie le mot. Un chemin ou une adresse web compte pour un mot |
| Triple clic | Copie toute la ligne |
| `ctrl`+clic, ou `alt`+clic | Ouvre l'adresse web sous le pointeur |

Pour sélectionner comme le fait votre terminal, gardez `maj` appuyée dans la plupart d'entre eux, ou `option` dans iTerm2. Le
réglage [`mouse`](settings.md#en-haut-du-fichier) rend la souris à votre terminal, ou change la façon de copier de volee.

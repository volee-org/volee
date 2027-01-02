---
title: Les signes et les mots
description: Ce que chaque signe et chaque mot de l'écran de volee dit d'un agent, de ses assistants et de son travail.
---

Vous voyez un signe ou un mot à côté d'un agent, et vous vous demandez ce qu'il veut dire. Cherchez-le ici.

## L'état d'un agent

Un seul tableau pour les deux écrans : l'arbre de vos agents, et [les oiseaux](../guides/birds.md).

| Sur l'arbre | Ce que cela veut dire | Son oiseau | Vous |
| --- | --- | --- | --- |
| `◉` rouge, *permission* | Il demande à lancer quelque chose | ![](../../../../../public/birds/waiting.webp) [Rose vif, il appelle](../guides/birds.md#il-vous-attend) | [Autorisez ou refusez](../guides/answer-an-agent.md#autoriser-ou-refuser-une-commande) |
| `◉` rouge, *question* | Il vous a demandé quelque chose | Rose vif, il appelle | [Répondez](../guides/answer-an-agent.md#répondre-à-une-question) |
| `◉` rouge, *waits for you* (vous attend) | Il a dit qu'il ne peut pas continuer sans vous, ou autre chose vous attend dans son terminal | Rose vif, il appelle | Ouvrez sa conversation |
| `◉` rouge, *seems to wait* (semble attendre) | Il a fini son tour par des mots qui semblent vous attendre. [C'est une supposition](../guides/answer-an-agent.md) | Rose vif, il appelle | Regardez |
| `✗` rouge, *failed* (échec) | Une erreur a interrompu son tour | ![](../../../../../public/birds/blocked.webp) [Plumes hérissées, un `!`](../guides/birds.md#il-est-bloqué) | Allez voir |
| `◔` jaune, *waits for quota* (attend du quota) | Une limite d'usage a arrêté son tour. Quand la limite a été levée pendant que votre machine dormait, Claude Code attend une touche dans son terminal, et la carte dit qu'il vous attend | ![](../../../../../public/birds/awake.webp) [Il est posé, éveillé](../guides/birds.md#éveillé-et-rien-ne-vous-est-demandé) | Rien |
| `!` jaune, *stuck* (coincé) | Il a dit que deux essais sur le même problème ont échoué. Son action n'est pas faite | ![](../../../../../public/birds/awake.webp) [Il est posé, éveillé](../guides/birds.md#éveillé-et-rien-ne-vous-est-demandé) | [Lisez ce qu'il a essayé](../guides/good-practice.md#un-agent-coincé) |
| `◉` rouge, *interrupted* (interrompu) | Vous avez arrêté son tour après lui avoir dit quelque chose, et il n'a pas continué dans la minute. Aucun son : vous écrivez peut-être la suite | Rose vif, il appelle | Dites-lui de continuer, ou mettez la ligne de côté, dans Messages |
| `✓` vert, *finished* (fini) | Il a fini son tour et laissé des commits, ou donné le résultat de sa tâche sans commit | ![](../../../../../public/birds/to-read.webp) [Fier, près d'un œuf](../guides/birds.md#son-travail-est-à-lire) | [Lisez son travail](../guides/read-and-merge.md), ou sa réponse |
| `◉` jaune, *asked* (a demandé), et un nom | Il a posé une question à l'agent qui le dirige | ![](../../../../../public/birds/awake.webp) [Il est posé, éveillé](../guides/birds.md#éveillé-et-rien-ne-vous-est-demandé) | Rien. Après cinq minutes sans réponse, c'est à vous de répondre |
| `◉` rouge, *1 waits*, *2 wait* (1 attend, 2 attendent) | Il est au repos, et des agents sous ses ordres vous attendent | Il dort. Ceux qui attendent sont rose vif | Répondez-leur |
| `●` *working* (au travail) | Il travaille | ![](../../../../../public/birds/working.webp) [Il tisse son nid](../guides/birds.md#il-travaille) | Rien |
| `✓` gris, *merged* (fusionné) | Il est au repos, et son travail est fusionné | ![](../../../../../public/birds/merged.webp) [Fier, près d'une moitié de coquille](../guides/birds.md#son-travail-est-fusionné) | Rien |
| `○` *idle* (au repos) | Il est là, sans rien à faire | ![](../../../../../public/birds/resting.webp) [Il dort](../guides/birds.md#il-est-au-repos) | Rien |
| `◌` *ended* (terminé) | Sa session est terminée. `.` montre ou cache ces agents-là | Aucun. Un [lead](../guides/roles.md) qui dirige des agents, ou un agent d'une mission ouverte, garde son oiseau, endormi | Rien |

Tant que les animations sont actives, le `●` d'un agent au travail est une petite roue de points qui tourne.

**Une couleur ne parle jamais seule.** Le cadre d'une carte est rouge quand l'agent vous attend, jaune quand il
demande un avis, vert quand son travail est fini, et le mot ou le signe le dit toujours aussi. Sur une carte étroite,
le mot d'un agent qui vous attend passe avant son nom. Pour ne rien manquer, fiez-vous à la première ligne de l'écran
principal, ou à Messages (`M`, c'est-à-dire `maj` et `m`).

**Une mission dit *finished*, en vert, seulement quand plus personne n'y travaille.** Avant, elle a le signe du
travail : `1 finished · 1 working`, ou `3 at work` quand son [coordinateur](../guides/roles.md) a fini son propre tour. Une mission dont un
agent est coincé dit `! stuck`, et n'est pas un travail fini. Quand un coordinateur a quelque chose à lire pendant que
ses agents travaillent, la liste dit seulement `1 at work` : c'est une limite connue.

**Une ligne repliée de la liste dit ce qu'elle cache :** `+3` agents, `◉1` qui vous attend, `◐1` qui aimerait un
avis, `▷2` choses qui tournent.

Dans la liste de gauche, il n'y a que `◉`, `●` et, pour tout le reste, `○` : c'est le mot qui les distingue. Le mot est
plus court là où la place manque, comme `◔ quota`.

Un `◐` jaune à côté de l'état veut dire qu'il aimerait [votre avis](../guides/answer-an-agent.md#donner-votre-avis),
mais continue. Un `✉` veut dire qu'un message pour lui n'est pas encore arrivé ; en rouge, qu'un message n'a pas pu lui
être remis.

*to close* (à clore) dit que sa mission est finie : [rangez-la](../guides/tidy-up.md#clore-une-mission) quand vous voulez.

Pendant que volee [prépare sa copie](../guides/give-work.md#savoir-où-il-travaille), un agent n'a pas démarré :

| Mot | Ce qu'il veut dire |
| --- | --- |
| *preparing* (en préparation), ou *prep 6 s* | Les paquets s'installent |
| *needs your yes* (il faut votre accord), ou *your yes?* | Les commandes que vous aviez acceptées ont changé depuis. L'agent attend votre nouvel accord. `↵` montre ce qui a changé |
| *did not start* (n'a pas démarré), ou *no start* | Une commande a échoué. `↵` montre pourquoi, et ce que vous pouvez faire |

Le deuxième mot est celui d'une carte étroite.

## Ce qu'est une carte

C'est dit trois fois, et jamais par une couleur, qui reste à l'état et à l'agent.

| Carte | Signe et mot | Cadre, puis cadre une fois sélectionnée |
| --- | --- | --- |
| Un lead | `◆ LEAD` | Double, et la carte la plus large. Toujours double, dans la couleur de la sélection |
| Une mission | `▣ MISSION` | Simple, coins carrés. Épais |
| Un [worker](../guides/roles.md) | Aucun | Léger, coins arrondis. Épais |
| Une session seule | Aucun | Tirets, reliée à rien. Tirets épais |

Quand la carte est étroite, le mot part avant que le nom soit coupé, et le signe reste. Les mêmes signes précèdent les
noms dans la liste de gauche, dans la liste de tous les agents et sur la vue d'ensemble.

- **`Without a lead`** (sans lead) est le titre des missions qu'un lead ne dirige pas, sous les siennes. **`On their
  own`** (seules) est le titre des sessions que personne n'a lancées depuis volee. Rien ne les relie au tronc, exprès.
- **La tête de son oiseau** est au début de la première ligne d'une carte, dans les couleurs que l'agent a sur le
  chêne et dans Messages. Elle ne bouge jamais et ne dit rien de l'état. Elle n'est pas dessinée sans vraies
  couleurs, ni sur une carte trop étroite pour elle.
- **Quand la place manque**, les cartes raccourcissent ensemble, et la ligne la moins utile part d'abord : la courbe,
  puis le modèle. Ensuite les missions au repos deviennent une seule carte, celles qui se reposent depuis le plus
  longtemps d'abord. C'est seulement après que l'arbre défile. Le cadre compte les agents hors de vue, `▴ 2 more`
  au-dessus et `▾ 5 more` en dessous, et devient rouge quand certains vous attendent : `▾ 31 more · 1 waits`.
- **La carte d'une mission** porte les derniers mots de son coordinateur, et nomme les agents qui vous attendent.

## Ce qu'un agent a lancé

Ce qu'un agent fait tourner se lit sous sa carte et dans la liste : un assistant dans sa propre session, une
commande, quelque chose qu'il surveille, un programme qu'il a lancé et laissé tourner. Chacun a un nom clair (ce à quoi
sert la commande d'après l'agent, ou son programme et ce sur quoi il travaille) et dit depuis quand. Une commande que
l'agent attend est montrée aussi.

- **Trois lignes au plus** sous une carte. Ce qui n'a pas de ligne est compté sur le cadre de la carte : `▷4` qui
  tournent, `✗1` qui a échoué. [`O`](keys.md#ce-quun-agent-a-lancé-sur-o) ouvre le reste, et ce que chacun écrit.
- **Ce qui est terminé s'en va.** Un échec dit `failed, exit 2` et reste en rouge jusqu'à ce que l'agent lance autre
  chose ou finisse son tour.
- **`stopped`** est une commande que l'agent a arrêtée lui-même, et **`ended`** une commande dont rien n'a dit à volee
  comment elle a fini.
- **La commande telle qu'elle a été tapée** n'est montrée que dans une demande d'autorisation, et dans la fenêtre de
  `O`.

Le détail de l'agent (`o`) dit aussi ce qu'est chacun, et comment il a fini :

| Signe | Ce que c'est |
| --- | --- |
| `◇` | Un assistant : un agent dans sa propre session |
| `▷` | Une commande qu'il fait tourner |
| `◎` | Quelque chose qu'il surveille. Sa dernière ligne est affichée |
| `▫` | Un programme qu'il a lancé et laissé tourner |
| `✓`, `✗` | Comment il a fini |

Là, les derniers terminés restent cinq minutes, puis se replient en un compte, comme `3 finished`.

Sur une carte et dans la liste de tous les agents, le signe de ce qui tourne clignote entre sa forme vide et sa
forme pleine tant que les animations sont actives : `◇` `◆`, `▷` `▶`, `◎` `◉`, `▫` `▪`. C'est le même signe.

En zoom sur un agent (`+`), sa carte nomme chacun avec son genre, comme `command: Run all the tests` ou
`monitor: watch the migration`, puis compte ce qui est terminé sous `FINISHED` et dit ce que l'agent a fait en
dernier sous `LAST ACTIONS`. Elle dit aussi les dernières lignes de chaque commande et de chaque programme qui
tourne, trois chacun au plus, sous `LAST LINES` : la première chose qu'une carte laisse de côté quand la place
manque.

Après la flèche gauche dans une session qui n'a pas de rôle dans volee, la commande qu'elle a laissée en arrière-plan
continue, et volee ne la montre plus : c'est une limite connue.

## Une conversation plus ou moins pleine

Une carte dit à quel point la conversation de son agent est pleine, avec des nombres que volee a lus, jamais
supposés.

| Sur la carte | Ce que cela veut dire |
| --- | --- |
| *38%*, ou *ctx 38%* | La part de la fenêtre où Claude Code compacte la conversation de lui-même. Quand c'est désactivé, la part de toute la fenêtre du modèle |
| *152k* | Les tokens seuls : la fenêtre n'est pas connue. C'est le cas avant le premier appel d'outil d'une session, avec un Claude Code plus ancien que 2.1.345, et pour un modèle dont la documentation ne donne pas la fenêtre |
| *38% warm* (chaud) | La dernière réponse est plus récente que la durée de vie du cache des prompts |
| *38% cold* (froid) | Elle est plus ancienne : la prochaine demande réécrit toute la conversation |

Une carte a le nombre seul au bout d'une ligne, et une carte plus haute une ligne à part avec une jauge :
`ctx ▰▱▱▱▱▱▱▱▱▱▱▱ 12%`. Le panneau sous la liste de gauche et le détail de l'agent disent `ctx 48%`.

Le détail de l'agent (`o`) nomme la fenêtre et dit où elle a été lue : `stated by Claude Code`, `from your settings`
ou `Claude Code's default`. La durée de vie du cache est lue dans la conversation, jamais déduite du genre de compte,
et le détail dit `unknown` quand elle n'a pas pu être lue. volee ne lit pas les réglages gérés, ni une variable posée
dans le shell qui a lancé la session : une fenêtre nommée seulement là n'est pas vue.

[Ce que volee propose pour un lead devenu lourd](../guides/good-practice.md#un-lead-devenu-lourd)

## Son travail

| Mot | Ce qu'il veut dire |
| --- | --- |
| *+212 −18 ↑3* | Les lignes ajoutées, en vert, les lignes retirées, dans un rouge discret, et 3 commits que la branche de base n'a pas. Un compte à zéro n'a pas de couleur |
| *dirty*, *not committed* (pas dans un commit) | Il a des changements qu'aucun commit ne contient |
| *no commit* (aucun commit) | Il n'a encore fait aucun commit |
| *merged → main* (fusionné dans main) | Son travail est dans cette branche |
| *delivered, can end* (livré, on peut y mettre fin) | Tout ce qu'il a fait est dans la branche de sa mission |

Le rouge des lignes retirées est plus discret que le rouge d'un agent qui vous attend, et jamais gras : le rouge
plein d'une carte reste toujours quelqu'un à qui répondre. Le vert est celui de votre [thème](themes.md), éclairci ou
assombri là où il se lirait mal.

### La preuve d'un travail

Quand vous avez [déclaré la vérification d'un projet](commands.md#mettre-volee-en-place), un travail fini dit une
chose parmi cinq, dans To review, au-dessus de la touche de fusion, dans le détail de l'agent et dans `volee ls` :

| Signe et mot | Quand |
| --- | --- |
| `✓` *tested on this result* (testé sur ce résultat) | La vérification a réussi sur exactement les fichiers qui sont livrés |
| `≠` *changed since the test* (changé depuis le test) | Elle a réussi, et des fichiers diffèrent depuis : leur nombre est dit |
| `✗` *the check failed* (la vérification a échoué) | Sa dernière exécution a échoué |
| `○` *never tested* (jamais testé) | Aucune exécution n'a été vue |
| `○` *unknown* (inconnu) | volee ne peut pas le dire, et dit pourquoi |

volee ne lance jamais la vérification : il voit un agent la lancer. Seule une exécution simple compte : les mots
déclarés, depuis la racine de la copie. Un tube, une redirection, un autre dossier, une exécution coupée ou envoyée en
arrière-plan, des fichiers qui ont changé pendant qu'elle tournait : tout cela dit *unknown*, jamais *tested*. Cela
n'interdit rien, et vous fusionnez ce que vous voulez. La [fusion automatique](rules.md#fusionner-tout-seul) est plus
stricte : dans un projet qui déclare une vérification, elle ne fusionne, ou ne propose, que ce qui est *tested on this
result*.

## Les lignes du haut et du bas

- **La ligne du haut** dit qui vous attend, par son nom et depuis quand, puis qui aimerait votre avis, combien de
  travaux finis sont à relire, combien d'agents travaillent et combien il y a de missions :
  `◉ 2 wait for you`, `✓ 3 to review`, `3 at work · 4 missions`. Quand la place manque, les noms restent
  en premier et `+2` compte les autres. `1 next` dit que quelque chose que vous ou un agent avez demandé n'a pas
  encore démarré.
- **Une deuxième ligne** n'est là que quand quelque chose ne va pas ou vous est demandé : le daemon ne répond pas, le
  disque est presque plein, des agents sont à reprendre, un conseil attend, ou cette fenêtre est plus ancienne que ce
  qui est installé.
- **La ligne du bas** nomme les fenêtres, `M`, `R`, `J`, `W` et `H`, avec le nombre de choses qui vous attendent dans
  Messages et le nombre de travaux finis dans To review. Viennent ensuite les réglages, le menu, l'aide et `q`, quand
  il y a la place. Là où la ligne est courte, Worktrees puis le Journal cèdent leur place.

## Qui l'a fait, dans le Journal

`J` (`maj` et `j`) liste ce qui a été décidé et fait. Une colonne dit par qui :

| Mot | Qui |
| --- | --- |
| *you* | Vous l'avez demandé |
| *lead* | Un lead l'a fait |
| *agent* | Un autre agent l'a fait |
| *auto* | volee l'a fait de lui-même, comme une fusion que [vos règles](rules.md#fusionner-tout-seul) permettent |
| Rien | Un réglage a été changé : la ligne dit d'où |

Dans un terminal étroit, c'est écrit sous la liste, pour la ligne choisie. Le Journal n'écrit pas que vous avez mis fin à un
agent.

![Le Journal s'ouvre après une fusion. Sa première ligne est cette fusion, et le bas de la fenêtre dit qui l'a demandée. La sélection va ensuite à la ligne la plus ancienne, une autre fusion.](../../../../../public/films/journal.webp)
*La ligne la plus récente est en haut. Sous la liste, _you_ (vous) dit qui l'a fait.*

Les signes des actions d'une mission sont dans [Mener une mission](../guides/run-a-mission.md#voir-où-elle-en-est).

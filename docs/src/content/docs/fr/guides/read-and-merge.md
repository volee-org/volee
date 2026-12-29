---
title: Lire un travail et le fusionner
description: Lire ce qu'un agent a fait, lui demander une correction s'il le faut, et le fusionner.
---

## Ouvrir un travail fini

<!-- re-read with the next release: on the new tree, the state is on the frame of the card, and a mission is green
only once nobody works there. To check: "select the agent marked with a green ✓". -->

La ligne du haut dit `1 to read` (1 à lire). Il y a deux façons de l'ouvrir :

- Dans Messages (`M`, c'est-à-dire `maj` et `m`), il est sous **TO READ** (à lire), ou c'est un `✓` dans la rangée du haut d'un terminal étroit. *Merge it* (le fusionner) ouvre
  d'abord le travail : rien n'est encore fusionné.
- Dans l'arbre, sélectionnez l'agent marqué d'un `✓` vert et tapez `o`. S'il est seul dans sa mission,
  son résultat vient d'abord, avec [ce qui pourrait venir
  ensuite](give-work.md#demander-la-suite) : `m` ouvre alors le travail.

Il y a quelque chose à fusionner quand l'agent a fait un commit et fini son tour. Ce travail reste là jusqu'à
ce que vous le fusionniez ou le mettiez de côté, même quand la session de l'agent est terminée. Un résultat
sans commit, comme la réponse à une question, est seulement à lire.

![Dans Messages, le premier choix d'un travail fini est envoyé. Le travail s'ouvre, avec son résumé, son risque, ce qu'il laisse ouvert et ses fichiers.](../../../../../public/films/read.webp)
*Rien n'est encore fusionné : _Merge it_ (le fusionner) ouvre seulement le travail, pour que vous le lisiez. C'est `m`, puis `y`, qui le fusionne.*

## Le lire en une minute

Dans cet ordre :

1. **Left open** (ce qui reste ouvert). Ce que l'agent dit ne pas avoir fait, et ce que volee a remarqué :
   des tests qui ont échoué ou que personne n'a lancés, des changements sans commit.
2. **Risk** (le risque), avec ses raisons.
3. **Files** (les fichiers), puis `d` pour voir les changements. `q` les ferme.
4. **Summary** (le résumé) : c'est l'agent qui l'écrit. Les changements, eux, viennent de git.

`e` ouvre un fichier dans votre éditeur. `↵` ouvre la conversation de l'agent, pour lui parler de ce que
vous lisez.

**Le risque suit des règles simples**, il n'est pas jugé par une IA. Il est élevé pour une migration de base
de données ou un chemin que vous avez déclaré sensible. Il est au moins moyen pour une dépendance, un gros
changement ou cinquante lignes sans test. *Low* (faible) veut dire qu'aucune règle ne s'est appliquée, pas
que le changement est juste. Vous le jugez plus élevé ? Changez-le avec `R`.

## Demander à une IA de le lire aussi

Tapez `r`. Une deuxième IA lit le changement, et ses remarques s'affichent sous **AI review**, au
même endroit. Ce n'est qu'un avis : il ne bloque rien, et il peut laisser passer une erreur.

<!-- re-read with the next release: the automatic review is off until you choose it on a new installation, and an installation that already runs keeps it on. -->

Cette relecture envoie le changement à Anthropic et utilise votre quota Claude. **Tant que vous n'en avez
pas décidé autrement, volee relit aussi chaque travail fini sans que vous le demandiez.** Vous choisissez au
premier démarrage, ou plus tard avec [le réglage *automatic review*](../start/security.md#ce-qui-sort-de-votre-machine) (relecture
automatique).

## Demander une correction

Tapez `f`, écrivez ce qui ne va pas, puis `↵`. L'agent ne voit pas la relecture de l'IA : si une de ses
remarques vous paraît juste, écrivez-la vous-même. L'agent reçoit votre texte dans la même conversation,
même s'il était arrêté. Son travail revient sous **TO READ** quand il a fait un nouveau commit.

![Sur un travail fini, un champ de texte s'ouvre. Une phrase demande de préciser sur quelle page est le lien. Une fois qu'elle est envoyée, volee le dit.](../../../../../public/films/fix.webp)
*Vous écrivez depuis le travail lui-même, sans chercher l'agent.*

Si l'écran dit *not delivered* (pas remis), rien n'est parti, et votre texte est encore là : copiez-le.

## Fusionner

<!-- re-read with the next release: while your lead may answer for you, the settings will say that Claude Code may still ask you before a merge, and `volee doctor` says it too.
-->

**Votre projet est chez un hébergeur de code ?** Il faut d'abord une pull request ouverte. Un agent lancé
depuis volee ne pousse rien de lui-même, c'est sa consigne : tapez `w` et demandez-lui « pousse ta branche
et ouvre une pull request ». Sans elle, volee refuse de fusionner, même si la fenêtre annonce *a merge
commit on this machine* (un commit de fusion sur cette machine).

`m` montre où va le travail, et le commit exact. `y` fusionne. `esc` ne change rien.

![Sur un travail fini, une fenêtre demande s'il faut le fusionner dans main. Après y, elle dit que le travail est fusionné dans main.](../../../../../public/films/merge.webp)
*`m` pose la question, et seul `y` fusionne. Ici, le projet est sur cette machine seulement.*

Ce qui se passe ensuite dépend de votre projet :

| Votre projet | Ce que fait `y` | Ce qu'il faut |
| --- | --- | --- |
| **Chez un hébergeur de code** | Fusionne la pull request, si volee sait fusionner chez [cet hébergeur](../reference/code-hosts.md). Aujourd'hui, c'est GitHub ; ailleurs il refuse, et [vous fusionnez là-bas](../reference/code-hosts.md#sur-gitlab-ou-un-autre-hébergeur) | Une pull request ouverte qui contient ce commit |
| **Sur votre machine seulement** | Fait un commit de fusion dans votre dossier principal | Que ce dossier soit sur la branche de base, et que tous les changements des fichiers suivis par git soient dans un commit |

volee ne montre pas l'état des [vérifications de votre hébergeur de code](../reference/code-hosts.md) :
regardez-les là-bas avant de fusionner.

Aucune branche n'est supprimée, et rien n'est jamais fait de force. Le Journal (`J`, c'est-à-dire `maj` et `j`) garde la trace de la
fusion. [Ce que volee fait, étape par étape](who-does-what.md#ce-qui-se-passe-quand-vous-fusionnez)

<!-- remove with the next release: the wrong words on the bottom line after a merge opened from Messages. -->

Avec la 0.30.0, si vous avez ouvert le travail depuis Messages, la ligne du bas peut dire après une fusion *That
request is gone... Nothing was sent.* (cette demande n'est plus là, rien n'a été envoyé). **Le travail est quand
même fusionné** si la fenêtre dit `Merged` (fusionné), ou si le Journal le dit.

## Quand volee refuse de fusionner

Il dit pourquoi et ne change rien. Les raisons les plus fréquentes :

| Ce qui ne va pas | Ce que vous pouvez faire |
| --- | --- |
| La branche a bougé depuis que vous l'avez lue | L'agent a fait un nouveau commit : lisez-le, puis tapez `m` |
| Aucune pull request ouverte ne contient son dernier commit | Demandez à l'agent de pousser ce commit |
| Pas de « known GitHub host » (hébergeur GitHub connu) | Votre projet est chez un autre hébergeur de code : [fusionnez-le là-bas](../reference/code-hosts.md#sur-gitlab-ou-un-autre-hébergeur) |
| Une action de la mission n'a pas démarré | Tapez `+` sur la mission, puis `s` pour la lancer, ou retirez-la avec `volee mission drop` : une mission se fusionne une seule fois, en entier |
| C'est une version | C'est sa publication qui la fusionne : `V` [sur la mission](run-a-mission.md#préparer-une-version) |
| Un conflit | [Demandez à l'agent de le régler](when-changes-conflict.md#quand-vous-fusionnez-dans-votre-branche-principale) |
| volee ne sait pas dans quelle branche va le travail | [Indiquez `base`](../reference/settings.md) pour ce projet |

Si une fusion a commencé et que volee ne peut pas prouver qu'elle a réussi, il dit *not confirmed* (pas
confirmée), jamais *merged* (fusionnée) : regardez le dépôt, ou la pull request.

<details><summary>Ce que montre <code>d</code></summary>

Il n'y a rien à installer : c'est le diff de git, par rapport à la branche de base, dans les couleurs de votre
thème. Deux outils l'améliorent si vous les avez :

- Avec [delta](https://github.com/dandavison/delta), le code aussi est en couleurs, et les mots qui ont
  changé ressortent.
- Avec [lazygit](https://github.com/jesseduffield/lazygit), volee demande quoi ouvrir. lazygit ne montre
  que ce qui n'est pas dans un commit, alors que la vue de volee montre tout le changement.

Si vous avez choisi des couleurs pour delta ou pour le diff dans vos réglages git, volee les garde.

</details>

<details><summary>Laisser volee fusionner de lui-même</summary>

<!-- re-read with the next release: an automatic merge will wait for the checks of the pull request: refused when a
check fails or cannot be read, done once those that run pass, after two readings a minute apart (the Journal says once
that it waits). Right after a push, volee waits two minutes before it says that a project has no checks. A lead is
held to the same, and a merge you ask for does not change. "It does not wait for the checks" becomes wrong, and the
advice to make them required is read again. Known limit: a check listed for the first time more than a minute after
the others passed is not waited for, unless the host requires it. -->

C'est désactivé pour tous les projets. Vous l'activez dans un [fichier de règles](../reference/rules.md), projet
par projet. Avec les règles d'origine, seul un changement à faible risque est fusionné. Vos propres règles
peuvent en permettre plus, mais jamais un changement à haut risque. volee n'attend pas les vérifications
de votre hébergeur de code, sauf si l'hébergeur lui-même les exige. **Avant de l'activer**, rendez ces
vérifications obligatoires chez [votre hébergeur de
code](../reference/code-hosts.md#état-des-vérifications), pour la branche de base.

</details>

## Ensuite

C'est fusionné ? [Rangez](tidy-up.md) ce qui reste. Il y a encore à faire ? [Confier un travail à un
agent](give-work.md).

---
title: Quand ça ne va pas
description: Trouvez ce que vous voyez, et faites ce qui est écrit à côté.
---

Trouvez ce que vous voyez, et faites ce qui est écrit à côté. **Un problème de volee n'arrête pas vos agents** :
ils continuent sans lui et vous posent leurs questions dans leur propre terminal.

## Commencer ici

```sh
volee doctor
```

Cette commande dit ce qui manque et comment le réparer. Elle ne change rien.

`volee daemon status` dit si la partie de volee qui tourne en arrière-plan est là.

## Je ne vois pas mon agent

- **Sa session est-elle terminée ?** `.` montre aussi celles qui le sont.
- **L'avez-vous lancé avec `claude -p` ?** volee ne montre pas ces agents-là.
- **Claude Code le connaît-il ?** volee montre ce que liste `claude agents --json`. Si votre agent n'y est pas,
  volee ne peut pas le voir.

## Ses questions restent dans son terminal

Lancez cette commande. L'agent en tient compte à son prochain tour, sans que vous ayez à le relancer.

```sh
volee agents setup
```

Elle écrit [les lignes de volee dans les réglages de votre
agent](../start/security.md#ce-quil-lit-et-ce-quil-écrit). `volee agents status` dit si elles y sont.

## volee dit « too late », mais la question est toujours là

*Too late* veut dire « trop tard ». Répondez dans la conversation de l'agent. Cela arrive quand un message, et non
une réponse, parvient à l'agent dans son terminal pendant qu'il pose une question : volee croit qu'elle a eu sa
réponse. Votre message n'est pas perdu.

## La deuxième ligne dit `STALE`

*Stale* veut dire « périmé » : volee a été mis à jour pendant que cette fenêtre restait ouverte. Tapez `q`, puis
relancez `volee`.

Si la ligne donne une commande, lancez-la plutôt, dans un autre terminal. Vos agents continuent, et la fenêtre
revient d'elle-même :

```sh
volee daemon stop && volee daemon start
```

<!-- PICTURE: the second line with STALE.
     Recorded screen: screen_tests__stale_window_100x30. -->

## `↵` ne montre pas la conversation

L'agent tourne dans une fenêtre de terminal ordinaire, où volee ne peut pas le montrer. Allez dans ce terminal et
tapez `←` quand la zone de saisie est vide : Claude Code le passe en arrière-plan, et `↵` peut alors l'ouvrir.

Si l'agent est en train de vous poser une question, répondez d'abord, dans ce terminal ou dans Messages (`M`, c'est-à-dire `maj` et `m`). Et
même sans le déplacer, vous pouvez lui écrire depuis volee, avec `w`.

Une limite connue : après `←` dans une session qui n'a pas de rôle dans volee, une commande qu'elle a laissée
tourner en arrière-plan continue, et volee ne la montre plus.

## Un agent s'est arrêté, et rien ne bouge

- **Sa carte dit `interrupted`** (interrompu). Vous avez tapé `esc` pendant qu'il travaillait, et il n'a pas
  repris. Dans Messages, `1` lui dit de reprendre. [Répondre à un agent](answer-an-agent.md)
- **Messages dit `NOBODY DOES IT`** (personne ne la fait). Une étape d'une mission n'a pas d'agent. C'est là que
  vous en lancez un, ou que vous abandonnez l'étape.
- **Il a échoué deux fois sur la même chose.** Sa consigne est de s'arrêter et de le dire. volee peut [vous le
  dire aussi](good-practice.md#un-agent-coincé).

## Une fusion est refusée

Le message dit pourquoi, et [Lire un travail et le
fusionner](read-and-merge.md#quand-volee-refuse-de-fusionner) dit quoi faire. Le plus souvent, aucune pull request n'est
ouverte, ou le projet est chez un [hébergeur de code où volee ne sait pas
fusionner](../reference/code-hosts.md#sur-gitlab-ou-un-autre-hébergeur).

## Une copie ne peut pas être supprimée

`W` (`maj` et `w`) dit ce qui la retient. [Ce que vous pouvez faire](tidy-up.md#quand-une-copie-reste) dans chaque cas.

Vous avez fusionné son travail chez votre [hébergeur de code](../reference/code-hosts.md#sur-gitlab-ou-un-autre-hébergeur) ? Lancez
`git fetch` dans le projet : c'est ainsi que volee apprend qu'il est fusionné.

## Il n'y a pas de son

```sh
volee sound test
```

Vous n'entendez rien ? `volee doctor` indique le programme audio qu'il a trouvé : sur Linux, installez `paplay`,
`pw-play` ou `canberra-gtk-play`. Regardez aussi *sounds* et *volume* dans les réglages (`,`). Au départ, seules les
questions sonnent, sauf celles auxquelles vous répondez aussitôt.

## Mon `config.lua` ne change rien

```sh
volee config check
```

Cette commande montre le fichier et la ligne à corriger. En attendant, volee garde ce que le fichier disait
avant, ou ses valeurs de départ s'il vient de démarrer. Une fois la ligne corrigée, lancez `volee daemon stop &&
volee daemon start`.

**Le fichier est juste, et une ligne ne change toujours rien ?** Vous avez peut-être choisi ce réglage dans volee,
avec `,` : ce qui est choisi là l'emporte sur la ligne du fichier. Cette commande donne la liste de ces réglages,
et dit ce que contient le fichier :

```sh
volee config ls
```

Dans les réglages, `r` sur cette ligne revient au fichier.

`volee doctor` signale aussi un `rules.lua` invalide. En attendant, tous les changements sont classés à haut
risque, et rien n'est fusionné tout seul.

## Le premier démarrage reste sur *what it found*

La ligne de Claude Code porte une croix et dit *claude is not on the PATH* (claude n'est pas dans le PATH). La barre du
bas dit `↵ next` (suivant), mais `↵` ajoute seulement *volee needs Claude Code 2.1.330 or later: nothing is proposed*
(volee a besoin de Claude Code 2.1.330 ou plus récent : rien n'est proposé), et l'écran reste. volee ne peut rien
faire sans Claude Code.

Laissez l'écran ouvert. Dans un autre terminal, [installez Claude Code](https://code.claude.com) et vérifiez que
`claude --version` répond. Tapez ensuite `c` sur l'écran, *check again* (vérifier à nouveau) : la croix devient une
coche, et `↵` continue. `D`, sur le même écran, ouvre la démo, qui n'a besoin de rien.

`esc` passe le démarrage guidé, et il ne revient pas de lui-même la fois suivante. Si vous êtes déjà sorti ainsi,
installez Claude Code, puis lancez `volee agents setup` pour le connecter, et [retrouvez vos
projets](../start/first-start.md#recommencer-ou-annuler).

## volee ne démarre pas

La fin de ce fichier dit pourquoi :

```sh
tail ~/.local/state/volee/daemon/logs/daemon.log
```

| Il dit | Ce que vous pouvez faire |
| --- | --- |
| *the database schema is version …, newer than …* (la base de données vient d'une version plus récente) | Une version plus récente de volee a déjà tourné sur cette machine. [Installez la dernière](../start/installation.md) |
| *cannot listen for hooks on 127.0.0.1:…* (impossible d'écouter à cette adresse) | Un autre programme utilise le port que vous avez choisi. Changez `hooks.port` dans `config.lua` |
| *another volee daemon is already running* (un autre daemon tourne déjà) | Le précédent n'est pas encore arrêté. `volee daemon stop` attend qu'il le soit, deux minutes au plus |

<details><summary>volee me prend pour un agent</summary>

Quand volee n'est pas sûr qu'une commande vient de vous, il la refuse, et le message dit pourquoi.

- Vous l'avez tapée avec `!` dans Claude Code : dans ce cas, c'est l'agent qui la lance. Tapez-la dans un terminal.
- Un programme l'a lancée, une tâche planifiée par exemple : lancez-la vous-même dans un terminal.
- Un agent vient de démarrer : attendez quelques secondes, puis réessayez.
- Votre terminal a été ouvert par un agent et a gardé son identifiant. Mettez ceci avant la commande :
  `env -u CLAUDE_CODE_SESSION_ID`.

L'écran de volee, lui, n'est pas concerné.

</details>

<details><summary>Un worker d’une mission ne livre pas</summary>

Un [worker](roles.md) est un agent qui fait une tâche dans un projet. Pour livrer, il lance `git rebase` sur la branche de la mission, puis `volee deliver`. Dans le mode auto de Claude Code,
il arrive que Claude Code lui refuse la première. L'agent vous pose alors une question : regardez dans Messages.
[Une branche par projet](run-a-mission.md#une-branche-par-projet)

</details>

<details><summary>Un agent affiche « not proven »</summary>

*may be the worker of …, not proven* (peut-être le worker de …, pas prouvé) veut dire que volee a lancé un agent et ne
sait pas si cette session est bien la sienne, après un `/clear` par exemple. En attendant votre réponse, il ne lui
remet aucun message d'un autre agent. Tapez `L` (`maj` et `l`) et choisissez sa place : worker de cette mission, ou
*on its own* (seul) si c'est autre chose.

</details>

<details><summary>J’ai copié, et il n’y a rien à coller</summary>

*copied (by the terminal)* (copié par le terminal) veut dire que volee a demandé à votre terminal de copier. Certains
terminaux refusent, et aucun ne dit s'il l'a fait. Dans `config.lua`, `mouse.copy` choisit un autre programme pour
copier.

*not copied* (pas copié) donne le nom du programme qui a échoué.

</details>

<details><summary>Le terminal dit seulement « running PreToolUse hooks »</summary>

Le lien avec votre agent date de volee 0.19.1, ou d'une version plus ancienne. Lancez `volee agents setup`.

</details>

## Ça ne va toujours pas ?

[Ouvrez un ticket](https://github.com/volee-org/volee/issues), de préférence en anglais, avec ce que dit
`volee doctor` et ce que vous avez fait. **Relisez-le avant de le publier** : il peut contenir les noms de vos dossiers
et de vos projets.

Si vous avez trouvé comment contourner une règle de sécurité, n'ouvrez pas de ticket public : [signalez-le en
privé](https://github.com/volee-org/volee/security/advisories/new).

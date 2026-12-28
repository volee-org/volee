---
title: Quand ça ne va pas
description: Trouvez ce que vous voyez, et faites ce qui est écrit à côté.
---

Trouvez ce que vous voyez, et faites ce qui est écrit à côté. **Vos agents ne s'arrêtent pas parce que volee a un
problème** : ils continuent sans lui, et vous posent leurs questions dans leur propre terminal.

## Commencer ici

```sh
volee doctor
```

Cette commande dit ce qui manque, et quelle commande le répare. Elle ne change rien.

`volee daemon status` dit si la partie de volee qui tourne en arrière-plan est là.

## Je ne vois pas mon agent

- **S'est-il terminé ?** `.` montre les agents terminés.
- **A-t-il été lancé avec `claude -p` ?** Ceux-là ne sont pas montrés.
- **Claude Code le connaît-il ?** volee montre ce que liste `claude agents --json`. S'il n'y est pas, volee ne
  peut pas le voir.

## Ses questions restent dans son terminal

Lancez ceci. L'agent suit à son prochain tour, et vous n'avez pas à le relancer.

```sh
volee agents setup
```

Cette commande écrit [les lignes de volee dans les réglages de votre
agent](../start/security.md#ce-quil-lit-et-ce-quil-écrit), et `volee agents status` dit si elles y sont.

## volee dit « too late », mais la question est toujours là

*Too late* veut dire « trop tard ». Répondez dans la conversation de l'agent. Cela arrive quand un message, et non
une réponse, parvient à l'agent dans son terminal pendant qu'il demande quelque chose : volee croit la question
répondue. Votre message n'est pas perdu.

## La deuxième ligne dit `STALE`

*Stale* veut dire « périmé » : volee a été mis à jour pendant que cette fenêtre restait ouverte. Tapez `q`, puis
relancez `volee`.

Si la ligne donne plutôt une commande, lancez-la dans un autre terminal. Vos agents continuent, et la fenêtre
revient d'elle-même :

```sh
volee daemon stop && volee daemon start
```

<!-- PICTURE: the second line with STALE.
     Recorded screen: screen_tests__stale_window_100x30. -->

## `↵` ne montre pas la conversation

L'agent tourne dans une fenêtre de terminal ordinaire, où volee ne peut pas le montrer. Allez dans ce terminal et
tapez `←` sur son invite vide : Claude Code le passe en arrière-plan, et `↵` l'ouvre ensuite.

Tant qu'il vous demande quelque chose, son invite n'est pas vide : répondez d'abord, dans ce terminal ou dans
Messages (`M`). Sans le déplacer, vous pouvez quand même lui écrire depuis volee, avec `w`.

## Une fusion est refusée

Le message dit pourquoi, et [Lire son travail et le
fusionner](read-and-merge.md#quand-volee-refuse-de-fusionner) dit quoi faire. Le plus souvent, aucune pull request n'est
ouverte, ou le projet est chez un [hébergeur de code où volee ne sait pas
fusionner](../reference/code-hosts.md#chez-un-autre-hébergeur).

## Une copie ne peut pas être supprimée

`W` (`maj` et `w`) dit ce qui la retient. [Ce que vous pouvez faire](tidy-up.md#quand-une-copie-reste) pour chaque raison.

Vous avez fusionné son travail chez votre [hébergeur de code](../reference/code-hosts.md#chez-un-autre-hébergeur) ? Lancez
`git fetch` dans le projet : c'est là que volee lit la fusion.

## Il n'y a pas de son

```sh
volee sound test
```

Rien ? `volee doctor` nomme le programme de son qu'il a trouvé : sur Linux, installez `paplay`, `pw-play` ou
`canberra-gtk-play`. Regardez aussi *sounds* et *volume* dans les réglages (`,`). Au départ, seule une question
sonne, et une question à laquelle vous répondez aussitôt ne sonne pas.

## Mon `config.lua` ne change rien

```sh
volee config check
```

Cette commande montre le fichier et la ligne qui ne va pas. Tant que vous ne l'avez pas corrigée, volee utilise ses
valeurs de départ pour tout ce que contient ce fichier. Lancez ensuite `volee daemon stop && volee daemon start`.

Un `rules.lua` cassé se voit dans `volee doctor`. En attendant, tous les changements sont classés à haut risque, et
rien n'est fusionné tout seul.

## volee ne démarre pas

La fin de ce fichier dit pourquoi :

```sh
tail ~/.local/state/volee/daemon/logs/daemon.log
```

| Il dit | Ce que vous pouvez faire |
| --- | --- |
| *the database schema is version …, newer than …* (la base de données vient d'une version plus récente) | Un volee plus récent a servi ici. Réinstallez cette version-là |
| *cannot listen for hooks on 127.0.0.1:…* (impossible d'écouter à cette adresse) | Un autre programme utilise le port que vous avez choisi. Changez `hooks.port` dans `config.lua` |
| *another volee daemon is already running* (un autre daemon tourne déjà) | Le précédent finit encore quelque chose. `volee daemon stop` l'attend, deux minutes au plus |

<details><summary>volee me prend pour un agent</summary>

Quand il n'est pas sûr qu'une commande vient de vous, volee la refuse, et le message dit pourquoi.

- Vous l'avez tapée avec `!` dans Claude Code : là, c'est celle de l'agent. Lancez-la dans un terminal.
- Un programme l'a lancée, comme une tâche planifiée : lancez-la vous-même dans un terminal.
- Un agent vient de démarrer : attendez quelques secondes, puis réessayez.
- Votre terminal a été ouvert par un agent, et a gardé son nom. Mettez ceci avant la commande :
  `env -u CLAUDE_CODE_SESSION_ID`.

La fenêtre de volee n'est pas concernée.

</details>

<details><summary>Un agent affiche « not proven »</summary>

*may be the worker of …, not proven* (peut-être le worker de …, pas prouvé) veut dire que volee a lancé un agent, et ne
sait pas si cette session est bien la sienne, après un `/clear` par exemple. Tant que vous ne l'avez pas dit, il ne lui
remet aucun message d'un autre agent. Tapez `L` (`maj` et `l`) et choisissez ce qu'elle est.

</details>

<details><summary>J'ai copié, et il n'y a rien à coller</summary>

*copied (by the terminal)* (copié par le terminal) veut dire que volee a demandé à votre terminal de copier. Certains
refusent, et aucun ne répond. `mouse.copy`, dans `config.lua`, nomme un autre programme pour copier.

*not copied* (pas copié) nomme le programme qui a échoué.

</details>

<details><summary>Le terminal dit seulement « running PreToolUse hooks »</summary>

Le lien avec votre agent a été écrit par volee 0.19.1 ou une version d'avant. Lancez `volee agents setup`.

</details>

## Ça ne va toujours pas ?

[Ouvrez un ticket](https://github.com/volee-org/volee/issues), de préférence en anglais, avec ce que dit
`volee doctor` et ce que vous avez fait. **Relisez-le avant de le coller** : il peut nommer vos dossiers et vos projets.

Une façon de contourner une règle de sécurité n'a pas sa place dans un ticket public : [signalez-la en
privé](https://github.com/volee-org/volee/security/advisories/new).

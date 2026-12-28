---
title: Comment ça marche
description: Cinq mots et un dessin, qui suffisent pour tout le reste.
---

## Un dessin

<!-- PICTURE: replaces the drawing below, with the paragraph under it as its text. -->

```text
   vos agents                  volee                     vous

  +-------------+  préviennent  +-----------+  montre   +---------------+
  |   agent     | ------------> |           | --------> |               |
  |   agent     | ------------> |  daemon   |           |  volee, dans  |
  |   agent     | ------------> |           | <-------- | votre terminal|
  +-------------+ <------------ +-----------+  répond   +---------------+
                     réponse         |
                                     | interroge
                                     v
                       git, et votre hébergeur de code
```

Vos agents disent à volee ce qui se passe. volee vous le montre. Votre réponse repart par le même
chemin. Vous pouvez aussi ouvrir n'importe quel agent depuis volee et lui parler, qu'il ait demandé
quelque chose ou non. Pour tout ce qui touche au code, volee interroge git, et
[votre hébergeur de code](../../reference/code-hosts.md) quand il le peut.

## Cinq mots

**Agent.** Une IA au travail sur votre code, dans sa propre session. Celui que vous avez ouvert
vous-même compte autant que celui que volee a lancé. L'agent que volee prend en charge aujourd'hui est
[Claude Code](../../reference/agents.md#claude-code).

**Daemon.** Le petit programme qui écoute en arrière-plan, sur votre machine seulement. Vous ne le
regardez jamais. Ce que vous regardez, c'est l'écran de volee, dans votre terminal.

- **Il démarre** quand vous tapez `volee`, s'il ne tourne pas déjà.
- **Il continue** quand vous fermez l'écran, et vos agents aussi.
- **Il s'arrête** avec `volee daemon stop`, ou avec votre ordinateur. Le `volee` suivant le relance.
  Pour qu'il démarre avec votre ordinateur : `volee daemon install`.

Tant qu'il est arrêté, vos agents travaillent, et vous posent leurs questions dans leur propre
terminal.

**Décision.** Quelque chose qui vous attend : une autorisation (« puis-je lancer cette commande ? »),
une question (« laquelle de ces deux solutions ? ») ou un travail fini à lire. volee les réunit au
même endroit, et les y garde jusqu'à ce qu'elles aient une réponse. Vous pouvez répondre là, ou dans
la conversation de l'agent : la première réponse compte. Un agent peut aussi demander votre avis, et
continuer sans attendre.

**Mission.** Une chose que vous voulez voir faite : un but, et les agents qui y travaillent, chacun
dans sa propre copie du projet. Une mission peut n'avoir qu'un seul agent.

**Lead.** Un agent qui distribue le travail aux autres, et les suit. Vous lui dites ce que vous
voulez. Vous n'en avez pas besoin pour commencer.

C'est tout ce qu'il faut savoir. Quand plusieurs agents travaillent ensemble, [les
rôles](../guides/roles.md) disent qui fait quoi.

## Une histoire

1. Vous demandez une page de connexion. Un agent démarre, sur sa propre branche.
2. Il veut installer un paquet, et demande une autorisation. volee retient la demande et vous la
   montre. L'agent attend.
3. Vous l'autorisez, une fois. L'agent continue.
4. Il s'arrête, avec trois commits. volee lit git et vous montre le travail : ce qui a changé, le
   risque estimé par des règles simples, ce qui n'est pas fait.
5. Vous demandez une correction. Elle arrive. Vous fusionnez le commit que vous avez lu.

Si vous aviez été en train de déjeuner à l'étape 2, rien n'aurait été décidé : l'agent attendrait
encore. Pendant une heure, vous pouvez répondre à une autorisation depuis volee. Ensuite, la demande
reste dans la liste de volee, mais seule la conversation de l'agent prend la réponse : `o` l'ouvre. À
une question, vous pouvez répondre depuis volee pendant un jour.

## Les deux idées derrière

**Observer, sans posséder.** Vos agents ne dépendent pas de volee. Fermez volee, arrêtez-le,
supprimez-le : ils continuent.

**Prouver avant de supprimer.** Avant de ranger la copie du projet d'un agent, volee vérifie qu'aucun
travail ne serait perdu : ce que git n'a pas enregistré, et les fichiers que git ignore et qu'aucune
compilation ne refait. Sinon il la garde, et dit pourquoi.

*Pour vérifier : pendant qu'un agent travaille, lancez `volee daemon stop`. L'agent continue dans son
propre terminal.*

## Ensuite

[Premiers pas](first-steps.md), ou [Est-ce sans danger ?](security.md) Pour savoir comment c'est
construit : [l'architecture](../../../../architecture/overview.md) (en anglais).

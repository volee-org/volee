---
title: Comment ça marche
description: Qui parle à qui, les outils avec lesquels volee marche, et cinq mots à connaître.
---

## Qui parle à qui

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

Vos agents disent à volee ce qui se passe, et volee vous le montre. Votre réponse repart par le même
chemin. Vous pouvez aussi ouvrir n'importe quel agent depuis volee et lui parler, même s'il n'a rien
demandé. Si vous l'avez lancé vous-même dans un terminal ordinaire, il faut d'abord [une
étape](../reference/agents.md#larrière-plan). Pour tout ce qui touche au code, volee interroge git, et
[votre hébergeur de code](../reference/code-hosts.md) quand il le peut.

## Avec quoi volee marche

volee parle aux autres outils par des *adaptateurs* : chacun sait parler à un seul outil. volee trouve tout seul ceux
que vous avez.

<!-- PICTURE: adapters, volee in the middle, and the three families around it. It comes before the table, which stays as its text. -->

| Quoi | Aujourd'hui | Si le vôtre n'y est pas |
| --- | --- | --- |
| **Outils d'IA** | [Claude Code](../reference/agents.md) | Une autre IA [peut vous poser des questions](../reference/mcp.md), mais volee ne voit pas son travail |
| **Terminaux** | [Rex, tmux, tuios, herdr](../reference/multiplexers.md) | volee marche dans n'importe quel terminal. `p` n'y est pas, et [certaines actions changent](../reference/multiplexers.md#ce-quun-adaptateur-apporte) |
| **Hébergeurs de code** | [GitHub](../reference/code-hosts.md), par `gh` | Vous lisez le travail dans volee et le fusionnez chez votre hébergeur |

Ce qui manque aujourd'hui est dans [la feuille de route](../../project/roadmap.md) (en anglais).

## Cinq mots

**Agent.** Une IA au travail sur votre code, dans sa propre session. Celui que vous avez ouvert
vous-même compte autant que celui que volee a lancé. Ici, c'est
[Claude Code](../reference/agents.md#claude-code). Ce qu'un agent fait tourner, une commande en arrière-plan par
exemple, est écrit sous sa carte. Un échec y reste, en rouge.

**Daemon.** Le petit programme qui écoute en arrière-plan, sur votre machine seulement. Vous ne le
voyez jamais. Ce que vous regardez, c'est l'écran de volee, dans votre terminal.

- **Il démarre** quand vous tapez `volee`, s'il ne tourne pas déjà.
- **Il continue** quand vous fermez l'écran, et vos agents aussi.
- **Il s'arrête** avec `volee daemon stop`, ou quand vous éteignez l'ordinateur. La commande `volee` le
  relance. Pour qu'il démarre avec l'ordinateur : `volee daemon install`.

Pendant qu'il est arrêté, vos agents travaillent et vous posent leurs questions dans leur propre
terminal.

**Décision.** Quelque chose qui vous attend : une autorisation (« puis-je lancer cette commande ? »),
une question (« laquelle de ces deux solutions ? ») ou un travail fini à lire. volee réunit ce qui attend une
réponse dans une fenêtre, Messages, et le travail fini dans une autre, To review. Chaque chose y reste tant que
vous ne vous en êtes pas occupé. Vous répondez dans Messages ou dans la conversation de l'agent, et la première
réponse compte. Depuis volee, vous avez une heure pour
répondre à une autorisation, un jour pour une question. Ensuite, il faut répondre dans la conversation
de l'agent : dans Messages, `o` l'ouvre. Un agent peut aussi demander votre avis et continuer sans
attendre.

**Mission.** Un objectif à atteindre, et les agents qui y travaillent, chacun
dans sa propre copie du projet. Une mission peut n'avoir qu'un seul agent. Vous en ouvrez une vous-même, ou un
[lead](../guides/work-with-a-lead.md) l'ouvre à partir de ce que vous lui dites, si vous avez choisi d'en avoir un. Une mission n'est pas un agent : elle a des agents.

**Lead.** Un lead est un agent qui parle avec vous et suit tout : il distribue le travail aux
autres. Vous lui dites ce que vous voulez. Vous n'en avez pas besoin pour commencer.

C'est tout ce qu'il faut savoir. Quand plusieurs agents travaillent ensemble, [les
rôles](../guides/roles.md) disent qui fait quoi.

## Une histoire

1. Vous demandez une page de connexion. Un agent démarre, sur sa propre branche.
2. Il veut installer un paquet et demande une autorisation. volee retient la demande et vous la montre.
   L'agent attend.
3. Vous l'autorisez, une fois. L'agent continue.
4. Il finit, avec trois commits. volee consulte git et vous montre le travail : ce qui était demandé, ce que
   l'agent dit avoir fait, ce que volee a vérifié lui-même, puis ce qui a changé, fichier par fichier.
5. Vous demandez une correction. Elle arrive. Vous fusionnez le commit que vous avez lu.

Et si vous étiez parti déjeuner à l'étape 2 ? Rien n'a été décidé : l'agent attend toujours. Après une heure, il
n'attend plus que dans sa propre conversation, et `o`, dans Messages, l'ouvre.

## Les deux principes de volee

**Observer sans prendre la main.** Vos agents ne dépendent pas de volee pour tourner. Fermez-le, arrêtez-le,
supprimez-le : ils continuent.

**Prouver avant de supprimer.** Avant de ranger la copie du projet d'un agent, volee cherche ce
qui serait perdu : les changements sans commit, et les fichiers ignorés par git qu'une compilation ne
referait pas. S'il en trouve, il garde la copie et dit pourquoi.

*Pour vérifier : pendant qu'un agent travaille, lancez `volee daemon stop`. L'agent continue dans son
propre terminal.*

**Rien de lui-même, sauf si vous le choisissez.** volee peut faire quelques gestes sans vous, comme clore une
mission finie. Chacun est un choix à trois positions : volee le fait, volee le propose, ou jamais.
[Les bonnes pratiques](../guides/good-practice.md)

## Ensuite

Lancez-vous avec les [Premiers pas](first-steps.md), ou lisez [Est-ce sans danger ?](security.md). Et
pour savoir comment volee est construit : [l'architecture](../../../../architecture/overview.md) (en anglais).

---
title: Répondre à un agent
description: Répondre à ce qu'un agent demande, là où vous êtes, et ce qui se passe si vous ne répondez pas.
---

## Deux façons de répondre

**Dans sa conversation.** Vous pouvez ouvrir n'importe quel agent et [lui parler quand vous
voulez](give-work.md#lui-parler-quand-vous-voulez). Quand il vous attend, sa question est là, telle que
l'agent lui-même la montre : `↵` ouvre, `i` permet de répondre. Votre réponse part aussitôt. Ensuite,
`ctrl+q` arrête d'écrire, et `esc` revient en arrière.

**Dans Messages.** `M` (`maj` et `m`) réunit tout ce que les agents attendent de vous, pour que rien ne
se perde. Vous voyez au même endroit qui attend et quoi, et vous pouvez y répondre sans ouvrir les
agents un par un. C'est un raccourci, pas un passage obligé.

Une demande est aux deux endroits en même temps. **La première réponse compte**, et l'autre côté se
ferme tout seul.

## Répondre depuis Messages

1. `M` l'ouvre. La liste est à gauche, et la demande sélectionnée est à droite, en entier.
2. Un chiffre choisit une réponse. Rien n'est encore parti.
3. `↵` l'envoie.
4. Pendant cinq secondes, `u` la reprend.

`n` passe à la demande suivante. Celle que vous laissez revient plus tard. `o` ouvre la conversation de
l'agent, pour répondre là ou pour voir ce qui a mené à sa question.

<!-- PICTURE: Messages on a permission, with the list on the left, the command and its four
     answers. Recorded screen: messages__tests__night_permission_120x40. -->

## Autoriser ou refuser une commande

Vous lisez la commande telle que l'agent veut la lancer. Dans Messages, quand volee sait avec certitude
ce qu'elle fait, comme supprimer un dossier, il le dit en dessous. Quand il ne dit rien, c'est qu'il ne
sait pas : lisez la commande.

| Réponse | Ce qu'elle fait |
| --- | --- |
| *Allow, this time only* (autoriser, cette fois seulement) | Cette commande, une fois |
| *Deny* (refuser) | L'agent apprend que c'est non, et peut essayer autre chose |
| *Allow, and do not ask again* (autoriser, et ne plus demander) | Votre agent écrit une règle, et ne demande plus pour ce qu'elle couvre. La règle est sous la réponse : lisez jusqu'où elle va |
| *Answer it in its own terminal* (répondre dans son terminal) | volee laisse la demande. L'agent continue de la poser là-bas |

Pour refuser depuis Messages en disant pourquoi, tapez `i` et écrivez. Vos mots sont la raison qu'il
reçoit.

Vous ne voyez jamais d'autorisation ? Votre agent est peut-être dans un
[mode qui les accorde tout seul](../reference/agents.md#les-modes-de-permission).

## Répondre à une question

Dans Messages, les mêmes touches. `i` répond avec vos propres mots, quels que soient les choix.

- **Plusieurs réponses permises :** un chiffre en coche une, et la décoche. `↵` les envoie.
- **Plusieurs questions à la fois :** `↵` garde chaque réponse, `h` et `l` reculent et avancent. À la
  fin, vous les relisez toutes, et un dernier `↵` les envoie ensemble.

Vous ne savez plus de quoi il s'agit ? `c` montre la dernière chose que l'agent a dite, et `o` ouvre sa
conversation.

**Vous voulez d'abord parler d'autre chose ?** Une question ouverte prend la place où l'on écrit à
l'agent. Répondez-y, avec vos propres mots si vous voulez, puis continuez. Un message envoyé avec `w`
attend que la question ait sa réponse.

## Donner votre avis

Un `◐` jaune signale un agent qui aimerait savoir ce que vous pensez, et qui ne s'est pas arrêté. Ce
n'est jamais urgent.

- `e` ouvre ce qu'il veut vous montrer : une page, une image, un fichier.
- Un chiffre ou `i` répond, `↵` envoie. Il reçoit votre réponse comme un message.
- `x` met la demande de côté. Rien n'est envoyé, et l'agent continue.
- Ou dites-le-lui simplement, dans sa conversation ou avec `w` : ce que vous lui écrivez vaut réponse.

Un avis n'est jamais une autorisation, et l'agent le sait : volee le lui dit.

<!-- PICTURE: Messages on an opinion, with the address behind "e".
     Recorded screen: messages__tests__night_opinion_120x40. -->

## Si vous ne répondez pas

**Rien n'est décidé à votre place.** L'agent attend, dans sa conversation et dans Messages.

volee retient une autorisation pendant une heure, et une question pendant un jour. Après cela, ou si
volee s'arrête, seule la conversation de l'agent peut prendre la réponse. La demande reste pourtant dans
Messages, et le dit : `o` vous y emmène.

Une seule exception, désactivée tant que vous ne l'activez pas : [un lead](work-with-a-lead.md), un
agent à la tête des autres, [peut répondre aux
questions](work-with-a-lead.md#ce-quun-lead-peut-faire-à-votre-place) des agents sous ses ordres. Jamais aux
demandes d'autorisation.

<details><summary>Vous êtes dans la conversation d'un autre agent</summary>

Un badge rouge, `FOR YOU` (pour vous), apparaît sur la dernière ligne, avec le nombre de demandes. `n`
ouvre la demande par-dessus la conversation. Si vous êtes en train d'écrire à l'agent, tapez d'abord
`ctrl+q` : jusque-là, toutes les touches vont à lui, et la dernière ligne le dit. `esc` rend la
conversation comme elle était.

</details>

<details><summary>Un agent attend, mais n'a rien demandé</summary>

Certains agents finissent par « dites-moi quand je peux continuer », sans poser de vraie question. volee
le lit dans leurs derniers mots, en anglais ou en français, et affiche *seems to wait for you* (semble
vous attendre). Si l'agent travaille pour un autre, cet autre a cinq minutes pour répondre avant vous.
C'est une supposition. Ouvrez l'agent, ou écrivez-lui avec `w` : il reçoit vos mots aussitôt. `x` dit
qu'il n'attendait pas.

</details>

<details><summary>Sa conversation ne s'ouvre pas dans volee</summary>

Vous avez ouvert cet agent vous-même, dans un terminal ordinaire. Répondez dans ce terminal, ou dans
Messages. Une fois qu'il a votre réponse, vous pouvez [le faire venir dans
volee](../reference/agents.md#larrière-plan).

[Une autre IA](../reference/agents.md#une-ia-qui-nest-pas-dans-cette-liste) qui vous pose une question n'a pas
de conversation dans volee : répondez-lui dans Messages.

</details>

<details><summary>Ce que vous tapez quand une demande arrive</summary>

Dans Messages, une demande qui vient d'arriver ne prend aucune touche pendant un instant : une lettre
destinée à autre chose ne répond à rien. Vous ne pouvez pas non plus envoyer de réponse avant que la
demande ait été affichée jusqu'au bout.

Si une demande devait expirer pendant les cinq secondes, votre réponse part tout de suite, et l'écran le
dit avant. Si vous quittez volee, les réponses en attente partent aussi tout de suite.

Quittez avec `q` ou `ctrl+c` : volee attend que votre réponse soit arrivée. Si vous fermez plutôt la
fenêtre du terminal, une réponse des dernières secondes peut se perdre, et rien ne le dit. L'agent
continue alors de demander.

</details>

<details><summary>« Too late », mais la question est toujours dans le terminal</summary>

*Too late* veut dire « trop tard ». Cela arrive quand un message est parvenu à l'agent dans son terminal
pendant que sa question y était : volee la croit répondue. Rien n'est perdu. Répondez dans la
conversation.

</details>

## Ensuite

Il a fini ? [Lisez son travail et fusionnez-le](read-and-merge.md).

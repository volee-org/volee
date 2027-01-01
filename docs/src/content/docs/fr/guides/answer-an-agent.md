---
title: Répondre à un agent
description: Répondre à ce qu'un agent demande, là où vous êtes, et ce qui se passe si vous ne répondez pas.
---

## Deux façons de répondre

**Dans sa conversation.** Vous pouvez ouvrir n'importe quel agent et [lui parler quand vous
voulez](give-work.md#lui-parler-quand-vous-voulez). Quand il vous attend, sa question y est, telle que
l'agent la montre : `↵` ouvre la conversation, `i` vous laisse répondre. Votre réponse part aussitôt.
Ensuite, `ctrl+q` arrête la saisie, et un second `ctrl+q` ferme la conversation.

**Dans Messages.** `M` (`maj` et `m`) réunit tout ce que les agents attendent de vous, pour que rien ne
se perde. Vous voyez d'un coup d'œil qui attend, et quoi. Vous pouvez y répondre sans ouvrir les agents
un par un. C'est un raccourci, pas un passage obligé.

Une demande est aux deux endroits en même temps. **La première réponse compte**, et la demande
disparaît alors de l'autre endroit.

## Répondre depuis Messages

1. Ouvrez Messages avec `M`. Vous voyez la demande sélectionnée, en entier, et tout ce qui vous attend sous
   **TO ANSWER** (à répondre) : une liste à gauche ou, dans un terminal étroit, une rangée de signes en haut. Le
   travail fini n'y est pas : il ne fait attendre personne, et [`R` le réunit](read-and-merge.md).
2. Choisissez une réponse avec son chiffre. Rien n'est encore parti.
3. Envoyez-la avec `↵`.
4. Pendant cinq secondes, `u` annule l'envoi.

`n` passe à la demande suivante. Celle que vous laissez de côté reviendra. `o` ouvre la conversation de
l'agent, pour y répondre ou pour voir ce qui a mené à sa question.

Une demande qui quitte la liste pendant que vous êtes dessus dit pourquoi, tel que volee le voit : `working` (au
travail), ou `its mission is closed` (sa mission est close).

![Messages s'ouvre sur un agent qui demande à lancer make migrate. L'autorisation pour cette fois est choisie, puis envoyée. Une barre compte cinq secondes, et volee dit que la réponse est arrivée.](../../../../../public/films/answer-a-permission.webp)
*`1` ne fait que choisir. Après `↵`, la réponse attend cinq secondes avant de partir : `u` la reprend. Le film coupe cette attente, là où l'image s'assombrit.*

## Autoriser ou refuser une commande

Vous lisez la commande exacte que l'agent veut lancer. Dans Messages, quand volee sait avec certitude
ce qu'elle fait, supprimer un dossier par exemple, il l'écrit en dessous. S'il n'écrit rien, c'est qu'il
ne sait pas : lisez bien la commande.

| Réponse | Ce qu'elle fait |
| --- | --- |
| *Allow, this time only* (autoriser, cette fois seulement) | Autorise cette commande, une fois |
| *Deny* (refuser) | Dit non à l'agent, qui peut essayer autre chose |
| *Allow, and do not ask again* (autoriser, et ne plus demander) | Votre agent écrit une règle et ne demande plus pour tout ce qu'elle couvre. La règle est affichée sous la réponse : vérifiez jusqu'où elle va |
| *Answer it in its own terminal* (répondre dans son terminal) | volee ne s'en occupe plus. L'agent attend votre réponse dans son terminal |

Pour refuser depuis Messages en disant pourquoi, tapez `i` et écrivez : l'agent reçoit votre texte comme
motif du refus.

Vous ne voyez jamais de demande d'autorisation ? Votre agent est peut-être dans un
[mode où il se les accorde lui-même](../reference/agents.md#les-modes-dautorisation).

## Répondre à une question

Dans Messages, les touches sont les mêmes. Avec `i`, vous répondez dans vos mots, quels que soient les
choix proposés.

- **Plusieurs réponses possibles :** chaque chiffre coche ou décoche une réponse. `↵` les envoie.
- **Plusieurs questions à la fois :** `↵` garde chaque réponse, `h` et `l` reculent et avancent. À la
  fin, vous les relisez toutes, et un dernier `↵` les envoie ensemble.

![Dans Messages, un agent demande quel index de recherche essayer d'abord, avec deux réponses. La deuxième est choisie et envoyée, et volee dit qu'elle est arrivée.](../../../../../public/films/answer-a-question.webp)
*Sur la première ligne, un agent de moins vous attend dès que vous envoyez. Le film coupe les cinq secondes, là où l'image s'assombrit.*

Vous ne savez plus de quoi il s'agit ? `c` montre la dernière chose que l'agent a dite, et `o` ouvre sa
conversation.

**Vous voulez d'abord parler d'autre chose ?** Tant qu'une question est ouverte, elle remplace la zone
où l'on écrit à l'agent. Répondez-y, dans vos mots si vous voulez, puis continuez. Un message envoyé avec
`w` attend que vous ayez répondu.

## Donner votre avis

Un `◐` jaune signale un agent qui aimerait savoir ce que vous pensez, mais qui continue de travailler. Ce
n'est jamais urgent.

- `e` ouvre ce qu'il veut vous montrer : une page, une image, un fichier.
- Un chiffre ou `i` répond, `↵` envoie. Il reçoit votre réponse comme un message.
- `x` met la demande de côté. Rien n'est envoyé, et l'agent continue.
- Vous pouvez aussi le lui dire dans sa conversation, ou avec `w` : ce que vous lui écrivez vaut réponse.

Un avis n'est jamais une autorisation, et l'agent en est prévenu.

<!-- PICTURE: Messages on an opinion, with the address behind "e".
     Recorded screen: messages__tests__night_opinion_120x40. -->

## Si vous ne répondez pas

**Rien n'est décidé à votre place.** L'agent attend, dans sa conversation et dans Messages.

Depuis Messages, vous avez une heure pour répondre à une demande d'autorisation, et un jour pour une
question. Passé ce délai, ou si volee s'arrête, vous ne pouvez plus répondre que dans la conversation de
l'agent. La demande reste dans Messages, qui vous le dit, et `o` vous emmène au bon endroit.

Il y a une seule exception, désactivée au départ : [un lead](work-with-a-lead.md), c'est-à-dire
un agent qui parle avec vous et suit tout, [peut répondre aux
questions](work-with-a-lead.md#ce-quun-lead-peut-faire-à-votre-place) des agents sous lui. Il ne répond
jamais aux demandes d'autorisation.

<details><summary>Vous êtes dans la conversation d’un autre agent</summary>

Une pastille rouge, `FOR YOU` (pour vous), apparaît sur la dernière ligne, avec le nombre de demandes. `n`
ouvre la demande par-dessus la conversation. Si vous êtes en train d'écrire à l'agent, tapez d'abord
`ctrl+q` : jusque-là, toutes les touches vont à lui, comme le dit la dernière ligne. `esc` vous ramène à
la conversation, telle que vous l'aviez laissée.

</details>

<details><summary>Un agent attend, mais n’a rien demandé</summary>

Certains agents finissent par « dites-moi quand je peux continuer », sans poser de vraie question. volee
le lit dans leurs derniers mots, en anglais ou en français, et affiche *seems to wait for you* (semble
vous attendre). Si l'agent travaille pour un autre agent, celui-ci a cinq minutes pour répondre avant
vous. Ce n'est qu'une supposition. Ouvrez l'agent, ou écrivez-lui avec `w` : il reçoit vos mots aussitôt.

S'il n'attendait pas, dites-le avec `x`, depuis l'arbre ou dans sa conversation. volee répond `Set aside` (mis
de côté), et n'envoie rien à l'agent. La ligne revient si l'agent le redit.

Une supposition à laquelle personne n'a répondu vieillit. volee la met de côté de lui-même au bout de 24 heures
seulement si vous l'avez choisi, dans [les bonnes pratiques](good-practice.md#une-vieille-supposition).

Une question qu'un agent a posée à l'agent au-dessus de lui, et à laquelle personne n'a répondu, vous revient
aussi. Celle-là n'est pas une supposition, et volee ne la met jamais de côté.

</details>

<details><summary>Vous avez arrêté un agent, et il n’a pas repris</summary>

Vous tapez `esc` pendant qu'un agent fait ce que vous venez de lui dire. S'il ne reprend pas dans la minute, sa
carte et Messages disent `interrupted` (interrompu), sans faire de bruit : vous êtes peut-être en train
d'écrire la suite.

Dans Messages, `1` lui dit de reprendre ce que vous lui avez dit en dernier, et `2` ou `x` met la ligne de côté.
La ligne part d'elle-même dès que l'agent retravaille.

</details>

<details><summary>Une action que personne ne fait</summary>

Dans une [mission](run-a-mission.md), une étape peut être demandée à un nouvel agent qui ne vient jamais, ou qui
est parti. Messages la montre sous `NOBODY DOES IT` (personne ne la fait), et la ligne du haut la compte.

Chaque ligne dit ce qui était demandé et pourquoi. Vous lancez un nouvel agent, vous abandonnez l'action, ou vous
la donnez à un agent libre, quand il y en a un. volee n'en donne aucune à un agent de lui-même, et elles ne font
aucun bruit.

</details>

<details><summary>Sa conversation ne s’ouvre pas dans volee</summary>

Vous avez ouvert cet agent vous-même, dans un terminal ordinaire. Répondez dans ce terminal, ou dans
Messages. Une fois qu'il a votre réponse, vous pouvez [le faire venir dans
volee](../reference/agents.md#larrière-plan).

[Une autre IA](../reference/agents.md#une-ia-qui-nest-pas-dans-cette-liste) qui vous pose une question n'a pas
de conversation dans volee : répondez-lui dans Messages.

</details>

<details><summary>Ce que vous tapez quand une demande arrive</summary>

Dans Messages, volee ignore pendant un instant les touches tapées sur une demande qui vient d'arriver : une
touche destinée à autre chose ne risque donc pas d'y répondre. Vous ne pouvez pas non plus répondre avant que
la demande ait été affichée jusqu'au bout.

Si une demande doit expirer pendant les cinq secondes, votre réponse part tout de suite, et l'écran vous
prévient avant. Si vous quittez volee, les réponses en attente partent aussi tout de suite.

Quittez avec `q` ou `ctrl+c` : volee attend que votre réponse soit arrivée. Si vous fermez la fenêtre du
terminal, une réponse des dernières secondes peut se perdre sans que rien ne le dise. L'agent, lui,
attend toujours.

Si vous fermez Messages (`esc`) avant `↵`, la réponse choisie est oubliée : choisissez-la de nouveau en revenant. Le texte
que vous avez écrit reste : `i` le reprend.

</details>

<details><summary>« Too late », mais la question est toujours dans le terminal</summary>

*Too late* veut dire « trop tard ». Cela arrive quand un message est parvenu à l'agent dans son terminal
pendant que sa question y était : volee croit qu'elle a eu sa réponse. Rien n'est perdu. Répondez dans la
conversation.

</details>

## Ensuite

Il a fini ? [Lisez son travail et fusionnez-le](read-and-merge.md). [Toutes les touches de Messages](../reference/keys.md)

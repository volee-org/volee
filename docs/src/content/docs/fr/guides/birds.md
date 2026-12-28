---
title: Les oiseaux
description: Les mêmes agents, dessinés en oiseaux dans un chêne, la nuit. Ce que chaque oiseau vous dit, et comment changer leur apparence.
---

`b` montre vos agents en oiseaux, la nuit, dans un grand chêne. C'est pour le plaisir : vous n'y apprendrez
rien de plus que sur les autres écrans.

Mais rien n'y est inventé. **Tout ce qui bouge est un fait** : un oiseau qui tisse est un agent au
travail, une enveloppe est un message envoyé.

Pour les voir sans aucun agent, lancez `volee demo`, puis tapez `b`.

<!-- PICTURE: the animation of the oak. -->

## Qui est qui

| L'oiseau | Votre agent |
| --- | --- |
| Le plus gros, avec une huppe, en haut du tronc | Un [lead](roles.md), à la tête des autres |
| Au début d'une branche, avec une écharpe | Un coordinateur, responsable d'un objectif |
| Plus loin sur la même branche, près de son nid | Un worker, chargé d'une partie de cet objectif |
| Seul au début d'une branche | L'unique agent de sa mission |
| Sur une branche sans ruban | Un agent que vous avez ouvert vous-même |
| Un petit dans un nid | Ce qu'un agent a lancé : un assistant, une commande |

Une branche de l'arbre est une mission, c'est-à-dire un objectif et ses agents. Elle porte un ruban à sa
couleur. Un agent a la même couleur ici et dans Messages, et il garde sa place dans l'arbre d'un jour à
l'autre.

## Ce que vous dit un oiseau

| L'oiseau | Votre agent |
| --- | --- |
| Devient rouge, bat des ailes et appelle | Vous attend |
| Tisse son nid | Travaille. Chaque commit ajoute une brindille |
| Dort, avec un `z` | Est au repos, ou sa session est terminée |
| Se tient fièrement près d'un œuf | A fini : il y a quelque chose à lire |
| A un petit coiffé d'une moitié de coquille | Son travail est fusionné |
| A les plumes hérissées | A échoué |
| Vole vers un autre avec une enveloppe | Lui envoie un message |

Quand une mission est close, ses oiseaux s'envolent en V.

## Se déplacer

| Tapez | Pour |
| --- | --- |
| `↑` `↓` `←` `→` | Aller à l'oiseau du dessus, du dessous, ou le long de la branche |
| `↵` | Ouvrir sa conversation |
| `n` | Ouvrir ce qui vous attend |
| `m` | Lire en entier le message de la bulle |
| `esc` | Revenir |

`?` donne les autres touches. Elles sont toutes dans [Les touches](../reference/keys.md#les-oiseaux).

## Voir ce que vous avez manqué

`r` rejoue, en une demi-minute, ce qui s'est passé depuis que vous avez fermé volee : qui a travaillé, qui vous a
appelé, ce qui a été fusionné. `espace` met en pause, `←` et `→` vont d'un moment à l'autre, et `+` remonte plus
loin, jusqu'à une semaine.

## Quand ils apparaissent tout seuls

Après cinq minutes sans une touche, les oiseaux arrivent, comme un écran de veille. N'importe quelle touche ramène
votre écran et ne fait rien d'autre. Ils ne viennent jamais par-dessus une fenêtre, un texte que vous êtes en train
d'écrire ou la conversation d'un agent.

`espace`, `u`, `b` change ce délai. Choisissez *never* (jamais) pour ne plus les voir arriver.

## Changer leur apparence

- `f` change les plumes : l'hirondelle, le rossignol, ou « pompon », une boule de plumes avec une antenne.
- `x` change la façon de les dessiner. Essayez-la si vous voyez des carrés vides.
- Pour arrêter tout ce qui bouge : *animations*, dans les réglages (`,`). L'image reste exacte, mais ne bouge plus.

Il leur faut un terminal en vraies couleurs (*true color*), d'au moins 80 colonnes et 24 lignes. Sinon, vos
agents s'affichent sous forme de liste écrite, et les touches restent les mêmes.

## Ensuite

[Régler volee à votre goût](make-it-yours.md) : les couleurs, les sons, et quand volee vous appelle.

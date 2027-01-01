---
title: Les oiseaux, état par état
description: Les mêmes agents, dessinés en oiseaux dans un chêne, la nuit. Ce que chaque oiseau vous dit, et comment changer leur apparence.
---

`b` montre vos agents en oiseaux, la nuit, dans un grand chêne. C'est pour le plaisir : vous n'y apprendrez
rien de plus que sur les autres écrans.

Mais rien n'y est inventé : un oiseau qui tisse est un agent au travail, une enveloppe est un message
envoyé.

Pour les voir sans aucun agent, lancez `volee demo`, puis tapez `b`.

![volee demo, vu en oiseaux. Un grand chêne la nuit, sous la lune. Le lead est en haut du tronc, les autres le long des branches. Deux oiseaux rose vif battent des ailes, et une bulle dit tour à tour ce que chacun demande. D'autres tissent ou dorment.](../../../../../public/films/birds.webp)
*Les deux oiseaux roses vous attendent. La bulle dit ce que demande l'un, puis l'autre : ici, une autorisation, puis une question.*

## État par état

Regardez d'abord sa posture, puis son nid. La couleur ne fait que confirmer, comme la lumière sur la branche, sous
l'oiseau. Quand vous sélectionnez un oiseau, son état s'affiche en bas de l'écran.

Trois états ont besoin de vous : ils viennent en premier. Un oiseau au repos peut aussi avoir [quelque chose pour
vous](#il-est-au-repos).

<!-- PICTURE: birds, the six states, one small picture for each heading below. -->

### Il vous attend

![Un oiseau aux plumes rose vif, les yeux grands ouverts, bat des ailes sur la branche. La lumière sous lui est rose.](../../../../../public/birds/waiting.webp)

- **À quoi le reconnaître :** il bat des ailes sur place, et ses plumes deviennent rose vif, quelle que soit sa
  couleur habituelle. Une bulle près de lui, comme dans le film ci-dessus, dit ce qu'il demande.
- **Son mot :** *waiting for you* (vous attend), ou *seems to wait* (semble attendre) quand volee ne fait que le
  supposer. Lumière rose.
- **Votre agent :** veut lancer quelque chose, ou vous a posé une question.
- **Vous :** [répondez](answer-an-agent.md). `n` ouvre ce qu'il demande.

### Il est bloqué

![Un oiseau gris, tête basse, toutes les plumes hérissées. Un point d'exclamation orange est au-dessus de lui, et la lumière sous lui est orange.](../../../../../public/birds/blocked.webp)

- **À quoi le reconnaître :** plumes hérissées, tête basse, et un `!` orange au-dessus de lui.
- **Son mot :** *blocked* (bloqué). Lumière orange.
- **Votre agent :** a été interrompu par une erreur. La limite de votre quota n'en est pas une : cet agent [reste éveillé](#éveillé-et-rien-ne-vous-est-demandé).
- **Vous :** allez voir. `↵` ouvre sa conversation.

### Son travail est à lire

![Un oiseau jaune se tient fièrement, poitrine en avant, près d'un œuf blanc entier dans son nid. La lumière sous lui est jaune.](../../../../../public/birds/to-read.webp)

- **À quoi le reconnaître :** poitrine en avant, près d'un œuf entier.
- **Son mot :** *to read* (à lire). Lumière jaune.
- **Votre agent :** a fini, et a laissé des commits, ou un résultat sans commit.
- **Vous :** [lisez son travail](read-and-merge.md) : `esc`, puis `o`.

### Il travaille

![Un oiseau jaune prend une brindille dans son bec, puis se penche pour la poser dans son nid. La lumière sous lui est verte.](../../../../../public/birds/working.webp)

- **À quoi le reconnaître :** la brindille qu'il pose dans son nid.
- **Son mot :** *working* (au travail). Lumière verte.
- **Votre agent :** est au travail.
- **Vous :** rien à faire.

### Son travail est fusionné

![Un oiseau jaune se tient fièrement, poitrine en avant. Il ne reste dans son nid qu'une moitié de coquille blanche. La lumière sous lui est bleu-vert.](../../../../../public/birds/merged.webp)

- **À quoi le reconnaître :** il se tient comme celui dont le travail est à lire, mais il ne reste dans son nid
  qu'une moitié de coquille.
- **Son mot :** *merged* (fusionné). Lumière bleu-vert.
- **Votre agent :** est au repos, et son travail est dans la branche de base.
- **Vous :** rien à faire. Quand sa mission est finie, vous pouvez [la clore](tidy-up.md#clore-une-mission).

### Il est au repos

![Un oiseau gris, tout rond, les yeux fermés, avec un petit z qui monte au-dessus de lui. La lumière sous lui est d'un bleu faible.](../../../../../public/birds/resting.webp)

- **À quoi le reconnaître :** les yeux fermés, avec un `z` qui monte.
- **Son mot :** *resting* (au repos), là où l'arbre de vos agents dit *idle*. Une faible lumière bleue.
- **Votre agent :** a fini son tour. Ou bien sa session est terminée, et il garde sa place parce que sa mission
  est ouverte.
- **Vous :** rien à faire.

### Éveillé, et rien ne vous est demandé

![Un oiseau jaune est posé bien droit sur sa branche, l'œil ouvert et le bec vide. Aucun signe au-dessus de lui.](../../../../../public/birds/awake.webp)

- **À quoi le reconnaître :** il est simplement posé, bien droit, les yeux ouverts et le bec vide. Ni `z`, ni `!`.
- **Son mot :** *idle* (sans rien à faire). Lumière lavande.
- **Votre agent :** est une session qui n'a encore rien dit. Ou bien il a posé une question à l'agent au-dessus
  de lui, et attend cette réponse. Ou bien la limite de votre quota le retient : il n'a pas échoué, et personne ne
  peut rien pour lui tant que la limite n'est pas remise à zéro. Ou bien il a dit qu'il est coincé :
  [lisez ce qu'il a essayé](good-practice.md#un-agent-coincé).
- **Vous :** rien à faire. Rien ne vous est demandé.

Ces postures sont celles de l'hirondelle, les plumes que vous avez au départ. Avec les deux autres, regardez le
nid, la lumière, le `z` et le `!` : ils restent les mêmes.

Dans la rediffusion (`r`, *FILM* à l'écran), un oiseau qui vient d'arriver se tient droit un instant, les yeux
ouverts et le bec vide : on ne sait encore rien de son agent.

Vous connaissez mieux les signes de l'arbre de vos agents ? [Chaque signe, avec son
oiseau](../reference/signs.md#létat-dun-agent).

## Qui est qui

La taille indique le rôle. Une mission garde son côté du tronc d'un démarrage à l'autre, et c'est le même côté
que dans l'arbre de vos agents.

| Image | L'oiseau | Votre agent |
| --- | --- | --- |
| ![](../../../../../public/birds/lead.webp) | Le plus gros, avec une huppe, en haut du tronc | Un [lead](roles.md), un agent qui parle avec vous et suit tout |
| ![](../../../../../public/birds/coordinator.webp) | Au début d'une branche, avec une écharpe | Un coordinateur, un agent qui mène une mission |
| ![](../../../../../public/birds/worker.webp) | Plus petit, plus loin sur la même branche, près de son nid | Un worker, un agent qui fait une tâche dans un projet |
| ![](../../../../../public/birds/alone.webp) | Au début d'une branche, sans écharpe | L'unique agent de sa mission |

Un agent a la même couleur ici et dans Messages. Une calotte pâle distingue deux agents de la même couleur.

## Dans le nid

Le nid, c'est le travail. Il grossit à chaque commit, jusqu'à vingt.

Les petits qui s'y trouvent sont ce que l'agent a lancé : un assistant, une commande.

| Image | Le petit | Ce qui a été lancé |
| --- | --- | --- |
| ![](../../../../../public/birds/little-running.webp) | Appelle, le bec ouvert | Tourne encore |
| ![](../../../../../public/birds/little-ended.webp) | Les yeux fermés, au fond du nid | Est terminé |
| ![](../../../../../public/birds/little-failed.webp) | Rose, avec une croix à la place de l'œil | A échoué |

Quand il y en a trop, un nombre sur le nid dit combien d'autres il contient. Sélectionnez l'oiseau : un petit
cadre les nomme, ceux qui ont échoué d'abord, et dit depuis quand les autres tournent.

Dans une petite fenêtre, les workers d'une mission sont dans le nid de leur coordinateur. Celui qui vous attend y
devient rose aussi.

## Le chêne

| Image | Dans le chêne | Ce que c'est |
| --- | --- | --- |
| ![](../../../../../public/birds/branch-ribbon.webp) | Une branche avec un ruban | Une mission. Le ruban a la couleur de l'écharpe de son coordinateur |
| ![](../../../../../public/birds/branch-plain.webp) | Une branche sans ruban | Des agents hors mission, comme ceux que vous avez ouverts vous-même : trois au plus sur chacune |
| ![](../../../../../public/birds/leaving.webp) | Des oiseaux qui partent ensemble, en V | Leur mission vient d'être close |
| ![](../../../../../public/birds/cut.webp) | Une coupe pâle sur le tronc | La dernière mission close. La coupe fonce à chaque mission close après elle, puis devient un nœud dans l'écorce |
| ![](../../../../../public/birds/letter.webp) | Un oiseau qui vole vers un autre avec une enveloppe | Un message d'un agent à l'autre |

Une mission garde sa place dans le chêne d'un jour à l'autre, tant qu'il y a de la place. Une nouvelle branche
peut pousser d'une ancienne coupe.

## Se déplacer

| Tapez | Pour |
| --- | --- |
| `↑` `↓` `←` `→` | Aller à l'oiseau du dessus, du dessous, ou le long de la branche |
| `↵` | Ouvrir sa conversation |
| `n` | Ouvrir ce qui vous attend |
| `m` | Lire en entier le message de la bulle |
| `S` | Ouvrir les réglages de l'agent sélectionné |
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

- `f` change les plumes : l'hirondelle, le pompon ou le rossignol.
- `x` change la façon de les dessiner. Essayez-la si vous voyez des carrés vides.
- Pour arrêter tout ce qui bouge : *animations*, dans les réglages (`,`). L'image reste exacte, mais ne bouge plus.

Il leur faut un terminal en vraies couleurs (*true color*), d'au moins 80 colonnes et 24 lignes. Sinon, vos
agents s'affichent sous forme de liste écrite, et les touches restent les mêmes.

## Ensuite

[Régler volee à votre goût](make-it-yours.md) : les couleurs, les sons, et quand volee vous appelle.

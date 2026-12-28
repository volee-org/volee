---
title: Mener une mission
description: Suivre un but de la première étape à la fin, avec un agent ou plusieurs.
---

Une **mission**, c'est une chose que vous voulez voir faite : un but, les agents qui y travaillent, et la
liste de ce qu'ils ont à faire. volee en ouvre une chaque fois que vous confiez un travail, même à un
seul agent.

Avec plusieurs agents, l'un d'eux est le **coordinateur** : il partage le but entre les autres, les
**workers**, et les suit. [Les rôles](roles.md) dit quand cela en vaut la peine.

## En lancer une avec un coordinateur

1. Dans volee, tapez `espace`, `a`, `m`, l'un après l'autre.
2. Dans `what` (quoi), écrivez le but. Le coordinateur le découpe lui-même.
3. Dans `repositories`, `espace` coche chaque projet concerné.
4. Lisez la commande sous **WILL RUN** (ce qui va être lancé), puis `↵`.

Vous choisissez ici deux modèles : celui du coordinateur, et, sur les lignes *its agents* (ses agents),
celui des agents qu'il lance.

Si vous avez [un lead](work-with-a-lead.md), un agent qui lance les autres pour vous, dites-lui plutôt le
but : c'est lui qui ouvre la mission.

Le coordinateur a pour consigne de ne pas écrire de code, et volee ne le vérifie pas : il garde le
terminal. Il a aussi pour consigne de ne pas dépasser trois workers à la fois sans votre oui. Chacun
utilise votre quota.

<!-- PICTURE: the window "new mission" with a coordinator, two projects ticked.
     Recorded screen: screen_tests__new_mission_80x24. -->

## Voir où elle en est

`+` sur la mission montre ses étapes. volee les appelle des **actions**.

| Signe | L'action |
| --- | --- |
| `✓` | Est faite : on voit qui l'a faite, et ce que cela a donné |
| `●` | Un agent est dessus |
| `○` | A été demandée. Elle démarre d'elle-même quand un agent est libre |
| `?` | Est proposée par un agent. Elle ne démarre que si vous la choisissez, vous ou l'agent responsable |

`↑` `↓` en choisissent une, et `o` ouvre son résultat en entier.

<!-- PICTURE: the zoom of a mission, with its actions.
     Recorded screen: missions__tests__missions_100x30. -->

## Changer son cours

| Vous aimeriez | Faites ceci |
| --- | --- |
| Ajouter quelque chose | `a` dans la mission, et dites quoi. L'action attend son tour |
| Lancer ce qu'un agent a proposé | `s` sur cette action |
| Dire quelque chose au coordinateur | Sélectionnez-le, `w`, et écrivez |
| Lui donner un nom plus clair | `espace`, `a`, `n`. Sa branche garde le premier nom |

On peut aussi le taper :

```sh
volee mission show refunds     # ses actions, chacune avec son numéro
volee mission ask refunds "Envoie un e-mail une fois le remboursement accepté"
volee mission drop refunds 4   # retire l'action 4 de la liste, si elle n'est pas faite
```

## Une branche par projet

Une mission fait une branche dans chaque projet qu'elle touche, nommée `mission/` suivi du nom de la
mission. Les workers y apportent ce qu'ils font, morceau par morceau. Quand deux d'entre eux changent le
même fichier, volee le dit aux deux avant que cela devienne un conflit.

Vous avez donc **un seul changement à lire par projet**, que deux agents ou six y aient travaillé. Il
apparaît sous **TO READ** (à lire) quand tout le monde a fini. [Lire son travail et le
fusionner](read-and-merge.md)

Rien n'atteint votre propre branche tant que vous n'avez pas fusionné.

## Préparer une version

Si votre projet numérote ses versions avec des étiquettes git, comme `v1.4.0`, volee peut garder au même
endroit ce que l'on trouve pour la prochaine :

```sh
volee fix web "Le menu ne se ferme pas sur un téléphone"
```

La première fois, cette commande ouvre la mission de la prochaine version, `web-1.4.1`. Les fois
suivantes, elle y ajoute. Vous pouvez la taper, et tout agent qui trouve un problème en chemin aussi.

**La publication est sa dernière action, et elle ne démarre jamais d'elle-même.** `V` (`maj` et `v`) sur
la mission montre le numéro, que vous pouvez changer, puis `release` (publier), qui demande votre `y`. Ce
choix est proposé quand il ne reste rien à faire et qu'aucun test n'a échoué. Si volee n'a pas vu les
tests réussir, il le dit avant que vous confirmiez.

**Il affiche *tests not known* (tests : on ne sait pas) ?** volee ne croit qu'une commande simple qui
lance tous les tests, comme `npm test`, après le dernier changement. Avec `npm test | tail`, ou une partie
des tests, il ne peut pas savoir. Demandez à l'agent de les relancer ainsi.

L'agent pousse ensuite les commits, pose l'étiquette et publie. Il a pour consigne de demander votre oui
avant chacune de ces étapes. **volee vérifie qui a lancé la publication, pas que l'agent a demandé.** Un
lead peut en lancer une aussi.

## La terminer

`espace`, `a`, `c` clôt la mission. La fenêtre dit d'abord ce qui s'arrête, ce qui part et ce qui reste.
Son coordinateur ne peut pas la clore, et un lead ne le fait que si vous le demandez.
[Ranger](tidy-up.md#clore-une-mission)

## Quand tout ne se passe pas comme prévu

**Le coordinateur ne dit rien.** Il est au repos pendant que ses workers travaillent : volee le réveille
quand l'un d'eux s'arrête. Ouvrez-le avec `↵` pour lire ce qu'il a dit en dernier.

**Une action dit `no result yet`** (pas encore de résultat). Son agent s'est arrêté sans compte rendu. Ses
commits sont là : lisez-les, ou écrivez-lui avec `w`.

**Une action dit `not received`** (pas reçue). L'agent ne l'a pas eue. `s` sur cette action la renvoie.

**Deux agents s'attendent l'un l'autre.** Dites-le au coordinateur, avec `w` : trancher entre eux, c'est
son travail.

## Ensuite

[Lire son travail et le fusionner](read-and-merge.md), une fois qu'il est prêt.

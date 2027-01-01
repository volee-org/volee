---
title: Comment volee est testé
description: Ce qu'on essaie avant de sortir une version, pourquoi, et ce qui n'est pas couvert.
---

Un outil qui fusionne et qui supprime doit être essayé avant qu'on lui fasse confiance. volee est testé de cinq façons :
chacune trouve ce que les autres laissent passer.

| L'essai | Quand | Ce qu'il trouve |
| --- | --- | --- |
| **Les petits tests** | À chaque changement, sur Linux et macOS | Un morceau du programme qui ne fait pas ce qu'il devrait |
| **Les contrôles du code** | À chaque changement | Une faille connue dans un paquet que volee utilise, un programme qu'un Rust plus ancien ne sait plus construire |
| **Les contrôles de ce site** | À chaque changement du programme ou de ces pages | Une commande, une touche ou un réglage qui n'existe pas, un lien mort, une page qui se casse sur un téléphone |
| **Les parcours** | Avant une version | Ce qui casse quand une personne se sert vraiment de volee, avec de vrais agents |
| **Les mesures** | Avant une version | Une version plus lente, ou plus lourde, que la précédente |

## Les petits tests

Chacun essaie une seule chose, en un instant : une règle, une touche, un écran, une fusion qui doit être refusée. Des
doublures jouent les agents et GitHub ; git, lui, est le vrai, dans des dossiers créés pour le test. Aucun test n'utilise le réseau, ni un compte.

Ils se lancent tout seuls sur GitHub, à chaque changement proposé. **S'ils échouent, le changement n'entre pas.**

*Pourquoi cela ne suffit pas :* une doublure ne fait que ce à quoi nous avons pensé. Le vrai agent peut faire autre chose.

## Les contrôles de ce site

Une page peut se tromper, elle aussi. Les commandes, les touches et les réglages nommés ici sont comparés au programme
lui-même, et chaque page en français à sa page en anglais. Le site est ensuite ouvert dans Chromium, Firefox et WebKit, à la taille d'un
ordinateur et d'un téléphone, et utilisé au clavier seul.

*Pourquoi cela ne suffit pas :* ils voient un nom qui n'existe pas, pas une phrase fausse. Il faut que quelqu'un lise.

## Les parcours

Un parcours est un script qui fait ce que vous faites. Il ouvre volee, tape sur les touches, et fait travailler de vrais agents
Claude Code dans des projets d'essai. Par exemple :

1. Un agent demande une autorisation.
2. Le script ouvre Messages, tape `1`, puis `↵`.
3. Il lit, dans l'historique de l'agent et sur le disque, ce qui lui a été répondu.

D'autres répondent à une question, fusionnent un travail, font modifier le même fichier par deux workers, coupent un agent et le
reprennent, ou closent une mission et regardent ce qui reste sur le disque.

**La preuve ne vient jamais de ce que dit un agent.** Elle vient de git, des fichiers, de l'historique de l'agent et de ce que volee a noté.

**Ils ne touchent à rien chez la personne qui les lance** : un compte d'essai séparé, leur propre volee, et sur macOS une barrière qui
interdit d'écrire dans les réglages de cette personne.

Pour une version corrective, nous lançons les parcours principaux et ceux qui touchent aux parties modifiées. Pour toute autre
version, nous lançons toute la liste. Ceux qui ont besoin de Rex, un multiplexeur de terminal, sont laissés de côté sauf si une personne les demande.

### Quand un parcours échoue

- **Si quelque chose qui marchait ne marche plus,** la version ne sort pas avant d'être corrigée.
- **Si la version précédente échoue aussi, ou si seule la formulation du modèle est en cause,** nous rejouons le parcours pour
  le prouver. La version peut alors sortir, et le défaut est noté pour la suivante.
- **Si personne ne sait l'expliquer,** la version attend.

## Les mesures

La nouvelle version et la précédente reçoivent la même charge à tour de rôle, avec jusqu'à 40 agents inventés. Nous comparons le
processeur et la mémoire qu'elles utilisent, et le temps qu'une demande met à arriver à l'écran. Ce qui a empiré est corrigé, ou
écrit dans le compte rendu de la version, et une personne décide.

## Ce qui n'est pas couvert

- **Une vraie fusion sur GitHub.** Les parcours fusionnent dans des projets qui ne sont que sur la machine. Une doublure joue GitHub.
- **Les autres hébergeurs de code, et GitHub Enterprise.** Aucun parcours ne s'en sert.
- **Les parcours sur Linux.** Ils sont faits pour un Mac. Sur Linux, les petits tests tournent à chaque changement.
- **Les agents autres que Claude Code.** Aucun parcours n'en fait travailler un.
- **Le prochain Claude Code.** Il change souvent. Une version de volee est essayée avec celui du jour.
- **La qualité du travail de vos agents.** Les parcours montrent que volee fait sa part, pas qu'un agent écrit du bon code.

Des tests montrent des défauts, jamais qu'il n'y en a aucun. Les limites connues de chaque version sont dans le [journal des
versions](../../../../../../CHANGELOG.md) (en anglais).

## Voir par vous-même

- [Les parcours](../../../../../../journeys/README.md) (en anglais), un par un, avec ce que chacun couvre.
- [Ce qu'une version doit réussir](../../../../../../RELEASING.md) (en anglais) avant de sortir.
- [Les contrôles de chaque changement](https://github.com/volee-org/volee/actions) (en anglais), avec leurs résultats.

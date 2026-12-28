---
title: Avec tmux, Rex, tuios ou herdr
description: Ce que volee apporte quand vous travaillez dans un multiplexeur, et les limites de chacun.
---

Un multiplexeur est un programme qui réunit plusieurs terminaux dans une seule fenêtre. **volee n'en a pas besoin** : dans
un terminal ordinaire, vous voyez vos agents, vous leur répondez, vous les ouvrez et vous fusionnez. Il y a seulement [une
étape de plus](agents.md#larrière-plan) pour ouvrir un agent que vous avez lancé vous-même dans une autre fenêtre.

Dans Rex, tmux, tuios ou herdr, volee ajoute une chose : `p` vous emmène à l'agent, dans son propre panneau. Si l'agent n'a
pas de panneau, volee lui ouvre un onglet. Vous pouvez fermer cet onglet : l'agent continue.

Par exemple, un agent travaille dans une fenêtre tmux, et volee est dans une autre. `↵` ouvre sa conversation dans volee. `p`
amène tmux à sa fenêtre.

## Ce que chacun permet

| Ce que vous pouvez faire | Rex | tmux | tuios | herdr |
| --- | --- | --- | --- | --- |
| Aller dans le panneau d'un agent (`p`) | oui | oui | oui | oui |
| Ouvrir sa conversation dans volee (`↵`) | oui | oui | oui | oui |
| Mettre fin à un agent | oui | oui | oui | oui |
| Où s'ouvre une commande qu'un agent propose | un panneau flottant | un panneau flottant | une fenêtre | un panneau à côté |
| Essayé avec | 0.1.0 (build 2181) | 3.8 | 0.12.1 | 0.8.2 |

Zellij n'est pas dans la liste, mais volee y marche comme dans un terminal ordinaire.

## Comment volee connaît le panneau

Quand une session démarre, le [lien avec votre agent](agents.md#ce-que-volee-écrit-dans-ses-réglages) dit à volee dans quel
panneau elle est. Pour une session démarrée avant la création de ce lien, volee ne peut que le deviner d'après le dossier. Il le
dit, et **ne lit ni ne tape jamais dans un panneau qu'il a seulement deviné**.

Tant qu'une conversation est ouverte dans volee, le panneau prend la taille de la fenêtre. Il retrouve la sienne quand vous
fermez.

## `p` ou `maj+entrée`

Les deux font la même chose. Mais beaucoup de terminaux ne distinguent pas `maj+entrée` de `entrée`, qui
ouvre l'agent dans volee : si c'est le cas du vôtre, prenez `p`. Dans tmux, ces deux lignes font marcher `maj+entrée` :

```sh
set -g extended-keys on
set -g extended-keys-format csi-u
```

## Rex

Pour aller dans un panneau d'une autre session Rex, Remote Control doit être activé dans Rex. S'il ne l'est pas, volee dit
quelle session ouvrir.

## tmux

- Pour copier à la souris, il faut `set -g mouse on`. Par SSH, tmux 3.2 ou plus récent passe le texte à votre terminal.
- L'historique d'une conversation remonte aussi loin que `history-limit`.
- Les panneaux flottants demandent tmux 3.7. Avec une version plus ancienne, volee partage la fenêtre en deux.
- Pour un agent dans une session qu'aucun terminal ne montre, volee donne la commande qui l'ouvre.

## tuios

- Un nouvel onglet est une fenêtre dans le premier espace de travail libre. Si les neuf sont pris, il s'ouvre dans celui où
  vous êtes.
- Avec tuios 0.12.1, une lettre tapée vite dans une conversation peut se perdre quand la machine est très chargée, et volee
  ne peut pas le savoir : relisez votre ligne avant `entrée`. tuios dit que la 0.13.1 le corrige. volee n'a pas été essayé
  avec cette version.

## herdr

Dans une conversation ouverte dans volee, l'agent reçoit `maj+entrée` comme un simple `entrée`, et votre texte part. Pour
aller à la ligne, tapez `ctrl+j`.

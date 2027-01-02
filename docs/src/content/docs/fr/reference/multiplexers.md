---
title: "Adaptateurs : tmux, Rex, tuios, herdr"
description: Ce que volee apporte quand vous travaillez dans un multiplexeur, comment il choisit, et les limites de chacun.
---

**volee marche seul, dans n'importe quel terminal.** Si vous utilisez aussi un multiplexeur, un programme qui réunit
plusieurs terminaux dans une seule fenêtre, volee sait lui parler. La pièce qui s'en charge est un *adaptateur* : chaque
adaptateur permet à volee de piloter un outil précis. Il sait trouver le panneau d'un agent, l'afficher et y ouvrir une
commande.

Il y en a quatre pour les multiplexeurs : Rex, tmux, tuios et herdr. volee lui-même marche sur macOS et Linux.

Par exemple, un agent travaille dans une fenêtre tmux, et volee est dans une autre. `↵` ouvre sa conversation dans volee. `p`
amène tmux à sa fenêtre.

## volee choisit seul

Il n'y a rien à régler.

- **Celui où vous êtes.** Chaque multiplexeur laisse une marque dans les terminaux qu'il ouvre, et volee la lit. Si l'un
  tourne dans l'autre, comme tmux dans Rex, c'est celui de l'intérieur qui compte.
- **Celui où est votre agent.** Pour trouver un agent, volee interroge tous ceux qui sont sur votre machine.

## Ce qu'un adaptateur apporte

| Ce que vous faites | Dans un terminal ordinaire | Avec un adaptateur |
| --- | --- | --- |
| Voir vos agents, leur répondre, leur écrire, fusionner | oui | oui |
| Ouvrir la conversation d'un agent lancé depuis volee | oui | oui |
| Ouvrir celle d'un agent que vous avez lancé dans une autre fenêtre | après l'avoir passé en arrière-plan, plus bas | oui, tout de suite |
| Mettre fin à ce même agent depuis volee | de même. Ou `/exit`, dans sa fenêtre | oui |
| Aller dans le panneau d'un agent (`p`) | non | oui. S'il n'en a pas, volee lui ouvre un onglet |
| Lancer un agent | en arrière-plan | dans un onglet |
| Une commande qu'un agent propose | elle est écrite, à vous de la copier | elle est déjà tapée dans un panneau : vous tapez `entrée` |
| Votre éditeur, ou lazygit | à la place de volee, jusqu'à ce que vous le fermiez | dans un panneau à côté |

**Pour passer un agent en arrière-plan**, allez dans sa fenêtre et, quand la zone de saisie est vide, tapez `←`. Claude
Code continue la conversation sans cette fenêtre, et `↵` l'ouvre dans volee.

Vous pouvez fermer un onglet que volee a ouvert avec `p` : l'agent continue.

## Ce que chacun permet

Avec les quatre, vous allez dans le panneau d'un agent, vous ouvrez sa conversation dans volee et vous y mettez fin. Une
seule chose diffère :

| Adaptateur | Rex | tmux | tuios | herdr |
| --- | --- | --- | --- | --- |
| Où s'ouvre une commande qu'un agent propose | un panneau flottant | un panneau flottant | une fenêtre | un panneau à côté |
| Essayé avec | 0.1.0 (build 2181) | 3.8 | 0.12.1 | 0.8.2 |

Il n'y en a pas pour Zellij : volee y marche comme dans un terminal ordinaire.

**Le vôtre n'y est pas ?** Vous pouvez proposer un adaptateur : [par où commencer](../../project/contributing.md#add-an-adapter) (en anglais).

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
- Avec tuios 0.12.1, sur une machine très chargée, une lettre tapée vite peut se perdre : relisez votre ligne avant `entrée`.

## herdr

herdr existe en programme de terminal, *Herdr TUI*, et en application. L'adaptateur marche avec le programme de terminal.
Les deux [ne partagent pas leurs agents](https://herdr.dev/) (en anglais).

Dans une conversation ouverte dans volee, l'agent reçoit `maj+entrée` comme un simple `entrée`, et votre message est envoyé aussitôt. Pour
aller à la ligne, tapez `ctrl+j`.

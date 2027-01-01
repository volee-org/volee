---
title: Mettre à jour, revenir en arrière
description: Comment mettre volee à jour pendant que vos agents travaillent, et comment revenir à une version plus ancienne.
---

## Mettre à jour

Relancez l'installeur, puis la partie de volee qui tourne en arrière-plan, le daemon :

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
volee daemon stop && volee daemon start
```

Vos agents continuent. Pendant que le daemon est arrêté, un agent qui a besoin de vous le demande dans son propre terminal.

Quittez ensuite chaque volee ouvert avec `q`, puis rouvrez-le. Tant que vous ne l'avez pas fait, il tourne avec
l'ancienne version et affiche `STALE` (périmé) en haut.

Lisez d'abord [Les nouveautés](../project/whats-new.md) : certaines versions changent une touche, ou le format de la
mémoire de volee.

:::note
Si votre volee est en 0.22.0 ou plus ancien, `volee daemon stop` rend la main avant que le daemon soit arrêté. Attendez
quelques secondes avant de le relancer.
:::

## Avant de mettre à jour, si vous risquez de vouloir revenir

Certaines versions changent la base de données la première fois qu'elles l'ouvrent. Un volee plus ancien refuse ensuite de
démarrer et dit que la base est plus récente que ce qu'il sait lire. Copiez donc la mémoire de volee **avant** de mettre à
jour, tous les volee fermés. `volee --version` dit la version que vous avez : mettez son numéro dans les noms, ici
`0.29.0`.

```sh
volee daemon stop
cp -Rp ~/.local/state/volee/daemon ~/volee-state-0.29.0
cp -Rp ~/.config/volee ~/volee-config-0.29.0
```

**Ne copiez jamais vers un nom qui existe déjà** : la nouvelle copie irait à l'intérieur de l'ancienne sans
avertissement, et c'est l'ancienne que vous retrouveriez en revenant en arrière.

<!-- re-read with the next release: the next release does not change the database: its number does not join this list.
-->

Les versions qui changent la base sont 0.22.0, 0.23.0, 0.24.0, 0.26.0 et 0.30.0.

## Revenir à une version plus ancienne

<!-- re-read with the next release: going back from the next release: still stop the daemon and copy the folder first.
The version before does not know a setting chosen in volee over a line of config.lua, so that choice does not count
there; and an installation made with the next release has the automatic review on again under the version before. -->

1. Fermez tous les volee, puis arrêtez le daemon : `volee daemon stop`.
2. Si une des versions ci-dessus est entre les deux, remettez vos copies à la place des deux dossiers. Ici, de la 0.30.0 à
   la 0.29.0. Les deux premiers noms ne doivent pas encore exister :

   ```sh
   mv ~/.local/state/volee/daemon ~/volee-state-0.30.0
   mv ~/.config/volee ~/volee-config-0.30.0
   cp -Rp ~/volee-state-0.29.0 ~/.local/state/volee/daemon
   cp -Rp ~/volee-config-0.29.0 ~/.config/volee
   ```

3. Lancez l'installeur de la version que vous voulez. Son numéro est dans l'adresse :

   ```sh
   curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/download/v0.29.0/volee-cli-installer.sh | sh
   ```

4. Tapez `volee`.

Ce que volee a noté depuis la copie est perdu. Vos agents, vos projets et vos branches ne sont pas touchés.

Si votre `config.lua` contient un réglage que l'ancienne version ne connaît pas, elle refuse le fichier et tourne avec les
valeurs de départ. `volee config check` donne la ligne à enlever.

:::caution
Ne revenez pas à une version plus ancienne que la 0.25.0 tant que des missions sont ouvertes : elles peuvent perdre leur liste
d'actions.
:::

## Enlever volee

Suivez ces étapes pour enlever [tout ce que volee a écrit](../start/security.md#tout-enlever).

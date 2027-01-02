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

Les versions qui changent la base sont 0.22.0, 0.23.0, 0.24.0, 0.26.0, 0.30.0 et 0.32.0. Entre deux d'entre elles,
rien ne change : la 0.30.0 ouvre la base de la 0.31.0, et la 0.32.0 ouvre celle de la 0.33.0 et de la 0.34.0. Aucune
version d'avant la 0.32.0 n'ouvre la base de la 0.32.0 : elle dit `the database schema is version 19, newer than the
version 17 this volee supports`.

## Revenir à une version plus ancienne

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

Un volee plus ancien ne connaît pas ce qu'un plus récent a ajouté, et n'en dit rien :

- **Avant la 0.34.0**, les explications d'un changement et la langue de l'IA que vous avez choisie sont ignorées.
  Elles sont gardées dans des fichiers à côté de la base. La session de relecture de ces versions a un shell :
  [ce que cela veut dire](../start/security.md#de-la-0190-à-la-0330-mettez-à-jour-si-vous-utilisez-la-relecture-par-ia).
- **Avant la 0.33.0**, un [lead](../guides/roles.md) à qui vous avez donné un autre nom reprend le nom de son lancement, et les fichiers
  que vous avez marqués comme lus et vos remarques restent où ils sont, sans être lus.
- **Avant la 0.31.0**, un réglage que vous avez choisi dans volee par-dessus une ligne de `config.lua` ne compte
  pas : la ligne l'emporte. Une installation faite avec la 0.31.0 ou une version suivante retrouve la relecture
  automatique activée.
- **Avant la 0.25.0**, évitez de revenir en arrière tant que des missions sont ouvertes : elles peuvent perdre leurs
  actions.

Un volee plus ancien ignore aussi tout un `config.lua` qui a un nom qu'il ne connaît pas, comme `ai`, `practice` ou
`share`.

Si votre `config.lua` contient un réglage que l'ancienne version ne connaît pas, elle refuse le fichier et tourne avec les
valeurs de départ. `volee config check` donne la ligne à enlever.

:::caution
Ne revenez pas à une version plus ancienne que la 0.25.0 tant que des missions sont ouvertes : elles peuvent perdre leur liste
d'actions.
:::

## Enlever volee

Suivez ces étapes pour enlever [tout ce que volee a écrit](../start/security.md#tout-enlever).

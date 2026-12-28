---
title: Installation
description: Ce qu'il faut à volee, les façons de l'installer, où il range ses fichiers, et comment l'enlever.
---

Une seule commande installe volee :

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

**Vous verrez** `Type volee to start` (tapez volee pour commencer). Ouvrez un nouveau terminal, puis
suivez les [Premiers pas](first-steps.md) : ils relient aussi votre agent. Le reste de cette page est
là en cas de besoin.

## Ce qu'il vous faut

| Programme | Version | Pour vérifier |
| --- | --- | --- |
| macOS, ou Linux avec glibc 2.35 | Apple Silicon, Intel, x86_64 ou ARM64 | Ubuntu 22.04, Debian 12 et Fedora 36 sont assez récents |
| [Claude Code](https://code.claude.com), l'agent que volee prend en charge aujourd'hui | 2.1.330 ou plus récent | `claude --version` |
| git | 2.40 ou plus récent | `git --version` |

Sur Windows, volee ne marche pas.

Ceux-ci sont facultatifs. volee s'en sert s'ils sont là :

| Programme | Ce qu'il apporte |
| --- | --- |
| [`gh`](https://cli.github.com), connecté avec `gh auth login` | Fusionner un projet qui est sur GitHub, et le numéro de ses pull requests |
| [delta](https://github.com/dandavison/delta) | Des diffs avec le code en couleurs |
| [lazygit](https://github.com/jesseduffield/lazygit) | Une autre façon de regarder un changement |
| [Rex, tmux, tuios ou herdr](../../reference/multiplexers.md) | Aller au panneau d'un agent |

## Ce que fait l'installeur

Il choisit le programme pour votre machine, et le pose dans `~/.local/bin`. Si ce dossier n'est pas
dans votre `PATH`, il ajoute une ligne aux fichiers de votre shell. Il ne démarre rien, et ne touche
pas à votre agent.

**Il vérifie que le téléchargement est arrivé entier**, avec la commande `sha256sum`. Certains Mac ne
l'ont pas. L'installeur dit alors `skipping sha256 checksum verification`, et installe volee sans
cette vérification. Pour la faire vous-même, installez [à la main](#à-la-main).

**Pour le lire avant**, remplacez le `sh` de la fin de la commande par `less`.

**Pour choisir le dossier, et ne pas toucher aux fichiers de votre shell :**

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh \
  | VOLEE_CLI_INSTALL_DIR="$HOME/tools/bin" VOLEE_CLI_NO_MODIFY_PATH=1 sh
```

## D'autres façons d'installer

### À la main

Prenez l'archive de votre machine sur la
[page des versions](https://github.com/volee-org/volee/releases), et le fichier `.sha256` à côté. Les
deux doivent donner le même long numéro :

```sh
shasum -a 256 volee-cli-aarch64-apple-darwin.tar.xz
cat volee-cli-aarch64-apple-darwin.tar.xz.sha256
```

Ouvrez ensuite l'archive, et mettez `volee` dans un dossier de votre `PATH`.

| Votre machine | L'archive |
| --- | --- |
| macOS, Apple Silicon | `volee-cli-aarch64-apple-darwin.tar.xz` |
| macOS, Intel | `volee-cli-x86_64-apple-darwin.tar.xz` |
| Linux, x86_64 | `volee-cli-x86_64-unknown-linux-gnu.tar.xz` |
| Linux, ARM64 | `volee-cli-aarch64-unknown-linux-gnu.tar.xz` |

### Depuis le code source

Avec Rust 1.90 ou plus récent. C'est aussi la solution pour un Linux dont la glibc est plus ancienne,
ou qui n'en a pas, comme Alpine :

```sh
cargo install --locked --git https://github.com/volee-org/volee volee-cli
```

## Vérifier que tout marche

```sh
volee --version
volee doctor
```

`volee doctor` dit ce qui est là et ce qui manque, et ne change rien. Avant le premier démarrage, il
manque des lignes, **et c'est normal**. Voici celles à lire, raccourcies :

```text
  ok       claude 2.1.346 (Claude Code)
  ok       git 2.50.1
  optional gh: not found. ...
  hooks    not set up for the account ...
  daemon   not answering on 127.0.0.1:47835 ...
```

Après le premier démarrage, les deux dernières ont changé :

```text
  hooks    the account's hooks cover every session ...
  daemon   hook server answers on 127.0.0.1:47835
```

*hooks* est le lien avec votre agent, et *daemon* la partie de volee qui écoute en arrière-plan. Seule
une ligne qui dit `MISSING` (absent) empêche volee de marcher.

## Relier votre agent

**Vous n'avez rien à faire ici** : la première fois que vous tapez `volee`, il le fait avec vous. Si
vous avez passé cette étape, ou pour un script, à la main :

```sh
volee agents setup --dry-run   # dit ce qui serait écrit
volee agents setup             # l'écrit
```

Cette commande ajoute les lignes de volee aux réglages de votre agent, et garde le reste. Une session
déjà ouverte les prend à son prochain tour. [Ce qu'elle écrit,
exactement](../../reference/agents.md#what-volee-writes-in-its-settings)

## Compléter les commandes avec tab

Lancez la ligne de votre shell, et relancez-la après une mise à jour, pour que les nouvelles commandes
se complètent aussi :

```sh
volee completions fish > ~/.config/fish/completions/volee.fish
volee completions zsh > "${fpath[1]}/_volee"
volee completions bash > ~/.local/share/bash-completion/completions/volee
```

`elvish` et `powershell` marchent aussi.

## Où volee range ses fichiers

| Quoi | Où |
| --- | --- |
| Vos réglages | `~/.config/volee` |
| Sa mémoire : ce qu'il a vu, ce que vous avez décidé, ses journaux | `~/.local/state/volee/daemon` |
| Le programme | `~/.local/bin/volee`, ou là où `XDG_BIN_HOME` ou `XDG_DATA_HOME` le dit si vous en avez défini une. `command -v volee` le montre |

[Une variable](../../reference/environment.md) déplace chacun des deux premiers. C'est aussi ainsi qu'un
deuxième volee tourne à côté du premier, sans rien partager avec lui.

## Mettre à jour, revenir en arrière, enlever

- **Mettre à jour** : relancez l'installeur. [La marche à suivre complète](../../reference/update.md),
  avec le retour à une version plus ancienne.
- **Enlever** : [tout ce que volee a écrit](security.md#tout-enlever), y compris ce que
  l'installeur a laissé. Vos projets et vos branches restent tels quels.

## Ensuite

[Premiers pas](first-steps.md) : du premier coup d'œil à la première fusion.

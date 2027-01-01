---
title: Installation
description: Ce qu'il faut à volee, les façons de l'installer, où il range ses fichiers, et comment l'enlever.
---

Une seule commande suffit :

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

**Vous verrez** `Type volee to start` (tapez volee pour commencer). Ouvrez un nouveau terminal, puis
suivez les [Premiers pas](first-steps.md) : vous y relierez aussi votre agent. Le reste de cette page
ne sert qu'en cas de besoin.

## Ce qu'il vous faut

| Programme | Version | Pour vérifier |
| --- | --- | --- |
| macOS, ou Linux | Sur Linux, la bibliothèque système glibc 2.35 ou plus récente : Ubuntu 22.04, Debian 12, Fedora 36. Processeurs Apple Silicon, Intel, x86_64 et ARM64 | Sur Linux, `ldd --version` |
| [Claude Code](https://code.claude.com) | 2.1.330 ou plus récente | `claude --version` |
| git | 2.40 ou plus récente | `git --version` |

volee ne marche pas sur Windows.

Les programmes suivants sont facultatifs. volee s'en sert s'ils sont là :

| Programme | Ce qu'il apporte |
| --- | --- |
| [`gh`](https://cli.github.com), connecté avec `gh auth login` | Fusionner dans un projet hébergé sur GitHub, et voir le numéro de ses pull requests (les demandes de fusion) |
| [delta](https://github.com/dandavison/delta) | Voir les changements (le « diff ») avec le code en couleurs |
| [lazygit](https://github.com/jesseduffield/lazygit) | Une autre façon de regarder un changement |
| [Rex, tmux, tuios ou herdr](../reference/multiplexers.md) | Aller dans le panneau où tourne un agent |

## Ce que fait l'installeur

Il télécharge le programme fait pour votre machine et le pose dans `~/.local/bin`. Si ce dossier n'est
pas dans votre `PATH`, la liste des dossiers où votre terminal cherche les commandes, il ajoute une
ligne aux fichiers de votre shell. Il ne démarre rien et ne touche pas à votre agent.

**Il vérifie que le téléchargement est arrivé entier**, avec la commande `sha256sum`. Certains Mac ne
l'ont pas. L'installeur affiche alors `skipping sha256 checksum verification` et installe volee sans
cette vérification. Pour la faire vous-même, installez [à la main](#à-la-main).

**Pour lire l'installeur avant de le lancer**, remplacez le `sh` de la fin de la commande par `less`.

**Pour choisir le dossier et ne pas toucher aux fichiers de votre shell :**

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh \
  | VOLEE_CLI_INSTALL_DIR="$HOME/tools/bin" VOLEE_CLI_NO_MODIFY_PATH=1 sh
```

## D'autres façons d'installer

### À la main

Téléchargez l'archive de votre machine depuis la
[page des versions](https://github.com/volee-org/volee/releases), avec le fichier `.sha256` qui
l'accompagne. Ces deux commandes doivent afficher le même long numéro :

```sh
shasum -a 256 volee-cli-aarch64-apple-darwin.tar.xz
cat volee-cli-aarch64-apple-darwin.tar.xz.sha256
```

Ouvrez ensuite l'archive et mettez `volee` dans un dossier de votre `PATH`.

| Votre machine | L'archive |
| --- | --- |
| macOS, Apple Silicon | `volee-cli-aarch64-apple-darwin.tar.xz` |
| macOS, Intel | `volee-cli-x86_64-apple-darwin.tar.xz` |
| Linux, x86_64 | `volee-cli-x86_64-unknown-linux-gnu.tar.xz` |
| Linux, ARM64 | `volee-cli-aarch64-unknown-linux-gnu.tar.xz` |

### Depuis le code source

Il faut Rust 1.90 ou plus récent. C'est aussi la solution sur un Linux dont la glibc est trop
ancienne, ou qui n'en a pas, comme Alpine :

```sh
cargo install --locked --git https://github.com/volee-org/volee volee-cli
```

## Vérifier que tout marche

```sh
volee --version
volee doctor
```

`volee doctor` dit ce qui est en place et ce qui manque, sans rien changer. Avant le premier
démarrage, certaines lignes signalent un manque, **et c'est normal**. Voici celles à lire, raccourcies :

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

*hooks* est le lien avec votre agent, *daemon* la partie de volee qui écoute en arrière-plan. volee ne
peut pas marcher si une ligne dit `MISSING` (absent). Les autres manques ne l'en empêchent pas.

## Relier votre agent

<!-- remove with the next release: where to type volee the first time. The session of the AI starts in an empty
folder of volee's own. -->

**Vous n'avez rien à faire ici** : [la première fois que vous tapez `volee`](first-start.md), il le fait avec vous.
Tapez-le dans un dossier vide : [les commandes à copier](first-steps.md#ouvrir-volee-pour-la-première-fois).

Si vous avez sauté cette étape, ou dans un script, lancez :

```sh
# Dit ce qui serait écrit :
volee agents setup --dry-run
# L'écrit :
volee agents setup
```

La seconde commande ajoute les lignes de volee aux réglages de votre agent et garde le reste. Une
session déjà ouverte en tient compte dès votre message suivant. [Ce qu'elle écrit,
exactement](../reference/agents.md#ce-que-volee-écrit-dans-ses-réglages)

## Compléter les commandes avec tab

Lancez les deux lignes de votre shell. Relancez la seconde après chaque mise à jour, pour compléter aussi les
nouvelles commandes :

```sh
# fish
mkdir -p ~/.config/fish/completions
volee completions fish > ~/.config/fish/completions/volee.fish

# zsh
mkdir -p ~/.zfunc
volee completions zsh > ~/.zfunc/_volee

# bash
mkdir -p ~/.local/share/bash-completion/completions
volee completions bash > ~/.local/share/bash-completion/completions/volee
```

**Avec zsh**, mettez aussi ceci au début de `~/.zshrc`, une seule fois, puis ouvrez un nouveau terminal :

```sh
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

**Avec bash**, il faut le paquet `bash-completion`.

`elvish` et `powershell` marchent aussi.

## Où volee range ses fichiers

| Quoi | Où |
| --- | --- |
| Vos réglages | `~/.config/volee` |
| Sa mémoire : ce qu'il a vu, ce que vous avez décidé, ses journaux | `~/.local/state/volee/daemon` |
| Le programme | `~/.local/bin/volee`, ou le dossier indiqué par `XDG_BIN_HOME` ou `XDG_DATA_HOME`, si l'une de ces variables est définie. `command -v volee` le montre |

Vous pouvez déplacer les deux premiers, chacun avec [une variable](../reference/environment.md). C'est aussi
ce qui permet de faire tourner un deuxième volee à côté du premier, sans qu'ils partagent rien.

## Mettre à jour, revenir en arrière, enlever

- **Mettre à jour** : relancez l'installeur. [La marche à suivre](../reference/update.md) explique
  aussi comment revenir à une version plus ancienne.
- **Enlever** : [tout ce que volee a écrit](security.md#tout-enlever), y compris ce que
  l'installeur a laissé. Vos projets et vos branches ne changent pas.

## Ensuite

- [Premiers pas](first-steps.md) : de votre premier regard sur l'écran à votre première fusion.
- [Le premier démarrage](first-start.md) : comment volee trouve vos projets, et ce qu'il lit.

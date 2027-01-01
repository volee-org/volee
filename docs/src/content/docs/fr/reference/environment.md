---
title: Les variables d'environnement
description: Les variables que volee lit, et celles qu'il met dans vos agents.
---

Vous pouvez vous passer de toutes ces variables. La partie de volee qui tourne en arrière-plan, le daemon, garde les variables de la
commande qui l'a lancée : après un changement, lancez `volee daemon stop`. La commande `volee` le relance ensuite, avec
la nouvelle valeur.

Par exemple, voici comment lancer un deuxième volee, qui ne partage rien avec le premier :

```sh
export VOLEE_CONFIG_DIR=~/volee-trial/config
export VOLEE_STATE_DIR=~/volee-trial/state
volee
```

Il trouve lui-même un [port](settings.md#hooks) libre, sauf si ses réglages en fixent un.

## Où volee range ses fichiers

| Variable | Ce que c'est | Au départ |
| --- | --- | --- |
| `VOLEE_CONFIG_DIR` | Vos réglages | `~/.config/volee` |
| `VOLEE_STATE_DIR` | La mémoire de volee et ses journaux | `~/.local/state/volee/daemon` |
| `VOLEE_SOCKET` | Par où l'écran et le daemon se parlent | `volee.sock`, dans le dossier ci-dessus |

volee tient compte aussi de `XDG_CONFIG_HOME` et de `XDG_STATE_HOME`.

## Comment il se comporte

| Variable | Ce qu'elle fait |
| --- | --- |
| `VOLEE_LOG` | Ce que le daemon écrit dans ses journaux : `info` si vous ne dites rien, `debug` pour en avoir plus |
| `VOLEE_COMMAND` | Le nom de la commande, quand vous lancez volee par un script d'un autre nom : volee propose alors des commandes que vous pouvez taper |
| `VOLEE_SETUP_MODEL` | Le modèle de l'IA qui aide au premier démarrage, quand on l'ouvre depuis l'écran |
| `VOLEE_BIRDS_AFTER_MS` | Pour un essai : quand les oiseaux arrivent, en millisecondes |
| `VOLEE_AGENT_REGISTRY` | Un fichier qui dit qui travaille pour qui, [écrit par un autre outil](#un-registre-dagents-extérieur) |

## Pour un essai

Ces variables raccourcissent un délai ou réduisent une taille des [bonnes pratiques](../guides/good-practice.md), pour
voir en quelques minutes ce qui prend des heures. Le daemon les lit une fois, à son lancement. Une valeur qui n'est
pas un nombre est ignorée.

| Variable | Ce qu'elle change | Sans elle |
| --- | --- | --- |
| `VOLEE_GUESSED_WAIT_OLD_SECS` | Au bout de combien de secondes une attente que volee ne faisait que supposer est vieille | 24 heures |
| `VOLEE_CLOSE_AFTER_SECS` | Combien de secondes après sa fin une mission finie est close, là où vous l'avez choisi. Jamais moins de 10 | 10 minutes |
| `VOLEE_FRESH_HEAVY_TOKENS` | À partir de combien de tokens la conversation d'un [lead](../guides/roles.md) est lourde, quel que soit son modèle | 200 000 à 300 000, selon le modèle |
| `VOLEE_FRESH_QUIET_SECS` | Après votre accord pour une conversation neuve, combien de secondes depuis votre dernier mot au lead volee attend | 2 minutes |
| `VOLEE_SHARE_HOLD_SECS` | Combien de secondes au plus l'action suivante d'une mission est retenue, tant que des suites de tests entières tournent. Jamais plus de 15 minutes | 15 minutes |

## Ce que volee met dans vos agents

| Variable | Ce que c'est |
| --- | --- |
| `VOLEE_LAUNCH` | Le numéro du lancement, dans chaque agent que volee lance et dans ce que cet agent lance |
| `VOLEE_REVIEW` | `1` dans les sessions que volee ouvre pour une relecture ou une description |
| `VOLEE_HOOK` | `1` dans les lignes que volee écrit dans les réglages de votre agent, pour les reconnaître |

Ne les définissez pas vous-même.

## Ce que volee lit des autres

| Variable | Pour quoi faire |
| --- | --- |
| `CLAUDE_CONFIG_DIR` | Où Claude Code range ses fichiers, si ce n'est pas dans `~/.claude` |
| `CLAUDE_CODE_SESSION_ID` | Quel agent a tapé une commande |
| `TMUX`, `TMUX_PANE` | Le panneau, dans tmux |
| `REX_BLOCK`, `REX_SERVER` | Le panneau, dans Rex. `REX_BIN` nomme une autre commande Rex |
| `TUIOS_PANE_ID`, `TUIOS_SESSION`, `TUIOS_SERVER`, `TUIOS_SOCKET` | Le panneau, dans tuios |
| `HERDR_PANE_ID`, `HERDR_SOCKET_PATH` | Le panneau, dans herdr |
| `COLORFGBG` | Si le fond de votre terminal est sombre, quand le terminal ne le dit pas lui-même |
| `NO_COLOR` | Montre volee sans couleurs |
| `FORCE_HYPERLINK` | `0` désactive les liens que vos agents affichent |

## Un registre d'agents extérieur

Si un autre outil lance des agents sur votre machine, il peut dire qui travaille pour qui dans un fichier JSON, et
`VOLEE_AGENT_REGISTRY` en donne le chemin. volee ne fait que le lire. Ce que volee a lancé lui-même l'emporte toujours.

```json
{
  "leads": { "<pane>": { "claude_session": "<session id>" } },
  "missions": {
    "<key>": {
      "name": "checkout",
      "objective": "Refunds on the checkout page",
      "status": "open",
      "coordinator_session": "<session id>",
      "coordinator_block": "<pane>",
      "lead_block": "<pane>"
    }
  },
  "workers": {
    "<pane>": { "claude_session": "<session id>", "mission": "checkout", "lead_block": "<pane>" }
  }
}
```

- `<pane>` est l'identifiant d'un panneau Rex, son `REX_BLOCK`. La session suffit quand vous l'avez.
- Une mission est ouverte quand `status` vaut `"open"` ou n'est pas là. Tout autre mot la clôt.
- Un [worker](../guides/roles.md) appartient à la mission qu'il nomme, ou au lead de son `lead_block`.
- Chaque champ peut être absent. Ce que volee ne comprend pas est ignoré.

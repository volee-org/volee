---
title: Les agents
description: Ce que volee exige de votre agent, ce qu'il ajoute aux réglages de celui-ci, et les cas où il ne peut rien montrer.
---

L'agent que volee prend en charge aujourd'hui est Claude Code.

## Claude Code

### Version

Il faut la 2.1.330 ou une version plus récente. Pour voir la vôtre : `claude --version`. Pour le mettre à jour : `claude update`.

### Ce que volee écrit dans ses réglages

Avec votre accord, volee ajoute ses propres lignes à `~/.claude/settings.json`. Grâce à elles, Claude Code prévient
volee quand une session démarre, demande quelque chose ou finit son tour. Le reste du fichier ne change pas. Une
session déjà ouverte en tient compte dès son prochain tour.

Chaque ligne est une commande, `<path of volee> hook <event>`, pour chacun des 18 événements de Claude Code.
`VOLEE_HOOK=1` les marque, pour que volee reconnaisse ses propres lignes et ne retire que celles-là.

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee agents setup --dry-run` | Dit ce qui serait écrit, sans rien écrire |
| `volee agents setup` | Écrit les lignes |
| `volee agents setup --project .` | Les écrit pour ce projet seulement, dans `.claude/settings.local.json` |
| `volee agents status` | Dit si les lignes sont là |
| `volee agents remove` | Les retire, sans toucher au reste |

Si volee est arrêté, ces lignes ne font rien : Claude Code continue comme sans volee.

### Les sessions que volee montre

volee montre les sessions ouvertes dans un terminal et celles en arrière-plan, peu importe qui les a lancées. Il ne
montre pas les commandes `claude -p`.

### Les modes d'autorisation

volee ne peut vous montrer une demande d'autorisation que si Claude Code la fait. Cela dépend de son mode :

| Mode | Demandes d'autorisation |
| --- | --- |
| `manual`, `acceptEdits`, `plan` | Il peut demander avant une commande : volee montre la demande |
| `auto` | Claude Code décide lui-même : aucune demande n'arrive à volee |

Même en `auto`, vous voyez les questions et les travaux finis.

`manual` s'appelle aussi `default`. Pour lancer une session dans ce mode : `claude --permission-mode default`. Pour un
agent lancé par volee, `S` change son mode : volee l'arrête, puis le relance dans la même conversation.

### L'arrière-plan

Claude Code peut faire tourner une session sans terminal, en arrière-plan. C'est ainsi que tournent les
agents que vous lancez depuis volee, sauf dans un [multiplexeur](multiplexers.md), où ils s'ouvrent dans un onglet.

Une session que vous avez ouverte vous-même dans un terminal ordinaire montre son état dans volee. Vous pouvez lui
écrire avec `w` et lui répondre depuis Messages. Pour ouvrir aussi sa conversation, allez dans son terminal et tapez
`←` quand la zone de saisie est vide : Claude Code la passe en arrière-plan. Ensuite, `↵` l'ouvre dans volee. Dans Rex,
tmux, tuios ou herdr, ce n'est pas nécessaire : volee trouve son panneau.

Après `←` dans une session qui n'a pas de rôle dans volee, une commande qu'elle a laissée en arrière-plan continue,
et volee ne la montre plus : c'est une limite connue.

Claude Code peut arrêter une session en arrière-plan après une heure de repos ou plus. Rien n'est perdu :
écrivez-lui avec `w`, et elle reprend dans la même conversation.

### Votre compte Claude

volee lance lui-même `claude` pour quelques tâches, ce qui utilise votre quota Claude. [Ce qui part chez Anthropic, et
comment l'arrêter](../start/security.md#ce-qui-sort-de-votre-machine).

## Une IA qui n'est pas dans cette liste

Si elle accepte un serveur MCP, une façon courante de donner un outil à une IA, elle peut vous poser une question ou
vous demander votre avis. Vous répondez dans Messages, et elle lit votre réponse quand elle va la chercher : rien ne la
réveille. volee ne la montre pas parmi vos agents, ne la lance pas et ne voit pas son travail.

Ajoutez ceci à ses réglages MCP, avec un nom que vous reconnaîtrez :

```json
{
  "mcpServers": {
    "volee": { "type": "stdio", "command": "volee", "args": ["mcp", "--join", "reviewer"] }
  }
}
```

## Ensuite

[Est-ce sans danger ?](../start/security.md) dit ce que volee lit, écrit et envoie.

---
title: Les agents
description: Ce qu'il faut à volee de la part de votre agent, ce qu'il écrit dans ses réglages, et quand il ne peut rien vous montrer.
---

L'agent que volee prend en charge aujourd'hui est Claude Code.

## Claude Code

### Version

2.1.330 ou plus récent. Pour voir la vôtre : `claude --version`. Pour le mettre à jour : `claude update`.

### Ce que volee écrit dans ses réglages

Avec votre oui, volee ajoute ses propres lignes à `~/.claude/settings.json`. Par elles, Claude Code dit à volee ce
qui se passe dans une session : elle démarre, elle demande, elle s'arrête. Le reste du fichier est gardé. Une session
déjà ouverte les prend à son prochain tour.

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee agents setup --dry-run` | Dit ce qui serait écrit, et n'écrit rien |
| `volee agents setup` | L'écrit |
| `volee agents setup --project .` | L'écrit pour ce projet seulement, dans `.claude/settings.local.json` |
| `volee agents status` | Dit si les lignes sont là |
| `volee agents remove` | Les retire, et rien d'autre |

Si volee est arrêté, ces lignes ne font rien : Claude Code continue comme sans volee.

### Les sessions que volee montre

Celles où l'on tape et celles en arrière-plan, quel que soit celui qui les a lancées. Une commande `claude -p` n'est
pas montrée.

### Les modes de permission

Une demande d'autorisation n'arrive à volee que si Claude Code la fait. Cela dépend de son mode :

| Mode | Autorisations |
| --- | --- |
| `manual`, `acceptEdits`, `plan` | Il peut demander avant une commande : volee montre la demande |
| `auto` | Claude Code décide lui-même : aucune demande n'arrive à volee |

Même en `auto`, les questions et les travaux finis vous parviennent.

`manual` s'appelle aussi `default`. Pour lancer une session dans ce mode : `claude --permission-mode default`. Pour un
agent lancé par volee, `,` puis `tab` change son mode : volee l'arrête, et le relance dans la même conversation.

### L'arrière-plan

Claude Code peut garder une session qui tourne sans terminal. C'est ainsi que tourne ce que vous lancez depuis volee,
et cela s'ouvre dans volee.

Une session que vous avez ouverte vous-même dans un terminal ordinaire montre son état dans volee. Vous pouvez lui
écrire avec `w`, et lui répondre depuis Messages. Pour y ouvrir aussi sa conversation, tapez `←` sur son invite vide :
Claude Code la passe en arrière-plan. Ensuite, `↵` l'ouvre dans volee. Dans Rex, tmux, tuios ou herdr, vous n'en avez
pas besoin : volee trouve son panneau.

Claude Code peut arrêter une session en arrière-plan après une heure de repos ou plus. Rien n'est perdu :
écrivez-lui avec `w`, et elle reprend dans la même conversation.

### Votre compte Claude

volee lance `claude` pour quelques besoins à lui, et cela utilise votre quota Claude. [Ce qui part chez Anthropic, et
comment l'arrêter](../start/security.md#ce-qui-sort-de-votre-machine).

## Une IA qui n'est pas dans cette liste

Si elle accepte un serveur MCP, une façon courante de donner un outil à une IA, elle peut vous poser une question, ou
vous demander ce que vous pensez de quelque chose. Vous répondez dans Messages, et elle lit votre réponse quand elle
la cherche : rien ne la réveille. volee ne la montre pas parmi vos agents, ne la lance pas, et ne voit pas son travail.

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

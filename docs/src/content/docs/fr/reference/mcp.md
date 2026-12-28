---
title: Les outils MCP
description: Comment un agent d'une autre sorte vous pose une question à travers volee.
---

volee montre les sessions Claude Code sans ces outils. MCP, une façon courante de donner un outil à une IA, est pour les
autres, comme Codex CLI ou Gemini CLI : par là, elles peuvent vous poser une question, et vous répondez dans volee. C'est
tout ce que volee fait avec elles : il ne montre pas leur travail.

## Relier un agent

Ajoutez ceci aux réglages MCP de l'agent. L'endroit dépend de l'agent :

```json
{
  "mcpServers": {
    "volee": {
      "type": "stdio",
      "command": "volee",
      "args": ["mcp", "--join", "reviewer", "--harness", "codex"]
    }
  }
}
```

- `--join` est le nom que vous lirez à côté de ses questions.
- `--harness` est le programme dans lequel il tourne. On peut s'en passer.

Gardez le même nom, et l'agent retrouve ses réponses après un redémarrage, dans le même dossier.

## Les outils

| Outil | Ce qu'il fait |
| --- | --- |
| `ask_human` | Vous pose une question, et donne les choix |
| `ask_feedback` | Vous montre quelque chose, demande ce que vous en pensez, et continue |
| `withdraw_feedback` | Retire cette demande. `about` dit laquelle |
| `read_answers` | Donne les réponses qu'il n'a pas encore lues |

### ask_human

| Nom | Ce que c'est |
| --- | --- |
| `question` | La question, 4 000 caractères au plus. Vous la lirez peut-être des heures après : elle doit se suffire |
| `options` | Deux à six réponses au choix, de 200 caractères au plus |

### ask_feedback

| Nom | Ce que c'est |
| --- | --- |
| `text` | Ce qu'il montre, et ce qu'il aimerait savoir : 400 caractères au plus |
| `look` | Une adresse web, ou un fichier, à regarder. On peut s'en passer |
| `answers` | Deux à six réponses au choix. On peut s'en passer |
| `about` | Un nom court pour le sujet. Une nouvelle demande sur le même sujet remplace la précédente |

Un agent a trois sujets ouverts au plus.

## Lui répondre

Sa question arrive dans Messages avec les autres, et [vous y répondez de la même
façon](../guides/answer-an-agent.md). Elle attend aussi longtemps que vous voulez.

**Rien ne réveille l'agent quand vous répondez.** Il lit votre réponse quand il appelle `read_answers`. volee lui demande
de le faire quand il commence une tâche, après une question, et avant de finir.

## Ce qu'une question peut faire

Une question est un texte : elle ne lance rien, et ne donne aucun droit. Mais n'importe quel programme de votre compte peut
en poser une, sous n'importe quel nom. Lisez ce nom comme ce que l'agent dit de lui-même, pas comme une preuve.

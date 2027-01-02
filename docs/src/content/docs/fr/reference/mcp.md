---
title: Les outils MCP
description: Comment une autre IA que Claude Code peut vous poser une question dans volee.
---

volee n'a pas besoin de ces outils pour Claude Code. Ils servent aux autres IA, comme Codex CLI ou Gemini CLI. MCP est
une façon courante de donner des outils à une IA : grâce à lui, elle peut vous poser une question, et vous répondez dans
volee. C'est tout ce que volee fait avec elle : il ne montre pas son travail.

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
- `--harness` est le programme dans lequel il tourne. Cette option est facultative.

Si vous gardez le même nom et le même dossier, l'agent retrouve ses réponses quand vous le relancez.

## Les outils

| Outil | Ce qu'il fait |
| --- | --- |
| `ask_human` | Vous pose une question, avec des réponses au choix |
| `ask_feedback` | Vous montre quelque chose, demande ce que vous en pensez et continue |
| `withdraw_feedback` | Retire cette demande. `about` dit laquelle |
| `read_answers` | Donne les réponses qu'il n'a pas encore lues |

### ask_human

| Nom | Ce que c'est |
| --- | --- |
| `question` | La question, 4 000 caractères au plus. Elle doit se comprendre seule : vous la lirez peut-être des heures plus tard |
| `options` | Deux à six réponses au choix, de 200 caractères au plus |

### ask_feedback

| Nom | Ce que c'est |
| --- | --- |
| `text` | Ce qu'il montre, et ce qu'il aimerait savoir : 400 caractères au plus |
| `look` | Une adresse web ou un fichier à regarder. Facultatif |
| `answers` | Deux à six réponses au choix. Facultatif |
| `about` | Un nom court pour le sujet. Une nouvelle demande sur le même sujet remplace la précédente |

Un agent peut avoir trois sujets ouverts à la fois, pas plus.

## Lui répondre

Sa question arrive dans Messages avec les autres, et [vous y répondez de la même
façon](../guides/answer-an-agent.md). Elle attend aussi longtemps que vous
voulez : la limite d'un jour ne vaut que pour les questions de Claude Code.

**Rien ne réveille l'agent quand vous répondez.** Il lit votre réponse quand il appelle `read_answers`. volee lui demande
de le faire quand il commence une tâche, après une question, et avant de finir.

## Ce qu'une question peut faire

Une question n'est qu'un texte : elle ne lance rien et ne donne aucun droit. Mais n'importe quel programme de votre compte peut
en poser une, sous n'importe quel nom. Lisez ce nom comme ce que l'agent dit de lui-même, pas comme une preuve.

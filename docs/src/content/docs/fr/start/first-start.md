---
title: Le premier démarrage
description: Comment volee trouve vos projets la première fois, ce que l'IA qui l'aide peut lire, et ce qui est écrit.
---

La première fois que vous tapez `volee`, il cherche vos projets, puis vous demande lesquels suivre.
Une IA peut dresser cette liste pour vous. **Elle propose, vous décidez** : un projet n'est ajouté que
lorsque vous validez la liste.

Vous voulez seulement commencer ? Les [Premiers pas](first-steps.md#ouvrir-volee-pour-la-première-fois) suffisent.
Cette page dit ce qui se passe derrière chaque écran.

## 1. volee regarde, sans IA

Avant tout, volee demande une seule chose : la langue dans laquelle vous voulez que l'IA vous écrive. Le champ
contient une supposition, tirée du réglage de langue de Claude Code, ou à défaut l'anglais. `↵` garde ce qui est
écrit, et `esc` passe : la supposition reste alors une supposition. C'est la langue de vos agents, de la relecture
et des explications. Les écrans de volee restent en anglais. [La changer plus
tard](../guides/make-it-yours.md#la-langue-de-lia)

L'écran suivant, *what it found* (ce qu'il a trouvé), vient de volee seul. Il ne fait que regarder et
n'interroge aucune IA. S'il dit *claude is not on the PATH* (claude n'est pas dans le PATH), `↵` ne va pas plus loin :
[installez Claude Code, puis tapez `c`](../guides/troubleshooting.md#le-premier-démarrage-reste-sur-what-it-found).

| Il cherche | Comment |
| --- | --- |
| Vos outils : Claude Code, git, `gh`, vos éditeurs, tmux et ses semblables | Si le programme est là, et sa version pour certains |
| Les projets où une IA a travaillé | Un projet git qui contient un fichier comme `CLAUDE.md` ou `AGENTS.md`, ou un dossier comme `.claude` ou `.codex` |
| Les endroits où Claude Code a travaillé | Les **noms** des dossiers de `~/.claude/projects`. Jamais ce qu'ils contiennent |
| Le dossier où vous avez tapé `volee` | Il est proposé aussi, si c'est un projet git |
| Vos sessions ouvertes | La liste que donne Claude Code : leur nom, leur dossier, leur état |
| Votre mode d'autorisation, et si volee est relié | `~/.claude/settings.json` ([ce qu'il en retient](#ce-que-volee-prend-dans-vos-réglages)) |

**Il ne parcourt pas tout votre disque.** Pour trouver les projets, il part de votre dossier personnel, descend de
quatre dossiers au plus et s'arrête à chaque projet rencontré. Il laisse de côté les dossiers cachés, `Downloads`,
`Library`, vos images, votre musique, et ce que des outils installent ou fabriquent, comme `node_modules`.

Il n'ouvre pas votre code pour dresser cette liste. Et votre dossier personnel lui-même n'est jamais proposé.

### Ce que volee prend dans vos réglages

`~/.claude/settings.json` peut contenir des secrets. volee doit lire le fichier en entier, et il en tire quatre choses :
ses propres lignes, le nombre des autres hooks, votre mode d'autorisation et votre langue. Le reste n'est ni gardé, ni
affiché, ni envoyé. L'IA de l'étape 3 apprend votre mode d'autorisation, et [volee lui refuse ce fichier](#ce-quelle-peut-lire).

## 2. Vous choisissez les couleurs, puis la connexion

Trois petits écrans. Aucune IA n'a encore servi.

- **Un thème.**
- **Les bonnes pratiques**, demandées une seule fois : ce que volee peut faire de lui-même avec vos agents. Le
  curseur part sur *volee proposes* (volee propose) : `↵` seul ne laisse donc jamais volee agir sans vous. [Ce que
  veut dire chaque réponse](../guides/good-practice.md)
- **Vos choix** (*your choices*) : la connexion à Claude Code, qui est cochée, et la relecture automatique, qui ne
  l'est pas. [Ce que fait chacun](first-steps.md#ouvrir-volee-pour-la-première-fois)

La relecture automatique (*automatic review*) est une deuxième IA qui lit chaque travail fini, sur votre quota.
**Sur une nouvelle installation, elle est désactivée tant que vous ne la cochez pas**, ici ou plus tard avec `,`.
Si vous quittez avec `esc` avant cet écran, elle reste désactivée. Une installation qui la faisait déjà la garde
activée.

Si votre `config.lua` fixe déjà l'un de ces choix, l'écran le dit et le garde : `,` le change plus tard.

## 3. Une IA complète la liste, si vous le voulez

L'écran *choose your AI* (choisissez votre IA) montre celles de votre machine. **Seul Claude Code peut le faire
aujourd'hui.** volee nomme aussi Codex, Gemini CLI, Cursor, OpenCode et Aider quand il les voit, mais ne peut pas
leur demander ce travail.

`↵` ouvre une session de Claude Code, avec le modèle Sonnet, et vous la montre. Elle reçoit ce que volee a trouvé,
cherche les projets qu'il a manqués et met à part ce qui ressemble à un essai ou à une copie. Quand elle hésite, elle
vous pose une question, trois au plus. Ou bien elle décide seule, et donne sa raison. À la fin, elle remet une seule
liste, et `ctrl+q` vous ramène dans volee, où vous la lisez : une fois si vous n'avez rien écrit, deux fois si vous avez
écrit. Dans les deux cas, rien n'est écrit avant votre `↵` sur cette liste.

![Un film fait avec volee 0.30.0. Sur l'écran choose your AI, Claude Code est sélectionné, et Entrée ouvre sa session. La session a fini : elle propose shop-api, shop-web et shop-docs, et met old-test à part, parce que son README dit que c'est une copie qui ne sert plus. Ctrl+q deux fois ramène dans volee, sur l'écran your projects : trois projets sont cochés, old-test porte une croix. Entrée valide, et l'écran your sessions suit.](../../../../../public/films/first-start.webp)
*Vous choisissez l'IA, elle propose trois projets et en met un à part, puis vous validez la liste. L'attente est coupée : l'IA a cherché une vingtaine de secondes. Elle dit dans sa session, avant la liste, pourquoi elle met `old-test` à part. C'est une vraie session, dans un dossier personnel d'essai : les chemins dans `/private/tmp` sont les siens, chez vous ce seraient vos dossiers. Le film a été fait avec volee 0.30.0. Aujourd'hui, le démarrage guidé pose deux questions de plus avant cet écran : la langue de l'IA, tout au début, et ce que volee peut faire de lui-même. Et la première fois, Claude Code demande le plus souvent s'il peut faire confiance au dossier vide de volee avant que la session s'ouvre : `t` l'ouvre à cet endroit, vous répondez oui, et la session démarre. La suite est celle du film.*

**La session s'ouvre en lecture** : la ligne du bas dit *NORMAL*, et vos touches restent à volee. Pour répondre à l'une de
ses questions, tapez d'abord `i`, puis répondez. `↵` seul n'y fait rien.

**Elle démarre dans un dossier vide qui appartient à volee**, où que vous ayez tapé `volee`. Claude Code peut
demander une fois si vous faites confiance à ce dossier. L'écran dit alors *Not started yet* (pas encore démarrée),
avec toute la raison donnée par Claude Code. `t` ouvre la question dans volee : répondez, fermez, et la session
démarre. **volee ne répond jamais à votre place.**

**Vous préférez vous en passer ?** `m` fait cette étape à la main, sans IA : vous cochez les projets vous-même.

### Ce qu'elle peut lire

**Ce que cette session fait sans vous tient en une courte liste, et volee refuse le reste.** Il le fait avec un
hook donné à cette session seulement, quoi que vos propres réglages de Claude Code autorisent. Rien n'est écrit dans
un de vos fichiers de réglages.

Ce qui passe :

- **Les noms de vos fichiers et de vos dossiers** : un simple `ls`, et une recherche par nom dans votre dossier
  personnel.
- **Les fichiers qui décrivent un projet**, lus en entier : `README`, `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`,
  `package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`, et le nom de la branche en cours. Seulement dans votre
  dossier personnel, et jamais dans `~/.claude`, `~/.ssh`, `~/.aws`, `~/.gnupg`, `~/.config` ni `~/Library`.
- **Deux commandes de volee** : l'une regarde encore votre machine, l'autre remet sa liste.
- **Une question pour vous.**

Tout le reste est refusé, sans question : une autre commande, une commande avec un tube, un autre fichier. La
session apprend pourquoi, et doit vous le dire. Elle ne charge aucun de vos serveurs MCP.

Ce qui reste ouvert, et qu'il vaut mieux savoir avant de dire oui :

- Elle voit les noms de vos fichiers. Un secret écrit dans un nom de fichier est vu.
- Un fichier qui décrit un projet est lu en entier. Un secret écrit dans un `README` ou un `package.json` est lu.
- Des réglages imposés par une organisation peuvent désactiver les hooks. volee ne peut pas le voir de
  l'extérieur de la session.
- Un projet hors de votre dossier personnel n'est pas lu : ajoutez-le à la main.

Ce qu'elle lit part chez Anthropic, avec votre compte Claude, comme pour toute session.

### Ce qu'elle peut modifier

**Elle n'a aucun outil pour modifier un fichier**, et le hook refuse toute commande sauf les deux de volee et un
simple `ls`. Ces deux-là ne changent rien dans vos projets : rien n'est écrit avant votre `↵` sur la liste.

### Ce qu'elle coûte

Elle utilise votre quota Claude tant qu'elle cherche : plus il y a de dossiers, plus elle en utilise. volee ne donne
aucun chiffre. Ce que volee cherche lui-même ne coûte rien.

**`esc` ferme l'écran de volee, mais la session continue.** Pour l'arrêter, sélectionnez `volee setup` sur l'écran
principal, puis tapez `espace`, `a`, `k`, et `y`.

## 4. Vous validez chaque projet

L'écran *your projects* (vos projets) a une ligne par projet, avec la raison de sa présence. Dans une fenêtre étroite,
cette raison est coupée : lisez-la dans la session, avant de la quitter. Ce que l'IA propose est déjà coché : **lisez la
liste avant de taper `↵`**.

| Touche | Ce qu'elle fait |
| --- | --- |
| `espace` | Prend le projet, ou le laisse. Reprend aussi un projet marqué d'un `✗` |
| `Z` (`maj` et `z`) | L'ignore, ou le reprend. Il est marqué d'un `✗` : volee cachera ses sessions, et leurs demandes resteront dans leurs propres terminaux |
| `↵` | Valide toute la liste |
| `esc` | Quitte sans ajouter de projet |

Une IA peut proposer d'ignorer un projet : regardez aussi les `✗`.

## 5. volee propose un rôle pour chaque session, et un lead

Si des sessions sont ouvertes, ou si vous n'avez pas de lead, l'écran *your sessions* (vos sessions) suit.

- **Pour chaque session ouverte**, sous *PROPOSED BY THE AI* (proposé par l'IA), l'IA propose un [rôle](../guides/roles.md), avec la raison : lead, coordinateur,
  worker (chacun des trois est un agent : seul son rôle change), ou *on its own* (seule). `←` et `→` le changent, `espace` laisse la session sans rôle. La session continue :
  seule sa place dans volee change.
- ***Create your lead*** (créer votre lead), sous *YOU HAVE NO LEAD YET* (vous n'avez pas encore de lead), est coché, mais **un lead est facultatif** : `espace` décoche la ligne,
  volee marche aussi bien sans, et vous pourrez en lancer un n'importe quel jour. Un [lead](../guides/work-with-a-lead.md) est un agent qui parle avec vous et suit tout : il distribue le travail à
  d'autres. Il démarre aussitôt et utilise votre quota. Il cherche ce qui traîne : les sessions sans rôle ou terminées, les
  copies et les branches dont le travail est déjà fusionné. Puis il vous demande quoi en faire. Il a pour consigne de ne
  rien supprimer sans votre accord.

`↵` applique ce qui est coché. `esc` continue sans rien en faire.

## Ce qui est écrit, et quand

| Quand | Quoi | Où |
| --- | --- | --- |
| Dès que volee démarre | Sa mémoire et ses journaux | `~/.local/state/volee/daemon` |
| Vous ouvrez la session de l'IA | Les consignes que volee lui donne, puis la liste qu'elle propose | Le même dossier |
| `↵` puis `y` sur vos choix | La connexion, si elle est cochée | `~/.claude/settings.json` : seules [les lignes de volee](../reference/agents.md#ce-que-volee-écrit-dans-ses-réglages) s'ajoutent |
| Au même moment | Votre thème, la relecture automatique, et un `config.lua` à remplir s'il n'y en a pas | `~/.config/volee` |
| `↵` sur la langue, et sur les bonnes pratiques | La langue de l'IA, et ce que volee peut faire de lui-même | La mémoire de volee |
| `↵` sur vos projets | Le nom et l'emplacement de chacun de ceux que vous avez pris | `~/.config/volee/repos.json` |
| Au même moment, et `↵` sur vos sessions | Les projets que vous ignorez, et les rôles | La mémoire de volee |

**Rien n'est écrit dans vos projets** : votre code et vos branches restent tels quels.

## Le faire sans IA

Sur l'écran *choose your AI*, tapez `m`. Vous obtenez la même liste, faite seulement de ce que volee a vu lui-même, et
c'est vous qui cochez les projets. Ceux où Claude Code a travaillé le sont déjà.

Depuis un terminal, un projet à la fois, avec son dossier :

```sh
volee repos add ~/practice
```

## Recommencer, ou annuler

- **Recommencer** : `espace`, `u`, `s`. L'écran montre vos projets, puis ceux qu'il voit et que vous n'avez pas
  ajoutés. `espace` en ajoute un, `x` en retire un, `s` interroge de nouveau l'IA.
- **Depuis un terminal** : `volee setup` fait la même recherche, et `--model` choisit le modèle de l'IA.
  `volee setup --detect` affiche seulement ce que volee voit.
- **Retirer un projet** : `volee repos rm <name>`. Le projet lui-même n'est pas touché.
- **Reprendre un projet ignoré** : `P` (`maj` et `p`), puis `z` sur sa ligne.
- **Changer le rôle d'une session** : `L` (`maj` et `l`).

**Pour tout annuler**, trois commandes. Vos agents continuent, et vos projets ne sont pas touchés :

```sh
# Retire les lignes de volee des réglages de Claude Code :
volee agents remove
# Arrête volee :
volee daemon stop
# Efface vos choix et sa mémoire :
rm -r ~/.config/volee ~/.local/state/volee/daemon
```

[Pour enlever aussi le programme](security.md#tout-enlever).

## Ensuite

[Premiers pas](first-steps.md) : répondre à un agent, lui confier un travail et fusionner ce qu'il a fait.

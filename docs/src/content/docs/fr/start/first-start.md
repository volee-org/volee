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

Le premier écran, *what it found* (ce qu'il a trouvé), vient de volee seul. Il ne fait que regarder et
n'interroge aucune IA.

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
affiché, ni envoyé. L'IA de l'étape 3 apprend votre mode d'autorisation. volee lui demande de ne pas ouvrir ce fichier, et
[rien ne l'empêche](#ce-quelle-peut-lire) de le faire avec une commande.

## 2. Vous choisissez les couleurs, puis la connexion

Deux petits écrans : un thème, puis vos choix. Les Premiers pas disent [ce que fait chaque
choix](first-steps.md#ouvrir-volee-pour-la-première-fois). Aucune IA n'a encore servi.

<!-- re-read with the next release: the review that is on when the choices were not written. The automatic review is off until you choose it on a new installation, and an installation that already runs keeps it on. When config.lua sets it, the guided start will say
"config.lua says review.auto = false, line 3: kept. The settings (,) change it later". -->

:::caution
**Allez jusqu'à `↵` puis `y` sur l'écran *your choices* (vos choix) avant de quitter.** La relecture automatique, une
deuxième IA qui lit chaque travail fini, n'est pas cochée, et c'est ce geste qui la laisse désactivée. Si vous quittez
avant avec `esc`, elle est activée : les changements de chaque travail fini partent chez Anthropic et utilisent votre
quota. Vous avez quitté trop tôt ? `,` puis *automatic review* la désactive.
:::

## 3. Une IA complète la liste, si vous le voulez

L'écran *choose your AI* (choisissez votre IA) montre celles de votre machine. **Seul Claude Code peut le faire
aujourd'hui.** volee nomme aussi Codex, Gemini CLI, Cursor, OpenCode et Aider quand il les voit, mais ne peut pas
leur demander ce travail.

`↵` ouvre une session de Claude Code, avec le modèle Sonnet, et vous la montre. Elle reçoit ce que volee a trouvé,
cherche les projets qu'il a manqués et met à part ce qui ressemble à un essai ou à une copie. Quand elle hésite, elle
vous pose une question, trois au plus. Ou bien elle décide seule, et donne sa raison. À la fin, elle remet une seule
liste, et `ctrl+q` vous ramène dans volee, où vous la lisez : une fois si vous n'avez rien écrit, deux fois si vous avez
écrit. Dans les deux cas, rien n'est écrit avant votre `↵` sur cette liste.

![Sur l'écran choose your AI, Claude Code est sélectionné, et Entrée ouvre sa session. La session a fini : elle propose shop-api, shop-web et shop-docs, et met old-test à part, parce que son README dit que c'est une copie qui ne sert plus. Ctrl+q deux fois ramène dans volee, sur l'écran your projects : trois projets sont cochés, old-test porte une croix. Entrée valide, et l'écran your sessions suit.](../../../../../public/films/first-start.webp)
*Vous choisissez l'IA, elle propose trois projets et en écarte un, puis vous validez la liste. L'attente est coupée : l'IA a cherché une vingtaine de secondes. Elle dit dans sa session, avant la liste, pourquoi elle met `old-test` à part. C'est une vraie session, dans un dossier personnel d'essai : les chemins dans `/private/tmp` sont les siens, chez vous ce seraient vos dossiers.*

**La session s'ouvre en lecture** : la ligne du bas dit *NORMAL*, et vos touches restent à volee. Pour répondre à l'une de
ses questions, tapez d'abord `i`, puis répondez. `↵` seul n'y fait rien.

**Elle peut demander à lancer une commande**, par exemple `ps`, qui liste les programmes en cours, pour trouver vos autres
sessions. C'est une question de Claude Code, et c'est à vous d'y répondre : *Yes* autorise cette commande une fois, *No* la
refuse. **Ne choisissez pas *Yes, and switch to auto mode* (oui, et passer en mode auto) :** Claude Code ne demanderait
plus.

<!-- to try: what the session does after a no to that command. -->

**Vous préférez vous en passer ?** `m` fait cette étape à la main, sans IA : vous cochez les projets vous-même.

### Ce qu'elle peut lire

**volee lui demande de lire peu. Rien ne l'empêche de lire plus.**

- **Ce que volee lui demande :** n'ouvrir que ce qui décrit un projet (`README`, `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`,
  `package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`, et le nom de la branche en cours), et rester hors des clés, des
  identifiants, des fichiers `.env` et de `~/.config`. C'est une consigne, pas un mur.
- **Ce qu'elle peut faire malgré tout :** voir les noms de vos fichiers et de vos dossiers dans votre dossier personnel,
  sans demander. Et lire, avec une commande, tout fichier que vous pouvez lire vous-même : elle a vos droits, et vos
  réglages de Claude Code.
- **Ce que Claude Code vous demande :** votre accord avant une commande, sauf si vos réglages l'autorisent déjà. Ne
  comptez pas partout sur cette question : d'après [les règles de Claude
  Code](https://code.claude.com/docs/en/permissions) (en anglais), une commande qui ne fait que lire, comme `grep`, peut
  s'en passer dans le dossier où vous avez tapé `volee`. **Quand il demande pour un fichier qui ne décrit aucun projet,
  refusez.**

Un seul outil est vraiment fermé : celui avec lequel Claude Code ouvre un fichier. Il refuse les fichiers `.env`, les clés
SSH, les autres fichiers de clés (`.pem`, `.key`), `~/.ssh`, `~/.aws`, `~/.gnupg`, `~/.config`, `~/.netrc`, `~/Library` et
`~/.claude`, même si vous dites oui. **Cela protège peu :** une commande ne passe pas par cet outil.

<!-- re-read with the next release: the screen of the AI changes its words. At 100x30, in this order:
"↵ opens a session here, in volee. volee asks it to read only the marks of projects. Nothing prevents it from reading
more, with your rights and settings. m does this step by hand, with no AI."
"The marks are README, CLAUDE.md and the like; it is asked to stay out of keys, credentials, .env files and ~/.config.
It has no tool to edit files; Claude Code asks before a command, unless your settings allow it. volee follows the
session here. It uses your account's quota."
"m  no AI: tick the projects yourself"
At 80x24: the first three lines, then "↓ 5 more below".
The session starts in an empty folder of volee's own, wherever volee was typed: "It starts in an empty folder of
volee's own: Claude Code asks once if you trust it." When Claude Code does not start it, the screen says "Not started
yet. Claude Code says: <the whole reason of Claude Code> · It often asks you to trust volee's empty folder first: t
opens Claude Code there, in volee. Answer, close it, and the session starts. m goes on without an AI." The reason seen
for real: "Workspace not trusted. Run `claude` in <folder>/first-start once and accept the trust prompt, then retry."
The keys: "↵ start it again   t open Claude Code there   m by hand   c check again   esc skip". t opens "Trust this
folder?" in volee, with "No, exit" chosen already; after the answer, a window says "the program ended · … esc closes".
Seen for real: No brings back to that screen, Yes starts the session. Not seen: that screen at 80x24. The page will
say: press t once, and volee never answers in your place. -->

<!-- remove with the next release: where to type volee the first time. The session of the AI starts in an empty
folder of volee's own. -->

**La première fois, tapez donc `volee` dans un dossier vide** : il n'y a rien à y lire. Vous n'y perdez rien, car la
recherche de vos projets part de votre dossier personnel, où que vous tapiez la commande.

```sh
mkdir -p ~/volee-start && cd ~/volee-start
# Choisissez "Yes, I trust this folder" avec ↓, puis ↵. Quittez ensuite avec /exit :
claude
volee
```

**L'écran dit *Workspace not trusted* (dossier non approuvé) ?** Claude Code ne démarre cette session que dans un dossier
auquel vous avez dit faire confiance : tapez-y `claude` une fois, et choisissez *Yes, I trust this folder* (oui, je fais confiance à
ce dossier) : `↵` seul peut répondre *No, exit* (non, quitter). Dans votre dossier personnel, cela ne suffit
pas, car Claude Code ne lui fait confiance que pour une session à la fois.

Ce qu'elle lit part chez Anthropic, avec votre compte Claude, comme pour toute session.

### Ce qu'elle peut modifier

**Elle n'a aucun outil pour modifier un fichier.** Une commande pourrait quand même en changer un. Elle lance deux commandes de volee sans demander : l'une regarde
encore votre machine, l'autre remet sa liste. Pour une commande qui pourrait changer quelque chose, elle vous demande
d'abord.

Une exception, qui vient de vous : une commande que vos propres réglages de Claude Code autorisent déjà se lance ici
aussi sans question.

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
  worker, ou *on its own* (seule). `←` et `→` le changent, `espace` laisse la session sans rôle. La session continue :
  seule sa place dans volee change.
- ***Create your lead*** (créer votre lead), sous *YOU HAVE NO LEAD YET* (vous n'avez pas encore de lead), est coché, mais **un lead est facultatif** : `espace` décoche la ligne,
  volee marche aussi bien sans, et vous pourrez en lancer un n'importe quel jour. Un [lead](../guides/work-with-a-lead.md) est un agent à qui vous parlez et qui distribue le travail à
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

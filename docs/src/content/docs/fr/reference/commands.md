---
title: Les commandes
description: Toutes les commandes de volee et toutes leurs options, rangées selon ce que vous voulez faire.
---

Vous pouvez tout faire depuis l'écran de volee. Les commandes servent à un script, à un deuxième terminal, ou aux agents
eux-mêmes.

```sh
volee               # ouvre l'écran
volee --help        # liste les commandes
volee tell --help   # en explique une
volee --version
```

Dans les tableaux, `<name>` est un mot que vous donnez, et ce qui est entre `[…]` peut être omis. Un agent se désigne par
son nom, ou par les premiers caractères de l'identifiant de sa session. Une commande qui a besoin du daemon, la partie de
volee qui tourne en arrière-plan, le lance s'il n'est pas là.

## Regarder vos agents

`volee ls` répond à « qui a besoin de moi ? ». `volee agents` répond à « où est le code ? ».

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee ls` | Liste vos agents, ceux qui ont besoin de vous en premier |
| `volee agents` | Liste les sessions avec leur branche, son écart avec sa base, et ce qui est fini |
| `volee anomalies` | Liste les anomalies que volee détecte seul : un message qui n'est pas arrivé, une question restée sans réponse. Cette commande ne répare rien |
| `volee events` | Liste ce que vos agents ont dit à volee, du plus ancien au plus récent |
| `volee usage [mission] --let-go` | Laisse partir maintenant ce qui attend la limite de votre abonnement |
| `volee usage [mission]` | Montre où en est la limite de votre abonnement, puis ce que chaque mission et chacun de ses agents ont consommé. [Détails plus bas](#ce-que-vos-agents-ont-consommé) |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--json` | les cinq | Affiche du JSON, pour un programme |
| `--all` | `volee agents` | Ajoute les sessions terminées |
| `--session <id>` | `volee events` | Seulement cette session |
| `--limit <n>` | `volee events` | Seulement les derniers événements |

`volee ls` et `volee agents` disent `waits for you` (vous attend) pour un agent au repos qui dit qu'il attend, et
`seems to wait` (semble attendre) quand volee ne fait que le supposer. `interrupted` (interrompu) est l'heure à
laquelle un agent a été coupé après que vous lui avez dit quelque chose, quand il n'a pas continué. `delivered`
(livré) est le nombre de commits qu'un agent a remis à la branche de sa mission. Aucun mot d'un message n'est affiché.

### Ce que vos agents ont consommé

`volee usage` montre les missions ouvertes, puis les agents sans mission, comme un lead. Avec un nom, la commande ne
montre que cette mission, même fermée.

```text
$ volee usage cart
cart
2 of 3 agents read

tokens, read             requests   input  read again written 5m      1h       ?  output   largest
all                           212      3k       21.4M          0    610k       0    184k      163k
  Sonnet 5.6 66%, Opus 5.6 34%
cart                           96      1k        7.2M          0    240k       0     52k      118k
  Opus 5.6 100%
api, released                 116      2k       14.2M          0    370k       0    132k      163k
  Sonnet 5.6 100%
web                       unknown

weight, an estimate by the list prices read on 2 January 2027
all                            $8.63
cart                           $4.40
api, released                  $4.22
web                       unknown

unknown: volee has no transcript of it to read. No sum counts it.
```

La première ligne, au-dessus de ce texte, est la limite de votre abonnement :

```text
Limit: 82 % of the 5 hours (again in 1 h 10), 40 % of the week (again in 3 days); read 2 min ago
```

C'est ce que Claude Code a dit en dernier à un agent démarré par volee. Après une demi-heure sans rien de plus récent,
elle est dite ancienne (`old`). `Limit unknown` (limite inconnue) dit pourquoi. En dessous vient ce qui [attend la
limite](../guides/good-practice.md#la-limite-de-votre-abonnement). `volee usage --let-go` le laisse partir, et plus rien
n'attend ensuite avant qu'une autre période approche de sa limite. Avec le nom d'une mission, seul ce qui y attend part.
Aucun agent ne peut taper cette commande.

Il y a deux tableaux, parce qu'ils ne disent pas la même chose.

- **Les tokens sont lus** dans les fichiers que Claude Code écrit. Chaque requête compte une fois. `read again` (relu)
  vient du cache, `written 5m` et `1h` (écrit) sont allés dans le cache pour cette durée, et `?` sert quand Claude Code
  ne la dit pas. `largest` (le plus grand) est la plus longue conversation envoyée en une requête. Sous chaque agent, la
  part de chaque modèle.
- **Le poids (`weight`) est une estimation**, selon les prix publics des modèles et leur date. Il sert à comparer deux
  agents. Ce n'est pas ce que vous payez, et personne ne publie comment un abonnement compte.

Un agent compte avec ses sous-agents et ses conversations précédentes. Celui qui a été libéré (`released`), ou qui est
passé à une autre mission (`moved`), compte encore pour ce qu'il a fait ici. `unknown` (inconnu) est un agent dont volee
ne peut pas lire le fichier : il n'est jamais montré comme zéro, et aucune somme ne le compte. `in part` (en partie) veut
dire que le reste n'est pas encore lu, ou n'existe plus.

volee lit ce qui est nouveau toutes les 30 secondes, et ne garde que des nombres. Sept jours après la
fermeture d'une mission, il garde les sommes de chaque agent et de chaque modèle, et non plus chaque requête. Quand deux agents partagent le début
d'une conversation, la mission le compte une fois : elle peut donner moins que la somme de ses agents.

## Lancer un agent

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee launch worker <repository> <name> "<task>"` | Lance un agent, pour une tâche |
| `volee launch mission <name> "<objective>" --repo <repository>` | Lance un coordinateur, un agent qui mène une mission, pour un objectif et plusieurs agents |
| `volee launch lead <name> ["<first task>"]` | Lance un [lead](../guides/work-with-a-lead.md) |

`<repository>` est un nom que donne `volee repos ls`, ou un dossier. Par exemple :

```sh
volee launch worker shop-api cart-total \
  "Ne compte plus les lignes remboursées"
```

Depuis un [multiplexeur](multiplexers.md), l'agent s'ouvre dans un nouvel onglet. Depuis un terminal ordinaire, il tourne
en arrière-plan, et volee peut l'ouvrir. volee refuse un nom déjà pris et en propose un libre.

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--repo <repository>` | `mission`, `lead` | Le projet où travaille la mission : répétez l'option pour en donner plusieurs. Pour un lead, le dossier où il démarre |
| `--mission <name>` | `worker` | Ajoute l'agent à une mission ouverte |
| `--model <model>` | les trois | Le modèle de l'agent |
| `--effort <effort>` | les trois | Le niveau d'effort de l'agent : `low`, `medium`, `high`, `xhigh` ou `max` |
| `--worker-model <model>` | `mission`, `lead` | Le modèle des agents qu'il lance |
| `--worker-effort <effort>` | `mission`, `lead` | Le niveau d'effort des agents qu'il lance |
| `--permission-mode <mode>` | les trois | Le mode d'autorisation : `manual`, `acceptEdits`, `auto` ou `plan`. Un agent ne peut pas utiliser cette option |
| `--lead-answers <yes or no>` | `worker`, `mission` | `yes` : son lead [répond à ses questions pour vous](../guides/work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous). Un agent ne peut pas utiliser cette option |
| `--because "<why>"` | `worker`, `mission` | Dit pourquoi c'est un autre sujet qu'une mission ouverte, quand volee n'est pas sûr. [volee vous pose la question](../guides/run-a-mission.md#un-sujet-une-mission), et rien ne démarre avant votre réponse |
| `--questions-first` | `worker`, `mission` | Pour une tâche vague : l'agent vous pose d'abord ses questions, chacune avec la réponse qu'il conseille, puis travaille. Inactive tant que vous ne la donnez pas. Tout le monde peut la demander |

Un lancement sur le sujet d'une mission ouverte [rejoint cette mission](../guides/run-a-mission.md#un-sujet-une-mission).
Pour le reste, volee dit ce qu'il a à dire, et ne refuse rien : pourquoi il a choisi ce modèle, combien d'agents
travaillent déjà quand celui-ci en fait plus de trois, et un fichier que nomment à la fois cette tâche et l'action
d'un autre agent. Les deux premiers suivent [les bonnes pratiques](../guides/good-practice.md#les-pratiques) :
réglés sur `never`, ils ne disent rien, sauf pour un modèle ou un effort que vous nommez et que volee n'aurait pas
choisi. L'avis sur un fichier commun est toujours donné. Seuls les chemins écrits
dans les tâches sont comparés.

### Le modèle que volee choisit

Quand vous ne nommez pas de modèle, volee en choisit un d'après les mots de la tâche, en anglais ou en français. Il y a
trois niveaux :

| Niveau | La tâche | Modèle | Effort |
| --- | --- | --- | --- |
| Difficile | Se dit difficile ou risquée, relit avant une publication, ou analyse en profondeur | `hard` | `high` |
| Ordinaire | Écrit du code, examine quelque chose, relit, ou volee n'est pas sûr | `best` | `medium` |
| Léger | Ne fait que lire, lister ou vérifier | `reads` | `low` |
| Léger | Range, renomme, prépare | `light` | `low` |

[Vos réglages](settings.md#claude) nomment le modèle de chacun. Un agent qui ne dirige personne n'obtient jamais le
modèle de `hard` pour ce qu'il demande.

Une ligne dit le niveau, le modèle, l'effort et pourquoi :

```text
model      light work, sonnet, low effort: only reads, lists or checks
```

Si vous nommez vous-même un modèle ou un effort, c'est lui qui sert. Quand volee en aurait choisi un autre, la ligne dit
ce que le vôtre change pour votre quota, et ce que volee aurait choisi :

```text
model      opus, max effort, as named: max uses far more of the quota, and only the person asks for it. By its words: light work, haiku, low effort: prepares or tidies
```

volee ne choisit jamais de lui-même l'effort `max`. Nommez-le quand vous le voulez : `--effort max`.

### Quand un agent en demande plus

Un agent peut nommer un modèle ou un effort, lui aussi. Pour deux d'entre eux, vous choisissez avant que rien ne démarre :

| L'agent nomme | Ce qui se passe |
| --- | --- |
| L'effort `max` | volee vous pose la question, à chaque fois |
| Le modèle le plus fort, pour un travail ordinaire ou léger | Cela suit [votre choix](../guides/good-practice.md#un-modèle-pour-chaque-genre-de-tâche) pour `model_by_task` : volee prend son propre modèle et le dit, vous pose la question, ou laisse passer et le dit |

La question donne le prix de ce modèle, et la date où il a été lu. Personne ne peut dire avant combien l'agent
consommera. Pour `max`, dès que volee a mesuré au moins trois agents à `max` et trois en dessous, la question dit ce que
chacun a écrit par requête ici. L'agent est prévenu de ne pas attendre. S'il redemande avec moins, son travail démarre tout de suite, et la
question disparaît. Quand le sujet n'est pas sûr non plus, c'est lui qui vous est demandé d'abord.

```text
4  cart: Fix the total of the cart
   launched by boss: effort max on opus?
   by its words: ordinary work, opus, medium effort: writes code
   list price of Opus 5.6, read on 2 January 2027: $20 for a million tokens it writes, $4 for a million it is sent
   what it will use: nobody can tell before
   high effort, and it starts  volee mission choose 4 high
   max, this time              volee mission choose 4 max
   nobody does it              volee mission choose 4 drop
```

C'est pareil pour un lancement, une action, une correction, et un changement de réglages demandé par un lead : celui-là
arrive sous forme de carte. Vous seul répondez, même là où votre lead répond à vos autres questions. Un script est refusé.

### Vos propres consignes

Un lead, un coordinateur et un worker reçoivent chacun des consignes de volee. Vous ajoutez les vôtres, dans des
fichiers que vous écrivez à côté de `config.lua` : `instructions/lead.md`, `instructions/coordinator.md` et
`instructions/worker.md` pour tous vos projets, puis `instructions/projects/<project>/coordinator.md` et `worker.md`
pour un seul.

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee instructions` | Liste les fichiers qui existent, et la longueur de chacun |
| `volee instructions show <role>` | Affiche tout le texte que recevrait maintenant un agent de ce rôle : le vôtre, puis celui de volee. `<role>` vaut `lead`, `coordinator` ou `worker` |

`--repo <project>`, avec `volee instructions show`, est le projet où il travaillerait.

Vos mots sont la première chose que lit l'agent, le fichier général puis celui du projet, en entier et tels quels.
volee n'écrit aucun de ces fichiers, et n'en lit aucun dans un dépôt. Ce qui vaut toujours (votre propre accord pour
un push, une publication, une installation ou une perte, l'outil de question, ne jamais attendre en boucle) est dit
en dernier dans toutes les consignes, et aucun fichier ne le change. Un changement n'atteint un agent qu'à son
prochain lancement. Un fichier que volee ne peut pas lire comme du texte fait refuser le lancement, et volee le
nomme. Un agent ne peut lire que le texte de son propre rôle.

### La langue de l'IA

La langue dans laquelle vous écrit toute IA que volee lance ou interroge : les réponses, les questions et les comptes
rendus des agents. [Plus de détails dans le guide](../guides/make-it-yours.md#la-langue-de-lia)

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee language` | Dit quelle est cette langue, et comment volee la connaît : votre choix, ou une supposition et d'où elle vient |
| `volee language <name>` | La choisit, telle que vous la nommez : `français`, `Deutsch`, `pt-BR`. Une ligne, 40 caractères au plus |
| `volee language --guess` | Retire votre choix : c'est de nouveau la supposition, ou la ligne de `config.lua` |
| `volee language --skip` | Garde la supposition comme supposition, et la question ne vous est plus posée |

`--json` affiche ce que répond le daemon. Sans choix, volee lit le réglage `language` de Claude Code, où il n'écrit
jamais, et s'il n'y a rien, c'est l'anglais. Vous seul choisissez : un agent est refusé. Un agent déjà au travail
garde la langue de son lancement, et ce qui va dans un dépôt suit les règles de ce dépôt. volee lui-même reste en
anglais.

## Suivre une mission

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee mission ls` | Liste les missions ouvertes |
| `volee mission show <name>` | Montre les actions de la mission, c'est-à-dire ce qu'elle a à faire, avec leurs résultats |
| `volee mission ask <name> "<what>"` | Ajoute une action à la mission |
| `volee mission choose` | Liste les lancements qui vous attendent, chacun avec ses réponses. `beside` est un autre mot pour `choose` |
| `volee mission choose <number> open`, `join [<name>]` ou `drop` | Est-ce [un autre sujet](../guides/run-a-mission.md#un-sujet-une-mission) ? Ouvre le lancement dans sa propre mission, le joint à la mission ouverte, ou l'abandonne. Un agent ne peut pas utiliser cette commande |
| `volee mission choose <number> high`, `max` ou `drop` | Il nomme l'effort `max`. [Ce qui vous est demandé](#quand-un-agent-en-demande-plus) |
| `volee mission choose <number> table`, `named`, `always` ou `drop` | Il nomme le modèle le plus fort pour un travail qui n'est pas difficile : le modèle que volee choisit, celui qu'il nomme pour cette fois, ou toujours dans cette mission |
| `volee mission start <name> <number>` | Lance une action qui attend |
| `volee mission drop <name> <number>` | Retire une action |
| `volee mission move <name> <number>` | Déplace une action à la fin, ou avant une autre |
| `volee mission rename <name> <new name>` | Change le nom affiché de la mission. Sa branche garde l'ancien nom |
| `volee mission version <name> <x.y.z>` | Change le numéro de la version que la mission prépare, ou lui demande d'en préparer une |
| `volee mission close <name>` | Clôt (ferme) la mission et [range ce qu'elle laisse](../guides/tidy-up.md#clore-une-mission) |
| `volee mission coordinate <name>` | Lance un nouveau [coordinateur](../guides/good-practice.md#un-coordinateur-quand-la-mission-grandit) au-dessus des agents d'une mission qui n'en a pas. Personne n'est arrêté |
| `volee mission handover <agent> [<name>]` | Passe un agent à une autre mission du même projet, avec [les commits qu'il tient encore](../guides/good-practice.md#le-travail-qui-reste). Aucun commit ne bouge |
| `volee mission split <name>/<number>` | Sort une action [de sa mission](../guides/run-a-mission.md#quand-volee-sest-trompé), dans une mission à elle. Aucune branche ne bouge |
| `volee fix <repository> "<what is wrong>"` | Ajoute une correction à la [prochaine version](../guides/run-a-mission.md#préparer-une-version) d'un projet |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--all` | `ls` | Ajoute les missions closes |
| `--json` | `ls`, `show`, `beside`, `close` | Affiche du JSON |
| `--model <model>`, `--effort <effort>` | `ask`, `start`, `volee fix` | Le modèle ou le niveau d'effort de l'action. Si l'agent en place en utilise un autre, un nouvel agent se charge de l'action |
| `--model <model>`, `--effort <effort>` | `coordinate` | Le modèle et le niveau d'effort du coordinateur |
| `--now` | `ask`, `start` | N'attend pas la fin du travail en cours : un nouvel agent démarre à côté |
| `--untested` | `start` | Publie une version dont volee n'a pas vu les tests réussir |
| `--before <number>` | `move` | L'action devant laquelle placer celle-ci |
| `--summary <line>` | `close` | La ligne conservée avec la mission |
| `--dry-run` | `close`, `handover` | Dit ce qui serait arrêté, supprimé et gardé, ou ce qui serait fait. Ne change rien |
| `--remove <copy>` | `close` | Supprime cette copie, même si elle contient des fichiers que git ignore : ils sont perdus. Répétez l'option pour une autre copie |
| `--undone <numbers>` | `close` | Clôt la mission sans ces actions, demandées mais pas faites : `--undone 2,3` |
| `--frozen` | `close` | Clôt la mission même si son coordinateur est dit au travail, quand volee a vu qu'il a fini son tour |
| `--finished` | `close` | Ne la clôt que si elle est entièrement finie : refuse, sans rien changer, dès qu'une copie resterait, qu'un agent serait laissé, qu'une action n'est pas faite ou qu'un accord est nécessaire. C'est ce que lance volee quand il [clôt lui-même une mission finie](../guides/good-practice.md#une-mission-finie) |
| `--stop-nobody` | `close --finished` | Refuse aussi quand il faudrait arrêter un agent |
| `--back` | `coordinate` | Le retour : la mission est de nouveau sous celui qui l'a demandée. Ses agents sont prévenus une fois. Le coordinateur apprend qu'il ne coordonne plus rien, et reste jusqu'à ce que vous y mettiez fin |
| `--into <name>` | `split` | La mission ouverte où va l'action, au lieu d'une nouvelle |
| `--back` | `handover` | Le reprend : l'agent est de nouveau un worker de sa première mission. Rien n'est défait dans git |

- **`volee mission coordinate`** est pour vous et pour le lead qui dirige la mission. Le coordinateur démarre en
  arrière-plan dans Claude Code, à partir de ce que volee garde de la mission : son objectif, ses actions, ses agents
  et ce qui a été demandé à chacun, les derniers comptes rendus, les questions qui attendent. Chaque agent apprend
  une fois, à sa prochaine étape, qu'il rend compte au coordinateur. La commande est refusée, avec la raison, pour
  une mission qui a un coordinateur, qui est en train d'être close ou dans laquelle personne ne travaille.
- **`volee mission handover`** est pour vous, ou pour un lead qui dirige les deux missions. L'agent devient un worker
  de l'autre mission, y reçoit une action, et lit une fois, à sa prochaine étape, comment livrer ce qu'il a laissé.
  Sans mission nommée, la seule qui peut le prendre est choisie, et s'il y en a plusieurs elles sont nommées. La
  commande est refusée, avec la raison, pour un agent qui travaille, qui demande quelque chose ou qui fait encore une
  action, pour un lead ou un coordinateur, quand il ne reste rien, et d'un projet à un autre. Dans la 0.34.0, cela ne
  se fait que par cette commande : volee ne propose aucun passage et n'en fait aucun de lui-même.
- **`volee mission split`** est pour vous, ou pour un lead qui dirige les deux missions, une fois que vous êtes
  d'accord. La commande est refusée, avec la raison, pour une action terminée, pour la publication d'une version, pour
  un agent qui travaille ou qui demande quelque chose, et d'un projet à un autre. Sans `--into`, elle l'est aussi pour
  la seule action d'une mission.
- **`volee mission close --finished`** refuse avec une ligne par raison. `--remove`, `--frozen` et `--undone` ne
  peuvent pas être données avec elle.

C'est vous, ou le lead qui dirige la mission, qui pouvez la clore, la renommer ou publier sa version. Son coordinateur
ne le peut pas.

## Lire un changement

`volee review` affiche ce que la branche d'un agent change par rapport à sa base, comme le montre une pull request.
[La même chose, dans l'interface](../guides/read-and-merge.md#lire-le-changement)

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee review <agent>` | L'arbre de ses fichiers dans l'ordre de lecture, avec ses groupes et ses comptes. Elle ne fait que lire |
| `volee review <agent> --file <path>` | Le diff d'un fichier, chaque ligne avec son numéro dans l'ancien et dans le nouveau fichier |
| `volee review <agent> --parts` | Les parties du projet que touche le changement, et les liens entre elles |
| `volee review <agent> --summary` | Ce qu'est ce travail, en trois parties : ce qui était demandé, ce que l'agent dit avoir fait, et ce que volee a vérifié lui-même |
| `volee review <agent> --approve` | Finit votre lecture sans rien à signaler : volee retient que vous avez approuvé le commit où en est la branche |
| `volee review <agent> --approve-back` | Retire votre approbation |
| `volee review <agent> --explain` | L'[explication](../guides/read-and-merge.md#demander-à-une-ia-de-lexpliquer-ou-de-le-lire-aussi) du changement par une IA : ce qu'il fait, pourquoi, où regarder d'abord, et un parcours dans le code |
| `volee review <agent> --price` | Ce que coûteraient l'explication, la relecture, ou les deux : le temps, puis les tokens. Ne demande rien |
| `volee review <agent> --stop-explain` | Arrête l'explication en cours d'écriture |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--all` | l'arbre | Liste tous les fichiers : déplie les fichiers de verrouillage, les fichiers générés et les dossiers d'un gros changement |
| `--since <commit>` | l'arbre | Seulement ce qui a changé après ce commit, donné par son nom entier |
| `--offset <line>` | `--file` | La première ligne à afficher, comptée sur le diff |
| `--lines <count>` | `--file` | Le nombre de lignes à afficher au plus. `0` les affiche toutes |
| `--whole` | `--summary` | Toute la demande et tout le compte rendu, pas seulement leur première phrase |
| `--with-review` | `--explain` | Demande aussi la relecture, dans la même session |
| `--again` | `--explain` | Redemande, pour le dernier commit, même quand une explication est déjà écrite |
| `--json` | toutes | Affiche ce que répond le daemon, en JSON |

- **L'arbre** donne les fichiers dans l'ordre où ils se lisent le mieux : les tests, les interfaces et les données,
  le code, la documentation, la configuration. Les fichiers de verrouillage et les fichiers générés tiennent sur une
  ligne par groupe, avec la raison pour laquelle volee les y a mis, et leurs lignes sont comptées à part. Chaque ligne
  dit comment le fichier a changé (`A` ajouté, `M` modifié, `D` supprimé, `R` renommé, `C` copié, `T` devenu une
  autre sorte de chose), ses lignes ajoutées et retirées, et `edited, not committed` pour un fichier qui diffère, dans
  la copie, de ce qui est dans un commit. Au-dessus de 300 fichiers, les dossiers sont repliés avec leurs comptes.
- **`--file`** affiche les 2000 premières lignes d'un diff. La dernière ligne dit alors combien il en reste, et la
  commande qui les affiche. Une ligne de plus de 4096 octets est coupée et dit de combien.
- **`--parts`** lit chaque paquet que déclare un `Cargo.toml` ou un `package.json`, et les liens que leurs manifestes
  déclarent entre eux. Les dossiers `node_modules`, `vendor`, `target` et `third_party` ne sont pas lus.
- **`--summary`** affiche `ASKED`, `DONE` et `TO KNOW`. `DONE` est la parole de l'agent, pas une preuve. Chaque ligne
  de `TO KNOW` dit d'où elle vient. Aucune IA n'est appelée.
- **`--approve`** dit les fichiers que vous n'avez pas lus, et un fichier modifié hors d'un commit, et n'est refusée
  pour aucun des deux. Quand l'agent fait un nouveau commit, le travail attend d'être relu. Rien n'est fusionné.
- **`--explain`** interroge la [session de relecture](settings.md#la-relecture-par-ia) quand ce commit n'a pas
  d'explication, ce qui consomme votre quota, et ne coûte rien la deuxième fois. Après un commit de plus, elle affiche
  l'ancienne, avec la mention de son commit, jusqu'à ce que vous redemandiez avec `--again`. Le coût affiché est un équivalent en
  argent, jamais une facture. Rien n'est demandé pour un changement de plus de 250 Ko de diff.

Approuver, retirer une approbation, demander une explication et en arrêter une n'appartiennent qu'à vous : tapées
par un agent, ou depuis un endroit où volee ne peut pas dire qui demande, ces commandes sont refusées et rien ne
change. Tout le monde peut lire.

## Répondre et écrire

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee answer <agent> "<answer>"` | Répond à la question de l'agent : avec des mots, ou avec le numéro d'un choix. S'il pose plusieurs questions, donnez une réponse pour chacune, dans l'ordre |
| `volee tell <agent> "<message>"` | Écrit à l'agent. `mission:<name>` écrit au coordinateur d'une mission. `-` lit le message sur l'entrée standard |
| `volee tell --list` | Liste les derniers messages et dit où en est chacun |
| `volee tell --take-back <number>` | Annule un message qui n'est pas encore parti |
| `volee report now <agent>` | Envoie maintenant les [comptes rendus que volee retient](../guides/good-practice.md#un-compte-rendu-qui-ne-demande-rien) pour un agent parce qu'ils ne lui demandent rien. `volee report` seule liste cette commande. L'agent est réveillé pour les lire, une fois |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--question <id>` | `volee answer` | La question à laquelle vous répondez, quand l'agent en pose plusieurs |
| `--wait <seconds>` | `volee tell` | Le temps pendant lequel volee attend la preuve que le message est arrivé : 20 secondes si vous ne dites rien |
| `--json` | `volee tell --list` | Affiche du JSON |

Aucune commande ne répond à une demande d'autorisation. Un agent ne peut écrire qu'à ceux sous ses ordres. Il ne peut
pas répondre à votre place, sauf si c'est un lead à qui vous [l'avez permis](../guides/work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous).

## Changer un agent

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee tune <agent>` | Montre les réglages de l'agent, ou [les change](../guides/give-work.md#changer-son-modèle-ou-ce-quil-peut-faire) |
| `volee resume [<agent>]` | Liste les agents coupés, ou reprend celui que vous nommez |
| `volee link <session> worker` | Met la session sous un lead ou dans une mission |
| `volee link <session> mission <name>` | Fait de la session le coordinateur d'une mission |
| `volee link <session> lead` | Fait de la session un lead |
| `volee link <session> alone` | Retire son rôle à la session |
| `volee fresh <lead>` | Donne à un [lead devenu lourd](../guides/good-practice.md#un-lead-devenu-lourd) une conversation neuve : même nom, même rôle, mêmes agents sous ses ordres |
| `volee rename <lead> <name>` | Donne à un lead un autre nom affiché : 40 lettres, chiffres, `-`, `_` ou `.` au plus |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--model <model>` | `tune` | Le nouveau modèle de l'agent |
| `--effort <effort>` | `tune` | Le nouveau niveau d'effort de l'agent |
| `--permission-mode <mode>` | `tune` | Le nouveau mode d'autorisation de l'agent. Vous seul pouvez le changer |
| `--lead-answers <who>` | `tune` | `yes` ou `no` : son lead répond, ou non, à ses questions pour vous. `general` : comme pour tous les agents. Vous seul pouvez le changer |
| `--yes` | `tune`, `resume --all` | Ne demande pas de confirmation : les programmes lancés par l'agent sont arrêtés, ou tous les agents sont repris |
| `--cancel` | `tune` | Abandonne un changement qui attend |
| `--all` | `resume` | Reprend tous les agents, sauf ceux que vous avez peut-être arrêtés vous-même |
| `--json` | `tune`, `resume` | Affiche du JSON |
| `--lead <lead>` | `link … worker`, `link … mission` | Le lead pour lequel la session travaille |
| `--mission <name>` | `link … worker` | La mission pour laquelle la session travaille |
| `--objective <text>` | `link … mission` | L'objectif de la mission |
| `--back` | `fresh` | Revient à sa conversation d'avant, qui est relue en entier |

- **`volee fresh`** n'appartient qu'à vous, et ne vaut que pour un lead que volee a lancé en arrière-plan. C'est fait
  dès que le lead est au repos et que rien n'attend : d'ici là, `volee ls` dit ce qui le retient, et votre accord est
  gardé trente minutes. Quand ses notes sont plus anciennes que votre dernier mot, volee les lui demande d'abord, ce
  qui fait un tour de plus dans cette conversation. Il ne les demande pas quand le cache du lead est froid, et le
  dit. La conversation d'avant est arrêtée, jamais supprimée. Pour un lead dans un terminal à vous, volee prépare
  seulement le résumé et dit de taper `/clear` dans ce terminal.
- **`volee rename`** n'appartient qu'à vous. Sa session, son rôle, ses missions, ses messages et ses liens restent
  tels quels, et tous les noms qu'il a eus le désignent encore. Claude Code continue d'appeler sa session par le
  premier nom. Un nom qu'un autre agent a ou a eu est refusé. Redonner au lead le nom de son lancement retire
  l'autre. Pour un coordinateur, c'est sa mission qui reçoit le nom, comme avec `volee mission rename`.

## Prendre un travail fini, et ranger

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee merge <agent>` | [Fusionne le travail de l'agent](../guides/read-and-merge.md#fusionner) |
| `volee tidy <copy>` | Supprime une copie dont le travail est fusionné. La branche reste |
| `volee set-aside <agent or copy>…` | [Met de côté un travail](../guides/tidy-up.md#mettre-un-travail-de-côté) dont personne ne veut maintenant. La branche reste |
| `volee release <worker>` | Met fin à un worker qui a tout livré et supprime sa copie |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--dry-run` | les quatre | Vérifie tout et dit ce qui se passerait, sans rien changer |
| `--taken-by <who>` | `volee release` | L'agent ou la branche qui a repris le travail de ce worker. La copie et la branche du worker restent. Un lead ne peut pas le dire, seulement le coordinateur ou vous |

Ces commandes sont à vous. Un agent ne peut pas les lancer, sauf un lead, pour le travail sous ses ordres, et un
coordinateur, pour `volee release`. `volee release` dit une attente que volee ne faisait que supposer avant un avis
dont la demande est connue : c'est une limite connue.

## Mettre volee en place

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee demo` | Ouvre le vrai écran, avec des agents inventés. N'écrit rien, ne coûte rien |
| `volee setup` | [Trouve vos projets](../start/first-start.md), avec l'aide d'une IA ou sans. N'écrit que ce que vous acceptez |
| `volee doctor` | Dit ce qui manque et comment le réparer. N'écrit rien, sauf avec `--remove` |
| `volee agents setup` | Ajoute les lignes de volee aux [réglages de votre agent](agents.md#ce-que-volee-écrit-dans-ses-réglages) |
| `volee agents status` | Dit si les lignes de volee sont là |
| `volee agents remove` | Retire les lignes de volee, sans toucher au reste |
| `volee repos ls` | Liste les projets que volee connaît |
| `volee repos add <path>` | Ajoute un projet |
| `volee repos rm <name>` | Oublie un projet. Ses fichiers ne sont pas touchés |
| `volee repos check <name> "<command>"` | Déclare la commande qui dit si un travail sur un projet passe, ou affiche celle qui est déclarée. volee ne la lance jamais : il voit un agent la lancer, et dit avant une fusion si ce qui est livré est bien ce sur quoi elle a réussi |
| `volee completions <shell>` | Affiche ce qui complète les commandes avec tab : `bash`, `elvish`, `fish`, `powershell` ou `zsh` |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--detect` | `volee setup` | Affiche seulement ce que volee trouve |
| `--json` | `volee setup --detect`, `volee agents status` | Affiche du JSON |
| `--model <model>` | `volee setup` | Le modèle de l'IA qui aide : `sonnet` si vous ne dites rien |
| `--agent <agent>` | `volee agents setup`, `status`, `remove` | Seulement cet agent, comme `claude` |
| `--project [<folder>]` | les trois mêmes | Agit sur un seul projet, au lieu de tout votre compte |
| `--dry-run` | les trois mêmes | Dit ce qui serait fait, sans rien écrire |
| `--project <folder>` | `volee doctor` | Le projet dont le lien avec l'agent est vérifié |
| `--user` | `volee doctor` | Vérifie seulement le lien de votre compte avec l'agent |
| `--remove` | `volee doctor` | Retire les lignes de volee du projet, ou de votre compte avec `--user` |
| `--none` | `volee repos check` | Retire la déclaration |

## Choisir vos réglages

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee config ls` | Liste les réglages, avec leur valeur et l'endroit d'où elle vient |
| `volee config set <name> <value>` | Change un réglage |
| `volee config reset <name>` | Retire votre choix : retour à ce que dit `config.lua`, ou à la valeur de départ |
| `volee config init` | Écrit un exemple de `config.lua`, s'il n'y en a pas |
| `volee config check` | Dit si `config.lua` est juste |
| `volee config path` | Dit où est `config.lua` |
| `volee theme ls` | Liste les [thèmes](themes.md) |
| `volee theme set <name>` | Choisit un thème, aussitôt dans toutes les fenêtres ouvertes de volee |
| `volee sound status` | Dit ce qui sonne, et avec quel programme |
| `volee sound ls` | Liste les sons de votre système |
| `volee sound test [<kind>]` | Joue le son de `question`, `permission`, `opinion` ou `finished` |
| `volee sound set <name> <value>` | Change un réglage du son, comme `volume 40` ou `permission.enabled on`. Gardé dans `sound.json` |
| `volee practice` | Montre ce que volee fait de lui-même parmi les [bonnes pratiques](../guides/good-practice.md), et les conseils qui ne sont plus donnés. Tant que vous n'avez pas choisi, elle dit `not chosen yet` et chaque pratique dit `nothing`, sauf `same_file`, qui dit toujours `does it` |
| `volee practice set <position>` | Choisit `look_after` (volee s'en occupe), `propose` ou `never`, pour tout |
| `volee practice reset` | Retire un choix : il suit de nouveau ce qui est au-dessus de lui |
| `volee practice give-back <number>` | Fait redonner un conseil, par son numéro dans la liste de `volee practice` |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--repo <folder>` | `volee config init` | Écrit un fichier où ce projet est listé. Répétez l'option pour un autre projet |
| `--no-auto-review` | `volee config init` | Écrit un fichier qui désactive la relecture automatique. Sans fichier : `volee config set review.auto off` |
| `--project <project>`, `--mission <mission>` | `volee practice` et ses trois commandes | Pour un projet ou une mission, et non pour tout |
| `--only <practice>` | `volee practice set`, `reset` | Seulement cette pratique, par son nom, comme `auto_merge` |

Les noms des réglages sont dans [Les réglages](settings.md). Un agent ne peut pas les changer.

Ce que vous choisissez avec ces commandes [l'emporte sur une ligne de `config.lua`](settings.md#ce-que-vous-choisissez-dans-volee-lemporte),
comme ce que vous choisissez avec `,` dans volee. `volee config ls` affiche alors une deuxième ligne sous le réglage,
comme `chosen in volee; config.lua says on, line 12`, et `volee config reset` revient au fichier. `volee theme set`
et `volee sound set` ne refusent plus un réglage que tient `config.lua`.

## Préparer les copies

Ce que volee lance dans une nouvelle copie d'un projet, avant que l'agent démarre : le plus souvent, l'installation des
paquets. [Où le choisir](../guides/give-work.md#savoir-où-il-travaille)

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee prepare show [<project>]` | Montre les commandes qui seraient lancées, sans les lancer |
| `volee prepare agree [<project>]` | Montre les commandes, et ce qu'il faut taper pour les accepter |
| `volee prepare never [<project>]` | Ne prépare jamais ce projet |
| `volee prepare retry <agent>` | Relance la préparation d'un agent qui n'a pas démarré |
| `volee prepare skip <agent>` | Lance l'agent sans préparation |
| `volee prepare stop <agent>` | Arrête une préparation. L'agent ne démarre pas |
| `volee prepare give-up <agent>` | Renonce à un agent qui n'a pas démarré |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--agent <agent>` | `show`, `agree` | Pour un agent qui attend : montre ce qui a changé depuis votre accord |
| `--run <command>` | `agree` | Lance cette commande à la place de celles que volee a trouvées. Répétez l'option pour en donner plusieurs, dans l'ordre |
| `--copy <file>` | `agree` | Copie ce fichier, que git ignore. Répétez l'option pour un autre fichier |
| `--shown <code>` | `agree` | Accepte les commandes que vous venez de lire. volee affiche ce code avec elles |

`volee prepare agree` et `volee prepare never` sont refusées à un agent.

## Faire tourner la partie en arrière-plan

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee daemon status` | Dit si le daemon tourne et ce qu'il a trouvé |
| `volee daemon start` | Lance le daemon, s'il ne tourne pas |
| `volee daemon stop` | Arrête le daemon. Vos agents continuent et posent leurs questions dans leur propre terminal |
| `volee daemon run` | Fait tourner le daemon dans ce terminal, avec ses journaux |
| `volee daemon install` | Fait démarrer le daemon avec votre session, par launchd sur macOS et systemd sur Linux |
| `volee daemon uninstall` | Annule ce démarrage automatique |

`--print`, avec `volee daemon install`, montre seulement le fichier et où il irait.

## Les commandes que tapent vos agents

volee les explique à un agent quand il le lance. Vous n'en avez pas besoin.

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee done "<result>"` | Dit que son action est faite, et ce qu'elle a donné |
| `volee waits "<why>"` | Dit que l'agent ne peut pas continuer sans vous, quand il n'a pas d'autre façon de le demander |
| `volee note "<words>"` | Pour un lead : garde dans ses notes ce que vous avez décidé. C'est de là qu'il repart si sa conversation est remplacée par une neuve |
| `volee feedback "<text>"` | Vous montre quelque chose et demande votre avis. L'agent continue sans attendre |
| `volee deliver` | Amène le travail d'un worker dans la branche de sa mission |
| `volee propose <command>` | Tape une commande dans [un panneau ou une fenêtre près de l'agent](multiplexers.md#ce-que-chacun-permet), sans la lancer : c'est vous qui appuyez sur `entrée` |
| `volee mcp --join <name>` | Donne les [outils MCP](mcp.md) à une autre IA |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--next <goal>` | `volee done` | Une action que l'agent propose : vous la choisissez, ou l'agent qui le dirige. Il répète l'option pour une autre |
| `--action <mission>/<number>` | `volee done` | L'action qui est faite, quand l'agent en avait plusieurs |
| `--stuck` | `volee done` | L'agent est coincé après deux essais ratés : les mots disent ce qu'il a essayé et ce qu'il a vu. L'action est marquée coincée, pas faite |
| `--over` | `volee waits`, `volee feedback` | L'agent n'attend plus, ou retire sa demande |
| `--look <address or file>` | `volee feedback` | L'adresse ou le fichier que l'agent vous invite à regarder |
| `--answer <answer>` | `volee feedback` | Une des réponses au choix : il en faut entre deux et six |
| `--about <subject>` | `volee feedback` | Un nom pour le sujet. Une nouvelle demande sur le même sujet remplace la précédente |
| `--harness <kind>` | `volee mcp` | Le programme dans lequel tourne l'IA, comme `codex` |
| `--project <path>` | `volee propose` | Pendant la mise en place seulement : un projet à proposer |
| `--ignore <path>`, `--because <why>` | `volee propose` | Pendant la mise en place seulement : un projet à laisser de côté, et pourquoi |

- **`volee done --stuck`** garde six lignes au plus, et la réponse dit quand elles ont été coupées. Seul l'agent qui
  fait l'action le dit, et l'agent qui le dirige lit ces lignes dans son compte rendu. Ce que volee fait ensuite suit
  [les bonnes pratiques](../guides/good-practice.md#un-agent-coincé). Dans tous les cas, c'est vous, ou le lead qui
  dirige la mission, qui lancez l'action d'un nouvel agent : volee ne lance personne, et n'arrête jamais l'agent qui
  était coincé.
- **`volee waits --back <agent>`** est à vous : elle montre de nouveau ce que cet agent semblait attendre, après que
  vous l'avez mis de côté avec `x`, ou que volee l'a fait parce que [la supposition était
  vieille](../guides/good-practice.md#une-vieille-supposition). volee ne le met plus de côté de lui-même. Un agent ne
  peut la taper que pour lui-même.
- **`volee note`** écrit dans un fichier du dossier d'état de volee que seuls ce lead et vous pouvez lire. Tapée par
  quelqu'un d'autre, elle est refusée.

## Ce que répond une commande

Une commande refusée dit pourquoi, ne change rien, et se termine avec un code différent de zéro. `volee anomalies` se
termine toujours avec zéro, quoi qu'elle trouve.

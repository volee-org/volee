---
title: Les bonnes pratiques
description: Ce que fait volee pour que vos agents consomment moins de votre quota et ne perdent aucun travail, une pratique à la fois, et comment désactiver chacune.
---

**Bien travailler avec des agents obéit à quelques règles, et volee s'en charge pour que vous n'ayez pas à y penser.** La
plupart viennent de [la documentation de Claude Code](https://code.claude.com/docs/en/best-practices). Aucune n'est
imposée : vous choisissez entre trois positions, et chaque pratique se désactive séparément.

## L'usage le plus simple

volee vous pose une seule question, une seule fois : au [premier démarrage](../start/first-start.md), ou à un moment calme
après une mise à jour.

| Vous choisissez | Son nom | Ce que fait volee |
| --- | --- | --- |
| *volee proposes* (volee propose) | `propose` | Rien de lui-même. Il donne un conseil à la fois, à un moment calme, et une touche fait ce qu'il conseille |
| *volee looks after it* (volee s'en occupe) | `look_after` | Ce qui ne vous coûte rien est fait, et le Journal (`J`) le dit, avec la façon de l'annuler. Ce qui a un coût reste seulement proposé |
| *never* (jamais) | `never` | Rien n'est fait, rien n'est dit |

Le curseur est d'abord sur *volee proposes*. Tant que vous n'avez pas répondu, volee ne fait et ne dit rien de nouveau.
Avec *never*, volee se contente de montrer vos agents, et vous ne perdez rien de ce que vous aviez.

## Changer votre choix

Le réglage s'appelle `practice`. Il se change à trois endroits, qui disent la même chose.

- **Dans volee :** `,` puis `tab` ouvre la page *good practice* (bonnes pratiques). `←` `→` changent la position. `s` passe
  de tout au projet, puis à la mission. Sur la ligne d'une pratique, `←` `→` la règlent à part. `r` retire votre choix.
- **Dans un terminal :** `volee practice` montre ce que fait volee là où vous êtes. `volee practice set never` change la
  position, et `volee practice set never --only quiet_reports` désactive une seule pratique.
- **Dans `config.lua` :**

```lua
practice = "propose"
```

Le choix le plus précis l'emporte : une mission, puis son projet, puis tout. Une pratique réglée à part, par son nom,
l'emporte sur les trois. Ce que vous choisissez dans volee l'emporte sur la ligne de `config.lua`. Aucun agent ne peut
changer ce réglage.

## Un conseil

Là où volee propose, ce qu'il a vu tient dans la ligne située sous celle du haut. `!` l'ouvre.

| Touche | Effet |
| --- | --- |
| `y` | Oui : volee le fait tout de suite |
| `n` | Pas maintenant. Après deux « pas maintenant » pour le même agent, le même projet ou la même mission, il n'est plus redit |
| `a` | Toujours : volee s'occupe désormais de cette pratique, pour le projet ou la mission que nomme la fenêtre |
| `esc` | Plus tard : le conseil reste dans la ligne |

Un conseil n'est dit que lorsque l'agent concerné est au repos et que rien ne vous attend, et jamais deux à la fois.
Chaque réponse est une ligne du Journal, avec la façon de l'annuler.

## Ce que volee ne fait jamais seul

Quel que soit votre choix, ces gestes attendent votre accord, donné pour ce geste-là :

- supprimer un travail dont rien ne prouve qu'il existe ailleurs ;
- fusionner alors qu'une vérification échoue, tourne encore ou ne peut pas être lue ;
- publier : une étiquette, une version, un push vers votre branche principale ;
- arrêter un agent qui travaille, changer ce qu'il a le droit de faire, ou répondre à votre place.

volee est [en bêta](../start/what-volee-is.md#volee-est-en-bêta) : les noms, les réglages et les tailles de cette page
peuvent changer d'une version à la suivante. Cette liste, elle, ne change pas pour autant.

## Les pratiques

Lead, coordinateur, worker : chacun est un agent, la même session Claude Code. Seul son rôle change :
ce qui lui est demandé. Un **lead** est un agent qui parle avec vous et suit tout, un **coordinateur** un agent qui
mène une mission, un **worker** un agent qui fait une tâche dans un projet. [Qui est qui](roles.md)

Chacune a un nom. C'est celui que vous donnez à `--only`, et celui que montre la page *good practice*.

### Un compte rendu qui ne demande rien

**Le problème.** Quand un agent finit son tour, l'agent placé au-dessus de lui reçoit un compte rendu. Un message qui arrive à
un agent au repos ouvre un nouveau tour, et Claude Code renvoie alors toute la conversation de cet agent.

**Ce que fait volee.** Un compte rendu qui ne demande rien à l'agent du dessus attend son prochain tour, et part avec lui. Un
exemple : un worker *vous* pose une question, et l'agent du dessus n'a rien à y faire. Un autre : un worker a fini son action
et donné son résultat, son contrôle n'a pas échoué, il ne propose rien, et une autre action de la mission continue. Si celle-ci
s'arrête ou échoue, le compte rendu part tout de suite, et la dernière action d'une mission réveille toujours. Les comptes
rendus qui arrivent en moins de 5 minutes partent ensemble, et disent lesquels volee a retenus et pourquoi. Un compte rendu dont l'agent du dessus a besoin le réveille toujours tout de suite. Un compte rendu
en attente est affiché, et `espace`, `a`, `h` l'envoie maintenant, comme `volee report now`.

**Votre choix :** `quiet_reports`. *volee looks after it* : comme ci-dessus. *volee proposes* : chaque compte rendu part tout de
suite, et un conseil dit ce que ce réveil a renvoyé. *never* : chaque compte rendu part tout de suite.

**La source.** [Manage costs](https://code.claude.com/docs/en/costs), dans la documentation de Claude Code.

### Un modèle pour chaque genre de tâche

**Le problème.** Le plus gros modèle pour toutes les tâches consomme votre quota pour rien. Et changer de modèle au milieu
d'une conversation n'est pas gratuit : chaque modèle a son propre cache, et toute la conversation est donc recalculée.

**Ce que fait volee.** Quand vous lancez un agent depuis volee, la fenêtre remplit un modèle et un niveau d'effort d'après les mots
de la tâche, et dit pourquoi : le plus fort pour le travail difficile, un moyen pour le travail ordinaire, un petit pour
lire ou ranger. Dans le doute, le travail est ordinaire. Le modèle que vous nommez l'emporte toujours, et volee dit ce
qu'il change pour votre quota. Un agent qui nomme l'effort `max`
[vous fait choisir](../reference/commands.md#quand-un-agent-en-demande-plus) avant que rien ne démarre. volee ne choisit jamais l'effort `max`, et ne change jamais de lui-même le modèle d'un
agent. [Les trois niveaux](../reference/commands.md#le-modèle-que-volee-choisit)

Un agent libre, dont la conversation est récente et pas trop longue, continue quel que soit le niveau : un nouvel agent
devrait tout relire.

**Votre choix :** `model_by_task`. il dit aussi ce qui se passe quand un agent nomme le modèle le plus fort pour un travail qui
n'est pas difficile. *volee looks after it* : volee prend son propre modèle, et le dit. *volee proposes* : volee vous pose
la question. *never* : le modèle passe, et volee le dit. Avec *never*, la fenêtre ne propose rien non plus, et un
lancement ne parle que d'un modèle nommé que volee n'aurait pas choisi.

**La source.** [Prompt caching](https://code.claude.com/docs/en/prompt-caching) et [Manage
costs](https://code.claude.com/docs/en/costs).

### Pas trop d'agents à la fois

**Le problème.** Chaque agent au travail consomme votre quota : dix à la fois le consomment environ dix fois plus vite
qu'un seul. La documentation de Claude Code en conseille trois à cinq pour la plupart des travaux.

**Ce que fait volee.** Quand un lancement met plus de 3 agents au travail, la fenêtre le dit en une ligne. L'agent démarre
comme vous l'avez demandé. Ce nombre est fixe dans cette version.

**Votre choix :** `agents_at_once`. *volee looks after it* et *volee proposes* font ici la même chose. *never* : rien n'est
dit.

**La source.** [Agent teams](https://code.claude.com/docs/en/agent-teams) et [agent
view](https://code.claude.com/docs/en/agent-view). Nos propres chiffres [n'ont trouvé aucune
limite](../project/how-we-measured.md) : ce 3 est le bas de ce que conseillent ces pages, pas une mesure.

### Deux agents sur le même fichier

**Le problème.** Deux agents qui modifient le même fichier s'écrasent l'un l'autre, ou vous laissent un conflit.

**Ce que fait volee.** Chaque agent lancé depuis volee travaille dans sa propre copie du projet. Quand vous en lancez un
dont la tâche nomme un fichier que l'action d'un autre agent nomme aussi, la fenêtre le dit en une ligne. Plus tard, deux
workers d'une mission qui modifient le même fichier sont [tous deux prévenus](when-changes-conflict.md#lavertissement).
Rien n'est arrêté.

**Votre choix :** aucun. Cette pratique protège votre travail : aucune position ne la désactive. Son nom est `same_file`.

**La source.** [Agent teams](https://code.claude.com/docs/en/agent-teams).

### Un lead devenu lourd

**Le problème.** Un lead vit plusieurs jours, et chaque réveil renvoie toute sa conversation. Une conversation neuve coûte
moins, mais un lead sait des choses que vous ne voulez pas perdre.

**Ce que fait volee.** Les cartes montrent à quel point une conversation est remplie, et si son cache est `warm` (chaud)
ou `cold` (froid). Quand un lead est lourd et au repos, volee propose pour lui une conversation neuve : le même nom, la même
place, les mêmes agents sous lui. Le lead neuf part de deux choses. D'abord un résumé que volee construit avec ce qu'il
a gardé : les missions, leurs actions, les agents, les questions en attente. Ensuite les notes du lead : volee lui demande
une fois d'écrire ce que vous avez décidé. L'ancienne conversation est arrêtée, jamais supprimée, et une touche y
ramène.

volee ne remplace rien quand quelque chose pourrait se perdre, et dit pourquoi : quelque chose tourne encore avec le lead,
une question attend, vous êtes en train de lui écrire, ou ses notes sont plus anciennes que votre dernier mot.

- **Dans cette version, seulement avec votre accord :** `espace`, `a`, `f`, ou `volee fresh <lead>`. `volee fresh <lead>
  --back` revient en arrière. Personne n'a encore prouvé qu'un lead neuf travaille aussi bien que celui qu'il remplace.
- **Seulement un lead que volee a lancé en arrière-plan.** Pour un lead ouvert dans votre propre terminal, volee prépare
  le résumé, et sa ligne vous dit d'y taper `/clear`.
- **Seulement un lead.** Un coordinateur n'est jamais remplacé, et pour un worker c'est différent : voir plus bas.

**Votre choix :** `heavy_session`. *volee proposes* et *volee looks after it* : un conseil. *never* : rien n'est dit, et la
taille reste affichée. Le même nom décide pour un worker devenu lourd.

**La source.** [Best practices](https://code.claude.com/docs/en/best-practices). Les tailles viennent de [nos propres
chiffres](../project/how-we-measured.md) : un lead est dit lourd à partir de 250 000 tokens environ, et de 120 000 une
fois son cache froid.

### Un worker devenu lourd

**Le problème.** Un worker qui enchaîne les actions garde toute la conversation des précédentes, et chaque tour la
renvoie.

**Ce que fait volee.** Quand un worker lourd a fini son action et qu'une autre attend, un agent neuf prend celle-ci. Il
travaille dans le même dossier, et part du résultat de l'action d'avant. Le worker lourd est d'abord libéré : sa
conversation est arrêtée, jamais supprimée, et le Journal dit comment la reprendre.

Quand aucune action ne l'attend, le worker lourd est libéré aussi, de la même façon. volee attend d'abord que l'agent
au-dessus de lui ait lu son résultat, puis cinq minutes, ou moins si son cache va expirer, au cas où cet agent lui
répondrait. S'il n'y a personne au-dessus, volee vous le propose seulement : vous voulez peut-être continuer avec lui.

volee garde le worker en place quand quelque chose pourrait se perdre, et le Journal dit pourquoi : un commit pas livré,
un fichier pas committé, quelque chose qui tourne encore, une question, un message en route, ou des mots que vous lui avez
écrits pendant son action. Un fait que volee ne peut pas lire compte comme l'un d'eux.

- **volee doit être ouvert.** Le daemon ne démarre aucun agent : sans volee ouvert, l'action va au worker en place.
- **Si l'agent neuf ne démarre pas**, l'action attend, et volee le dit.
- **Pendant une action, personne n'est remplacé** et volee n'écrit rien au worker. L'agent au-dessus de lui est prévenu une
  fois : la taille, ce qui n'est pas committé, et quoi conseiller. S'il n'y a personne au-dessus, le conseil est pour vous.

**Votre choix :** `heavy_session`, comme pour un lead. *volee proposes* : vous avez cinq minutes pour répondre, puis
l'action va au worker en place. *volee looks after it* : c'est fait. *never* : l'action va au worker en place.

**La source.** [Best practices](https://code.claude.com/docs/en/best-practices), et les tailles d'un lead.

### Un coordinateur quand la mission grandit

**Le problème.** Un coordinateur consomme votre quota comme n'importe quel agent : une petite mission démarre donc souvent
avec un seul agent, sans coordinateur. Puis un deuxième agent arrive, un troisième, et plus personne ne sait qui touche à
quoi.

**Ce que fait volee.** Il propose un coordinateur neuf au-dessus des agents d'une mission quand il lit l'un de ces trois
faits : deux tâches nomment le même fichier ou le même dossier, une tâche nomme l'action d'un autre agent, ou trois agents
travaillent dans la mission. Deux agents qui n'ont rien en commun ne reçoivent aucun conseil. Le coordinateur démarre avec
l'état de la mission dans ses consignes. Personne n'est arrêté, et chaque agent apprend une fois, à sa prochaine étape, à
qui il rend compte.

- **Dans cette version, seulement avec votre accord :** `y` sur le conseil, ou `volee mission coordinate <mission>`. Lancé
  tout seul, le coordinateur n'a pas encore été vu démarrer entièrement deux fois de suite.
- **Le retour en arrière :** `volee mission coordinate <mission> --back`. Le coordinateur est prévenu, et c'est à vous de
  mettre fin à sa session.

**Votre choix :** `coordinator_worth`. *volee proposes* et *volee looks after it* : un conseil. *never* : rien n'est dit.

**La source.** Aucune dans la documentation de Claude Code : les missions sont propres à volee. La raison se trouve dans
[nos propres chiffres](../project/how-we-measured.md).

### Le travail qui reste

**Le problème.** Une mission finit alors qu'un de ses agents garde des commits qui n'ont pas été livrés, et leur
place est dans une autre mission ouverte du même projet.

**Ce que fait volee.** Dans cette version, seulement ce que vous demandez : `volee mission handover <agent>` fait de
l'agent un worker de l'autre mission, avec une seule action là-bas : livrer ce qu'il garde. `--dry-run` dit ce qui serait
fait, et `--back` l'annule. Aucun commit n'est déplacé : l'agent fusionne l'autre branche dans la sienne, puis livre.
Personne n'est réveillé ni arrêté, et rien n'est supprimé.

**Votre choix :** `hand_over`. Il est gardé, et ne fait rien dans cette version : un essai réel a montré un conseil qui
visait le mauvais agent et la mauvaise mission. Sa ligne dit `nothing` (rien).

**La source.** Aucune dans la documentation de Claude Code : cette pratique est propre à volee.

### Un agent coincé

**Le problème.** Après deux essais ratés sur le même problème, une conversation est pleine de ce qui n'a pas marché, et
une conversation neuve fait mieux.

**Ce que fait volee.** Les consignes de chaque worker lui disent de s'arrêter après deux essais ratés et de le dire,
avec `volee done --stuck`. Son action est alors montrée comme coincée, pas comme faite, et sa mission n'est ni finie ni
close. volee ne compte aucun essai et ne lit rien dans les mots de l'agent : seul l'agent le dit.

**Votre choix :** `stuck_agent`. *never* : l'action est marquée, et rien n'est proposé. *volee proposes* : un conseil, dont
le oui ajoute l'action à la mission pour un agent neuf. *volee looks after it*, seulement là où vous avez réglé cette
pratique à part, par son nom : l'action est ajoutée sans le conseil. Dans tous les cas, c'est vous qui lancez cette
action : volee ne lance et n'arrête personne.

**La source.** [Best practices](https://code.claude.com/docs/en/best-practices).

### Une mission finie

**Le problème.** Une mission finie reste dans toutes les listes tant que vous ne l'avez pas
[close](tidy-up.md#clore-une-mission).

**Ce que fait volee.** Il dit qu'une mission est finie quand chaque action est faite, que personne n'y travaille, n'y
demande ni n'y attend quoi que ce soit, et que rien n'a changé depuis 10 minutes. La clôture est celle que vous feriez à
la main. Elle est refusée en entier dès que quelque chose pourrait se perdre : un travail qui n'est pas dans sa base, un
changement qui n'est pas dans un commit, un agent qui n'est pas au repos.

**Votre choix :** `close_finished`. *never* : rien. *volee proposes* : un conseil, dont le oui clôt la mission. *volee
looks after it*, seulement là où vous avez réglé cette pratique à part, par son nom : la mission est close, et le Journal
dit ce qui a été supprimé et comment retrouver chaque conversation. Seuls ses propres agents au repos sont arrêtés, jamais
un lead, et leurs conversations restent.

**La source.** Aucune dans la documentation de Claude Code : cette pratique est propre à volee.

### La fusion automatique

**Le problème.** Un petit travail sans risque attend que vous appuyiez sur une touche.

**Ce que fait volee.** Il peut fusionner un travail fini, à faible risque, dont les vérifications réussissent. Cela se choisit
projet par projet.

**Votre choix :** `auto_merge`. *never* : rien. *volee proposes* : dès qu'un travail passerait, un conseil dont le oui le
fusionne. *volee looks after it*, seulement là où vous avez réglé cette pratique à part, par son nom, pour un projet : la
fusion. Un projet que `auto_merge_repos` cite dans vos [règles](../reference/rules.md#fusionner-tout-seul) fusionne comme
avant. Rien n'est fusionné quand des vérifications échouent, tournent encore ou ne peuvent pas être lues.

**La source.** Aucune dans la documentation de Claude Code : cette pratique est propre à volee.

### Une vieille supposition

**Le problème.** volee lit parfois, dans les derniers mots d'un agent, qu'il semble vous attendre. C'est une supposition.
Elle reste parmi ce qui vous attend tant que vous n'y avez pas répondu ou que vous ne l'avez pas mise de côté avec `x`, et les
anciennes s'accumulent.

**Ce que fait volee.** Une supposition vieille de plus de 24 heures est mise de côté, exactement comme avec `x`. Rien n'est
envoyé à l'agent, et il n'est pas arrêté. Le Journal dit de qui elle venait, et `volee waits --back <agent>` la montre de
nouveau. Une vraie question, une autorisation, et ce qu'un agent a dit avec `volee waits` ne partent jamais ainsi.

**Votre choix :** `old_guessed_waits`. *volee looks after it* : comme ci-dessus. *volee proposes* : un conseil pour chaque
agent. *never* : rien.

**La source.** Aucune dans la documentation de Claude Code : cette pratique est propre à volee.

### La machine que vos agents se partagent

**Le problème.** Plusieurs agents qui lancent tous leurs tests en même temps saturent les processeurs, et leurs
compilations remplissent le disque.

**Ce que fait volee.** Il compte les suites de tests entières que vos agents disent avoir en cours. À partir de deux, la
ligne du haut le dit, à tout le monde. Là où vous l'avez choisi, l'action suivante d'une mission attend pendant ce temps :
15 minutes au plus, et `U` la laisse partir. Aucune commande d'un agent n'est retardée, refusée ni arrêtée, et une action
que vous avez lancée vous-même n'attend jamais. Cela ménage le disque et décide qui passe en premier. Cela ne fait gagner
aucune minute.

**Votre choix :** `share_machine`. *never* : rien. *volee proposes* : un conseil. *volee looks after it*, seulement là où
vous avez réglé cette pratique à part, par son nom : l'attente. `share.at_once` et `share.first`, dans `config.lua`, disent
à partir de combien de suites et qui passe en premier.

**La source.** Aucune dans la documentation de Claude Code : cette pratique est propre à volee, et mesurée sur une seule
machine.

### La limite de votre abonnement

**Le problème.** À la limite, tous les agents s'arrêtent au milieu de leur travail, jusqu'à la remise à zéro.

**Ce que fait volee.** Il lit la part utilisée, sur les 5 heures et sur la semaine. À partir de 80 % de l'une ou de
l'autre, la suite peut attendre la remise à zéro : l'action suivante d'une mission, l'agent neuf qui la ferait, et un
lancement demandé par un agent. Ensuite tout repart un par un, à une minute d'intervalle. Aucun agent au travail n'est
arrêté. **Ce que vous lancez vous-même n'attend jamais** : volee vous prévient seulement. Le Journal dit ce qui attend,
pourquoi et jusqu'à quand, et `volee usage --let-go` le laisse partir.

Claude Code ne donne cette part qu'à une ligne d'état. volee en met donc une aux agents qu'il démarre, et elle exécute
la vôtre : même texte, mêmes couleurs. Il n'écrit dans aucun de vos fichiers. Dans un projet qui a sa propre ligne
d'état, ou quand volee ne peut pas lire laquelle est la vôtre, il n'en met pas. La limite est alors inconnue
(*unknown*), et volee propose la même pause au premier arrêt par la limite.

**Votre choix :** `quota_stop`. *volee looks after it* : la suite attend. *volee proposes* : un conseil chaque fois qu'une
des deux périodes approche de sa limite, avec les agents qui ont le plus consommé dans la dernière heure ; avec votre
accord, la suite attend. *never* : rien. `limit.near` et `limit.read`, dans `config.lua`, disent à partir de quelle part,
et si volee la lit.

**La source.** [La ligne d'état](https://code.claude.com/docs/en/statusline) de Claude Code, pour la part. Les 80 % sont un
choix de départ de volee, pas une mesure.

## Avec une autre IA que Claude Code

L'agent que volee prend en charge aujourd'hui est [Claude Code](../reference/agents.md). Ces pratiques ne lui sont pas
toutes liées.

- **Ce qui vaut pour n'importe quel programme d'agent :** les règles, qui sont propres à volee. Le choix entre trois
  positions, un modèle pour chaque genre de tâche, le nombre d'agents à la fois, le coordinateur d'une mission qui
  grandit, la mission finie, le travail qui reste, l'agent qui se dit coincé, et le même fichier, vu à travers git.
- **Ce qui ne vaut pas :** tout ce que volee mesure à travers Claude Code. La taille d'une conversation, l'état de son
  cache, un arrêt par le quota, une attente supposée, un test en cours. Donc pas de lead neuf, ni de compte rendu qui attend un
  moment moins coûteux.

Un programme qui ne donne aucune mesure à volee ne reçoit aucun conseil. volee ne devine pas une taille d'après un nombre
de mots, ni un quota d'après une horloge.

## Ensuite

[Comment nous avons mesuré](../project/how-we-measured.md) : ce sur quoi reposent ces pratiques, et ce qui va contre elles.

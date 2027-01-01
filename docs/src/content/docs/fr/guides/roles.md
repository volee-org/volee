---
title: "Lead, mission, worker : qui est qui"
description: Un travail qui grandit, écran par écran. Un agent et sa mission, un deuxième agent, un coordinateur, un lead, et ce qu'un agent a lancé.
---

volee montre tous vos agents de code sur un seul écran et peut en lancer pour vous. Cette page suit un
travail inventé pendant qu'il grandit, et nomme ce qui apparaît à l'écran à chaque étape.

Chaque image est un vrai écran de volee 0.34.0. Ses agents sont joués : aucun modèle d'IA n'a tourné, et
leurs noms sont inventés. Un numéro sur une image renvoie à une ligne sous elle. Après la première, une
image est une partie de l'écran : sélectionnez-la pour ouvrir l'écran entier. Les écrans de volee sont en
anglais.

Rien ici n'est une marche à monter. Un seul agent suffit souvent : [votre façon de
travailler](your-way.md) passe d'abord.

## Un agent, une tâche : une mission

Vous avez une chose à faire : réparer les liens morts d'un guide. Tapez `espace`, `a`, `w`, écrivez
la phrase, puis `↵`. volee lance un **agent**, une session de Claude Code, et ouvre une **mission** pour
lui. [Confier un travail à un agent](give-work.md)

![L'écran entier de volee avec un agent. À gauche, une liste avec une ligne sous MISSIONS, links. Au milieu, une carte nommée MISSION links, au travail : réparer les liens morts du guide. Sous la liste, un panneau dit son projet, sa branche, sa mission et son rôle.](../../../../../public/who/one.webp)

1. La carte de la mission. Avec un seul agent, l'agent et sa mission sont une seule carte.
2. La liste de gauche. Votre mission y a une ligne, sous *MISSIONS*.
3. Le panneau de l'agent sélectionné : son projet, sa branche, son rôle, qui l'a lancé.
4. La ligne du bas dit les touches du moment.

Une mission, c'est trois choses :

- **Un objectif**, en une ligne : ce que vous avez écrit.
- **Une branche** dans votre projet, au nom de la mission : `mission/links`. L'agent travaille dans une
  copie du projet, sur cette branche. Votre dossier ne change pas.
- **Une liste d'actions.** Une **action** est une chose qui a été demandée. Ici il y en a une.

`+` sur la carte les montre :

![La mission links vue de plus près. Son objectif : réparer les liens morts du guide. Sa branche, mission/links, pas encore publiée. Une action, avec un agent dessus, qui modifie guide.md en ce moment.](../../../../../public/who/actions.webp)

1. L'objectif.
2. La branche de la mission. *Not published yet* (pas encore publiée) : rien n'en a été poussé.
3. L'action. `●` veut dire qu'un agent est dessus.

Là, `a` ajoute une action. Le même agent la prend quand il est libre.

**Pourquoi une mission pour un seul agent ?** Le travail a sa place à lui dès la première minute : une
branche, et une liste. Et il peut grandir sans repartir de zéro, comme le montre la suite.

## L'objectif grandit : un deuxième agent, puis un coordinateur

### Un deuxième agent rejoint la mission

Le guide en français a les mêmes liens morts. Vous le demandez à un deuxième agent, dans la même
mission :

```sh
volee launch worker . links-fr \
  "Fix the same links in the French guide" \
  --mission links
```

![Le côté droit de l'écran avec deux agents. Sous la ligne du haut, la fin d'une ligne de conseil : both name docs/guide.md, a fresh coordinator, ! answers. Dessous, la carte MISSION links dit 2 working, et deux cartes pendent sous elle : links et links-fr.](../../../../../public/who/two.webp)

1. Une ligne de conseil. La partie suivante l'explique.
2. La carte de la mission. Ce n'est plus un agent : elle compte ses agents, `2 working` (2 au travail).
3. Le premier agent. Il n'a pas été arrêté, et il garde sa place.
4. Le deuxième agent. Il a une copie du projet pour lui, qui part de la branche de la mission.

La liste de gauche a toujours une seule ligne : la mission.

Chaque agent apporte son travail dans la branche de la mission : à la fin, il y a [une seule branche à
lire](run-a-mission.md#une-branche-par-projet).

Personne n'a encore la charge de cette mission. Vous l'avez demandée, donc c'est vous.

### Quand volee propose un coordinateur

Un **coordinateur** est un agent qui a la charge d'une mission. Il dit qui touche à quoi, et lit les
comptes rendus des agents de la mission. Il n'écrit pas de code : c'est sa consigne.

volee en propose un seulement quand il lit un fait. Il lit les tâches et les actions, jamais ce qu'un
agent a dit :

| Le fait | Ce que dit le conseil |
| --- | --- |
| Deux tâches nomment le même fichier ou le même dossier | <em lang="en">the tasks of links and links-fr both name docs/guide.md</em> |
| Une tâche nomme l'action que fait un autre agent | <em lang="en">the task of links-fr names action 1, which links does</em> |
| Ni l'un ni l'autre, et trois agents travaillent dans la mission | <em lang="en">3 agents work in it</em> |

Deux agents dont les tâches n'ont rien en commun ne reçoivent aucun conseil.

Ici les deux tâches nomment `docs/guide.md`. `!` ouvre le conseil :

![La fenêtre du conseil, à propos de links. Seen, ce qui a été vu : 2 agents et pas de coordinateur, les tâches de links et de links-fr nomment toutes deux docs/guide.md. Why, pourquoi : un coordinateur neuf au-dessus d'eux dit qui touche à quoi et lit leurs comptes rendus. Puis les choix : y oui, n pas maintenant, a toujours, esc plus tard.](../../../../../public/who/advice.webp)

1. La mission dont il parle.
2. *Seen* (vu) : le fait.
3. *Why* (pourquoi) : ce qu'un coordinateur apporterait, et ce qu'il coûte. La phrase entière finit
   ainsi : <em lang="en">It adds about a third to what two workers cost, a quarter from three, by what was
   measured on few missions. Nobody is stopped, and one command goes back.</em> Il ajoute environ un tiers
   au coût de deux workers, un quart à partir de trois, d'après peu de missions mesurées. Personne n'est
   arrêté, et une commande revient en arrière.
4. `y` : volee lance un coordinateur au-dessus des deux agents.
5. `a` : la même chose, et votre choix est gardé pour ce projet. Dans cette version, volee demande encore
   avant d'en lancer un.
6. `n` : pas maintenant. Un deuxième *not now* pour la même mission met fin à ce conseil. `esc` : plus
   tard.

**Qui décide ?** Vous, avec `y`. Vous pouvez aussi taper `volee mission coordinate links`, et un lead
au-dessus de la mission le peut aussi. Un agent de la mission ne le peut pas.

**Vous ne voulez jamais ce conseil ?** Réglez `coordinator_worth` sur *never* (jamais). [Un coordinateur
quand la mission grandit](good-practice.md#un-coordinateur-quand-la-mission-grandit)

### Avant et après votre oui

Le même endroit de l'arbre, avant et après :

![Avant : la carte MISSION links, 2 working, avec les agents links et links-fr sous elle.](../../../../../public/who/before.webp)
![Après : la carte du haut est maintenant MISSION links-coordinator, au travail, avec les deux mêmes agents sous elle, au même endroit.](../../../../../public/who/after.webp)

1. La carte de la mission. Avant, aucun agent n'est derrière elle. Après, c'est la carte du
   coordinateur, une nouvelle session nommée `links-coordinator`.
2. Le premier agent, au même endroit.
3. Le deuxième agent, au même endroit.

**Ce qui reste.** Les deux agents, dans les mêmes sessions : personne n'est arrêté ni relancé. Leurs
commits, leurs copies, la branche `mission/links` et les actions.

**Ce qui change.** Une session de plus utilise votre quota, la quantité de travail que permet votre
abonnement. Les agents rendent maintenant compte au coordinateur. Chacun l'apprend une fois, à sa
prochaine étape, et personne n'est réveillé. Le Journal (`J`) en garde une ligne.

**Pour revenir en arrière :**

```sh
volee mission coordinate links --back
```

La mission est de nouveau à vous. Le coordinateur apprend qu'il ne coordonne plus rien. Sa session
reste jusqu'à ce que vous y mettiez fin.

**Quand cela n'en vaut pas la peine.** Avec un seul agent, jamais : volee ne le propose pas. Avec deux
agents dont les tâches ne se croisent pas, vous pouvez vous en passer. Un coordinateur ajoute environ un
tiers au coût de deux agents, et environ un quart à partir de trois. [Ces
chiffres](../project/how-we-measured.md) viennent de peu de missions.

**Vous savez dès le début que l'objectif est gros ?** `espace`, `a`, `m` ouvre une mission avec son
coordinateur. [Mener une mission](run-a-mission.md)

![Dans l'arbre, la sélection part d'un worker en rouge, qui attend une autorisation. Elle monte au coordinateur de sa mission, monte encore au lead, puis redescend au worker.](../../../../../public/films/tree.webp)
*Suivez la sélection : un worker, son coordinateur, puis le lead au-dessus d'eux.*

## Le lead

Un **lead** est la session à qui vous parlez. Vous lui dites ce que vous voulez, comme cela vient. Il
ouvre les missions, et vous tient au courant. volee le prévient quand un agent sous lui finit
un tour.

Un coordinateur s'occupe d'une mission. Un lead s'occupe de tout ce que vous demandez, pendant des
jours.

`espace`, `a`, `l` en lance un. [Travailler avec un lead](work-with-a-lead.md)

![L'arbre avec un lead. En haut, une carte au cadre double, LEAD lead-shop. Sous elle, sur une branche, la mission search. À droite, sous les mots Without a lead, la mission de links-coordinator et ses deux agents. Plus bas, sous On their own, une carte au cadre en tirets, try-cache.](../../../../../public/who/lead.webp)

1. Le lead, en haut, avec un cadre double.
2. Une mission que le lead a ouverte. Elle pend sous le lead.
3. *Without a lead* (sans lead) : les missions que vous avez ouvertes vous-même. Elles restent à vous.
4. *On their own* (seules) : une session que vous avez lancée dans un terminal, sans rôle. Son cadre est
   en tirets.

**Ce qu'un lead ne fait pas.** Deux choses différentes sont écrites ici. *volee refuse* veut dire que
volee ne le fait pas pour le lead, quoi qu'il demande. *C'est sa consigne* veut dire que le lead a lu
cette instruction : volee ne vérifie pas qu'il la suit.

| Quoi | Pour un lead |
| --- | --- |
| Modifier un fichier avec un outil d'édition | volee refuse : un lead que volee lance n'a pas cet outil |
| Modifier un fichier avec une commande du terminal | Sa consigne est de ne pas le faire |
| Donner une autorisation à un agent | volee refuse : c'est vous qui répondez |
| Répondre à une question pour vous | volee refuse, sauf si vous [l'activez](work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous) |
| Fusionner quand les derniers tests ont échoué | volee refuse. Vous le pouvez toujours |
| Fusionner, ou clore une mission, sans votre demande | Sa consigne est de ne pas le faire |
| Pousser | Sa consigne est de ne pas le faire |

Une session dont vous faites un lead avec `L` garde ses outils d'édition.

**Quand en avoir un.** Vous avez plusieurs objectifs, pour des jours. Ou vous passez votre temps à dire à
vos agents quoi faire ensuite. Pour trois petites tâches aujourd'hui, trois agents suffisent. Un seul
lead suffit pour tous vos projets.

**Avec un deuxième lead**, l'arbre montre un lead à la fois, et une rangée d'onglets les nomme :

![Le haut de l'arbre avec deux leads. Une rangée de trois onglets : 1 lead-shop, où un agent attend, 2 lead-docs, au repos, 3 on their own. Dessous, la carte LEAD lead-shop dit qu'un worker attend.](../../../../../public/who/tabs.webp)

`]` et `[` vont d'un onglet au suivant, un chiffre ouvre cet onglet, et `v` liste tout le monde.

## Lancé : ce qu'un agent a démarré lui-même

Un agent démarre des choses dans sa propre session : une commande qui tourne en arrière-plan, comme les
tests ou un serveur, ou un **sous-agent**, un assistant que Claude Code fait tourner pour lui. volee les
appelle toutes *launched* (**lancé**), et les montre sous la carte de leur agent.

![La carte MISSION search, au travail, avec la marque ▷2 sur son cadre. Sous la carte, trois lignes : npm test, échoué, puis Explore, un sous-agent, depuis moins d'une minute, puis une commande qui tourne, depuis moins d'une minute.](../../../../../public/who/launched.webp)

1. `▷2` : deux autres choses tournent, qui n'ont pas de ligne sous la carte.
2. `✗` : une commande qui a échoué. Elle reste là jusqu'à ce que l'agent lance autre chose ou finisse son
   tour.
3. Un sous-agent qui tourne.
4. Une commande qui tourne, et depuis quand.

**Ce n'est pas un worker.**

| Comparer | Un worker | Une chose lancée |
| --- | --- | --- |
| Ce que c'est | Une session de Claude Code | Une commande, un sous-agent ou un programme, dans la session d'un agent |
| Lancé par | Vous, un lead ou un coordinateur, en passant par volee | Son agent |
| Il a | Une carte, une copie du projet, une branche, une action | Une ligne sous la carte de son agent |
| Vous pouvez | L'ouvrir, lui écrire, lire son travail | Lire ce qu'elle écrit |

volee n'en lance aucune et n'en arrête aucune. Il les montre.

`O` (`maj` et `o`) les ouvre pour l'agent sélectionné :

![Le haut gauche de la fenêtre launched by search. Une liste de cinq : npm test, échoué, puis trois commandes qui tournent, puis Explore, un sous-agent. Dessous, la commande npm test en entier, et son état : échoué.](../../../../../public/who/launched-window.webp)

1. Ce qui a échoué vient d'abord.
2. Puis ce qui tourne.
3. Un sous-agent n'écrit pas de sortie : il a une tâche.
4. La commande entière de celle que vous avez choisie, où elle en est, et ce qu'elle écrit.

**Quand regarder.** Quand une carte dit *failed* (échoué). Ou quand un agent est *working* (au travail)
depuis longtemps : la fenêtre dit quand chaque commande a écrit pour la dernière fois. [Ce qu'il a
lancé](give-work.md#voir-ce-quil-fait-tourner)

## Une carte, signe par signe

![La carte MISSION search, avec un cadre rouge. Sur son cadre : le signe d'une mission et son nom, puis ▷2, puis un signe rouge et le mot permission. Dedans : npm publish, puis +2 −0 ↑2, puis Last did: runs npm publish. Sous la carte, deux lignes de choses lancées.](../../../../../public/who/card.webp)

1. Le signe du rôle, et le nom. `▣` est une mission, `◆` est un lead.
2. Ce qu'il a lancé et qui n'a pas de ligne.
3. L'état. `◉` en rouge : il vous attend. Ici il demande une autorisation.
4. Ce qu'il demande, ou ce qu'il fait en ce moment.
5. Ses changements : lignes ajoutées, lignes retirées, et `↑2`, deux commits que `main` n'a pas.
6. La dernière chose qu'il a faite.
7. Ce qu'il a lancé.

Les états :

| Signe | L'agent |
| --- | --- |
| `◉` rouge | Vous attend : une autorisation, une question |
| Un signe qui tourne | Travaille |
| `✓` vert | A fini : il y a quelque chose à lire |
| `○` | Est au repos |
| `✗` rouge | A échoué |
| `◐` jaune | Aimerait votre avis, et continue |

Les cadres :

| Cadre | Qui |
| --- | --- |
| Double | Un lead |
| Simple, aux coins carrés | Une mission |
| Léger, aux coins arrondis | Un worker |
| En tirets | Une session seule |

Un **agent** d'une mission est appelé **worker** dès qu'il a écrit du code. [Tous les
signes](../reference/signs.md)

### La liste de gauche

![La liste de gauche. Sous LEADS, une ligne : lead-shop. Sous MISSIONS, deux lignes : links-coordinator et search. Sous ON THEIR OWN, une ligne : try-cache. Dessous, le panneau de l'agent sélectionné, lead-shop.](../../../../../public/who/rail.webp)

1. *LEADS* : une ligne par lead.
2. *MISSIONS* : une ligne par mission.
3. *ON THEIR OWN* (seules) : les sessions sans rôle.
4. Le panneau de l'agent sélectionné.

La liste de gauche montre les leads, les missions et les sessions seules. Les workers d'une mission se voient dans l'arbre, sous sa carte.

## Je veux...

| Je veux | Utiliser | La touche |
| --- | --- | --- |
| Faire une chose, et être là | Un agent, dans votre terminal | Aucune : volee le trouve |
| Confier une tâche | Un agent et sa mission | `espace` `a` `w` |
| Ajouter une étape à cette tâche | Une action de plus | `+` sur la carte, puis `a` |
| Faire une deuxième chose en même temps, dans la même mission | Un deuxième agent | `volee launch worker` avec `--mission` |
| Que quelqu'un dise qui touche à quoi | Un coordinateur | `!` puis `y`, quand volee le propose |
| Lancer un gros objectif, dans un projet ou plusieurs | Une mission avec son coordinateur | `espace` `a` `m` |
| Ne plus dire à chaque agent quoi faire ensuite | Un lead | `espace` `a` `l` |
| Donner un rôle à une session que j'ai déjà | Un lien | `L` |
| Voir ce qu'un agent a lancé | La fenêtre de ce qu'il a lancé | `O` |
| Répondre à l'agent qui attend | Messages | `M` |
| Lire ce qui est fini | To review (à relire) | `R` |

## Les mots

- **Agent** : une session de Claude Code que volee montre.
- **Mission** : un objectif, une branche dans chaque projet qu'elle touche, et une liste d'actions. Tout
  travail que vous confiez en est une.
- **Action** : une chose demandée dans une mission.
- **Branche** : la ligne de travail d'une mission dans un projet, `mission/` et son nom. Les agents de la
  mission y apportent leurs commits.
- **Worker** : un agent qui fait les actions d'une mission, dans un projet.
- **Coordinateur** : l'agent qui a la charge d'une mission, au-dessus de ses workers.
- **Lead** : la session à qui vous parlez, au-dessus des missions qu'il ouvre.
- **Sous-agent** : un assistant que Claude Code fait tourner dans la session d'un agent.
- **Lancé** (*launched*) : ce qu'un agent a démarré lui-même : des commandes, des sous-agents, des
  programmes.
- **Seules** (*On their own*) : les sessions que vous avez lancées dans un terminal, sans rôle.

## Pour aller plus loin

- [Qui fait quoi](who-does-what.md) : ce qui est une IA, ce qui est volee, et ce que vous seul faites.
- [Ce qu'un lead peut faire à votre place](work-with-a-lead.md#ce-quun-lead-peut-faire-à-votre-place).
- [Lire un travail et le fusionner](read-and-merge.md), puis [clore la mission](tidy-up.md#clore-une-mission).
- [Ce que volee ne peut pas empêcher](../start/security.md#ce-que-volee-ne-peut-pas-empêcher).

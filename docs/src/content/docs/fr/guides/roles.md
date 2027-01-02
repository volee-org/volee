---
title: "Lead, mission, worker : qui est qui"
description: Chaque rôle est un agent. Qui est au-dessus de qui, comment une mission naît et grandit, dans un projet ou plusieurs, et ce que veut dire chaque signe à l'écran.
---

Lead, coordinateur, worker : chacun est un **agent**, la même session Claude Code. Seul son rôle
change : ce qui lui est demandé.

| Son rôle | Ce que fait cet agent | Ce que volee lui refuse | Ce qui est seulement sa consigne |
| --- | --- | --- | --- |
| **Lead** | Parle avec vous et suit tout | Les outils qui modifient un fichier, quand volee le lance | Ne pas modifier un fichier par une commande. Ne pas fusionner, clore ni pousser sans votre accord |
| **Coordinateur** | Mène une mission | Les mêmes outils, quand volee le lance | Dire qui touche à quoi. Ne jamais clore sa mission |
| **Worker** | Fait une tâche dans un projet | Rien dans ses outils : vos autorisations s'appliquent | Rester dans ses fichiers, et apporter son travail dans la branche de sa mission |
| **Seul** | Ce que vous lui avez demandé dans son terminal | Rien | Rien : volee ne lui a écrit aucune consigne |

*volee refuse* veut dire que volee ne le fait pas, quoi que l'agent demande. *C'est sa consigne* veut
dire que l'agent a lu cette instruction : volee ne vérifie pas qu'il la suit. Aucun agent ne peut
donner une autorisation à un autre : c'est vous qui répondez.

Ce qui n'est pas un agent :

- **Vous.**
- **Une mission** : un objectif, une branche et une liste d'actions. Elle a des agents.
- **volee** : un programme, sans IA dedans. Il montre vos agents Claude Code sur un seul écran, et peut
  en lancer pour vous.
- **Un sous-agent** : un assistant dans la session d'un agent. Une commande qu'un agent a lancée n'est
  pas un agent non plus.

## Qui est au-dessus de qui

Vous ouvrez volee en tapant `volee` dans un terminal : [les premiers pas](../start/first-steps.md) le
racontent. Voici ce qu'il tient ensuite ensemble :

<!-- PICTURE: lead-missions -->

- Vous parlez à un lead.
- Le lead ouvre des missions.
- Une mission a un agent, ou plusieurs.

À l'écran, chaque agent est une **carte**, un petit cadre avec son nom. Les cartes pendent les unes sous
les autres : c'est **l'arbre**. Les écrans de volee sont en anglais.

**Une mission naît de deux façons.**

- Vous dites à votre lead ce que vous voulez, avec vos mots, et le lead ouvre la mission. Dès que vous
  avez un lead, c'est la façon habituelle.
- Vous l'ouvrez vous-même : `espace`, `a`, `w` pour un agent, `espace`, `a`, `m` pour une mission avec
  son coordinateur.

Les deux donnent la même mission.

**Un lead est un choix.** Une mission sans lead est une façon à part entière d'utiliser volee : c'est vous qui
êtes au-dessus d'elle. [Mener une mission](run-a-mission.md) raconte cette façon du début à la fin, et
[travailler avec un lead](work-with-a-lead.md) raconte une journée avec un lead.

Rien ici n'est une marche à gravir. Un seul agent suffit souvent : [votre façon de
travailler](your-way.md) passe d'abord.

Cette page suit un travail inventé pendant qu'il grandit. Chaque image est un vrai écran de volee
0.34.0. Ses agents sont joués : aucun modèle d'IA n'a tourné, et leurs noms sont inventés. Un numéro
sur une image renvoie à une ligne sous elle. Après la première, une image est une partie de l'écran :
sélectionnez-la pour ouvrir l'écran entier.

## Le lead

Un **lead** est un agent qui parle avec vous et suit tout. Vous lui dites ce que vous voulez, comme cela vient. Il
ouvre les missions, et vous tient au courant. volee le prévient quand un agent sous lui finit un tour.

`espace`, `a`, `l` en lance un. [Travailler avec un lead](work-with-a-lead.md)

**Ce qu'un lead ne fait pas.**

| Quoi | Pour un lead |
| --- | --- |
| Modifier un fichier avec un outil d'édition | volee refuse : un lead que volee lance n'a pas cet outil |
| Modifier un fichier avec une commande du terminal | Sa consigne est de ne pas le faire |
| Donner une autorisation à un agent | volee refuse : c'est vous qui répondez |
| Répondre à une question pour vous | volee refuse, sauf si vous [l'activez](work-with-a-lead.md) |
| Fusionner quand les derniers tests ont échoué | volee refuse. Vous le pouvez toujours |
| Fusionner, ou clore une mission, sans votre accord | Sa consigne est de ne pas le faire |
| Pousser | Sa consigne est de ne pas le faire |

Une session dont vous faites un lead avec `L` garde ses outils d'édition.

**Ce qu'un lead fait de lui-même.** Il ouvre une mission, ajoute un agent à une mission sous lui, et
donne un coordinateur à une mission sous lui. Sa consigne est de ne jamais avoir plus de trois agents à
la fois sans votre accord.

**Quand en avoir un.** Vous avez plusieurs objectifs, sur plusieurs jours. Ou vous passez votre temps à dire à
vos agents quoi faire ensuite. Pour trois petites tâches aujourd'hui, trois agents suffisent. Un seul
lead suffit pour tous vos projets.

## Un agent, une tâche : une mission

Votre projet s'appelle `shop`. Vous dites à votre lead, `lead-shop` :

> Les liens du guide sont morts. Fais-les réparer.

Le lead ouvre une mission. Il lance cette commande dans sa propre session :

```sh
volee launch worker shop links "Fix the dead links of the guide in docs/guide.md."
```

`shop` est le projet, `links` est le nom de l'agent, et celui de la mission qu'il ouvre. La commande
s'appelle `launch worker` quel que soit le nombre d'agents. Un agent seul dans sa mission est montré
comme sa mission.

Sans lead, vous faites la même chose : `espace`, `a`, `w`, écrivez la phrase, puis `↵`. Ou vous tapez
cette commande dans un terminal. [Confier un travail à un agent](give-work.md)

![L'écran entier de volee. Au milieu, l'arbre : une carte au cadre double, LEAD lead-shop, et sous elle, sur une branche, une carte nommée MISSION links, au travail : réparer les liens morts du guide. À gauche, une liste avec lead-shop sous LEADS et links sous MISSIONS, puis un panneau sur l'agent sélectionné.](../../../../../public/who/one.webp)

1. Le lead. Sa carte dit `missions 1  workers 0` : un agent qui est seul dans sa mission est compté
   comme la mission, pas comme un worker.
2. La carte de la mission. Avec un seul agent, l'agent et sa mission sont une seule carte. Elle pend
   sous le lead qui l'a ouverte.
3. La liste de gauche. Votre mission y a une ligne, sous *MISSIONS*.
4. Le panneau de l'agent sélectionné : son projet, sa branche, son rôle. `ctx ?` : volee ne sait pas
   encore à quel point sa mémoire est pleine. *not committed* (pas dans un commit) : il a des
   changements qu'aucun commit ne contient.
5. La ligne du bas dit les touches du moment. `J` ouvre le Journal, la liste de ce qui s'est passé.

`○ idle` (au repos) sur le lead : il est là, sans rien à faire.

Une mission, c'est trois choses :

- **Un objectif**, en une ligne : ce que vous avez écrit.
- **Une branche** dans votre projet, au nom de la mission : `mission/links`. L'agent travaille dans une
  copie du projet que volee crée pour la mission, directement sur cette branche. Votre dossier ne
  change pas.
- **Une liste d'actions.** Une **action** est une chose qui a été demandée. Ici il y en a une.

`+` sur la carte les montre :

![La mission links vue de plus près. Son objectif : réparer les liens morts du guide. Sa branche, mission/links, pas encore publiée. Une action, avec un agent dessus, qui modifie guide.md en ce moment.](../../../../../public/who/actions.webp)

1. L'objectif.
2. La branche de la mission. *Not published yet* (pas encore publiée) : son travail n'est pas encore
   dans `main`.
3. L'action. `●` veut dire qu'un agent est dessus.

Là, `a` ajoute une action. Le même agent la prend quand il est libre.

**Pourquoi une mission pour un seul agent ?** Le travail a sa place à lui dès la première minute : une
branche, et une liste. Et il peut grandir sans repartir de zéro, comme le montre la suite.

## L'objectif grandit

Une mission grandit en trois étapes. Ces trois dessins sont les nôtres, ce ne sont pas des écrans.
Chaque agent a un cadre arrondi, et la mission un cadre carré.

```text
1. Un agent. La mission et son agent partagent une seule carte.

   ┌─ MISSION links ────────────────┐
   │ l'agent links                  │
   └────────────────────────────────┘

2. Un deuxième agent. La carte du haut est la mission seule.
   Le premier agent descend d'un cran, avec une carte à lui.

   ┌─ MISSION links ────────────────┐
   │ aucun agent derrière la carte  │
   └────────────────────────────────┘
      ├── ╭─ links ────────╮   agent : le premier, la même session
      │   ╰────────────────╯
      └── ╭─ links-docs ───╮   agent : le deuxième
          ╰────────────────╯

3. Un coordinateur. Un nouvel agent tient la carte du haut.

   ┌─ MISSION links-coordinator ────┐
   │ l'agent links-coordinator      │
   └────────────────────────────────┘
      ├── ╭─ links ────────╮   agent
      │   ╰────────────────╯
      └── ╭─ links-docs ───╮   agent
          ╰────────────────╯
```

En clair : avec un seul agent, une seule carte est à la fois la mission et son agent. Avec un deuxième
agent, la mission a une carte à elle en haut, et chaque agent a une carte dessous. Avec un
coordinateur, la carte du haut est celle de ce nouvel agent.

Trois choses déroutent au début :

- La mission et son premier agent ont le même nom, `links`.
- C'est la même mission du début à la fin : le même objectif, les mêmes branches, les mêmes actions.
- Le premier agent n'est ni arrêté ni relancé. Seule sa carte se déplace.

### Un deuxième agent, dans un deuxième projet

Une mission peut travailler dans plusieurs projets. La documentation de la boutique est un autre
projet, `shop-docs`, et ses liens sont morts aussi. Le lead ajoute un agent à la même mission :

```sh
volee launch worker shop-docs links-docs \
  "Fix the dead links of the documentation." \
  --mission links
```

- Le lead la lance dans sa session. Vous pouvez la taper dans n'importe quel terminal.
- `shop-docs` est le projet : un nom que volee connaît, ou un dossier. `.` est le dossier où vous êtes.
- `links-docs` est le nom du nouvel agent.
- `--mission links` le met dans la mission. Sans cela, une nouvelle mission s'ouvre.

Depuis l'écran, `espace`, `a`, `w` ouvre la fenêtre de lancement. Une de ses lignes s'appelle *under*
(sous) : vous y choisissez la mission que le nouvel agent rejoint. Seule une mission qui a un
coordinateur est dans cette liste. Pour une mission sans coordinateur, utilisez la commande.

![La mission links avec deux agents. En haut, la carte MISSION links, 2 working, qui nomme deux projets : shop, shop-docs. Sous elle, deux cartes : links, qui modifie guide.md, et links-docs, dans shop-docs.](../../../../../public/who/projects.webp)

1. La carte de la mission. Ce n'est plus un agent : elle compte ses agents, `2 working` (2 au
   travail), et ses actions en cours, `2 doing` (2 en cours).
2. Les projets de la mission.
3. Le premier agent. Il n'a pas été arrêté, et il garde sa place dans le projet.
4. Le deuxième agent, dans l'autre projet.

```text
               MISSION links : un objectif
           ┌────────────────┴────────────────┐
     projet shop                      projet shop-docs
     branche mission/links            branche mission/links
     ╭─ links ─────────╮              ╭─ links-docs ────╮
     ╰─────────────────╯              ╰─────────────────╯
     une fusion dans main             une fusion dans main
```

En clair : un objectif, et dans chaque projet une branche `mission/links`, ses agents, et sa propre
fusion.

- Un agent travaille dans un seul projet.
- Chaque projet a sa branche, au nom de la mission.
- Dans un projet, le premier agent travaille dans la copie de la mission, directement sur cette
  branche. Chaque autre agent du même projet reçoit une copie à lui, et apporte son travail dans cette
  branche.
- Vous lisez et fusionnez chaque projet séparément, dans *To review* (à relire, `R`). Avec un
  coordinateur, ils viennent l'un après l'autre, dans l'ordre de la mission. Rien ne les fusionne tous
  d'un coup.
- [Une branche par projet](run-a-mission.md#une-branche-par-projet)

La liste de gauche a toujours une seule ligne : la mission. Aucun agent ne mène encore cette
mission : celui qui l'a demandée en a la charge, ici le lead, ou vous.

### Quand volee propose un coordinateur

Un **coordinateur** est un agent qui mène une mission. Il dit qui touche à quoi, et lit les comptes
rendus des agents de la mission. Il n'écrit pas de code : c'est sa consigne.

Ici le travail commence petit et grandit. Une demande qui nomme plusieurs projets dès le début reçoit
un coordinateur tout de suite : [travailler avec un lead](work-with-a-lead.md) raconte cette journée.

volee en propose un seulement quand il lit un fait. Il lit les tâches et les actions, jamais ce qu'un
agent a dit :

| Le fait | Ce que dit le conseil |
| --- | --- |
| Deux tâches nomment le même fichier ou le même dossier | <em lang="en">the tasks of links and links-fr both name docs/guide.md</em> |
| Une tâche nomme l'action que fait un autre agent | <em lang="en">the task of links-fr names action 1, which links does</em> |
| Ni l'un ni l'autre, et trois agents travaillent dans la mission | <em lang="en">3 agents work in it</em> |

Deux agents dont les tâches n'ont rien en commun ne reçoivent aucun conseil : les deux ci-dessus
n'en ont reçu aucun.

Le guide en français a les mêmes liens morts. Le lead ajoute un troisième agent, `links-fr`, et sa
tâche nomme `docs/guide.md`, que la première tâche nomme aussi :

![Le haut de l'écran avec trois agents. Sous la ligne du haut, une ligne de conseil qui finit par : both name docs/guide.md, a fresh coordinator, ! answers. Dessous, la carte LEAD lead-shop dit missions 1, workers 3.](../../../../../public/who/two.webp)

1. Une ligne de conseil. `!` l'ouvre.
2. Le lead compte maintenant une mission et trois workers : les agents d'une mission qui en a
   plusieurs.

![La fenêtre du conseil, à propos de links. Seen, ce qui a été vu : 3 agents et pas de coordinateur, les tâches de links et de links-fr nomment toutes deux docs/guide.md. Why, pourquoi : un coordinateur neuf au-dessus d'eux dit qui touche à quoi et lit leurs comptes rendus. Puis les choix : y oui, n pas maintenant, a toujours, esc plus tard.](../../../../../public/who/advice.webp)

1. La mission dont il parle.
2. *Seen* (vu) : le fait.
3. *Why* (pourquoi) : ce qu'un coordinateur apporterait, et ce qu'il coûte. La phrase entière finit
   ainsi : <em lang="en">It adds about a third to what two workers cost, a quarter from three, by what was
   measured on few missions. Nobody is stopped, and one command goes back.</em> Il ajoute environ un tiers
   au coût de deux workers, un quart à partir de trois, d'après peu de missions mesurées. Personne n'est
   arrêté, et une commande revient en arrière.
4. `y` : volee lance un coordinateur au-dessus des agents, tout de suite.
5. `a` : la même chose que `y`, tout de suite, et votre choix est gardé, ici pour cette mission. Dans
   la 0.34.0 il ne fait rien de plus : pour une autre mission, volee demande encore avant de lancer un
   coordinateur.
6. `n` : pas maintenant. Un deuxième *not now* pour la même mission met fin à ce conseil. `esc` : plus
   tard.

**Qui décide ?** Vous, avec `y` : vous seul répondez au conseil. Un lead au-dessus de la mission peut
aussi lui donner un coordinateur, avec `volee mission coordinate links`, et vous aussi. Un agent de la
mission ne le peut pas.

**Vous ne voulez jamais ce conseil ?** Tapez `,` puis `tab`, allez à la ligne *a coordinator when
needed* (un coordinateur quand il le faut), et choisissez *never* (jamais). Ou tapez
`volee practice set never --only coordinator_worth`. [Un coordinateur quand la mission
grandit](good-practice.md#un-coordinateur-quand-la-mission-grandit)

### Avant et après votre accord

Le même endroit de l'arbre, avant et après :

![Avant : la carte MISSION links, 3 working, avec les agents links, links-docs et links-fr sous elle.](../../../../../public/who/before.webp)
![Après : la carte du haut est maintenant MISSION links-coordinator, au travail, avec les trois mêmes agents sous elle, au même endroit.](../../../../../public/who/after.webp)

1. La carte de la mission. Avant, aucun agent n'est derrière elle. Après, c'est la carte du
   coordinateur, un nouvel agent nommé `links-coordinator`.
2. Le premier agent, au même endroit.
3. Le deuxième agent, au même endroit.
4. Le troisième agent, au même endroit.

**La mission change-t-elle de nom ?** Non. Une carte montre le nom de l'agent qui est derrière elle,
et la liste de gauche aussi : `links-coordinator`. La mission s'appelle toujours `links`, et les
commandes prennent ce nom.

**Ce qui reste.** Les trois agents, dans les mêmes sessions : personne n'est arrêté ni relancé. Leurs
commits, leurs copies, les branches `mission/links` et les actions.

**Ce qui change.** Une session de plus utilise votre quota, la quantité de travail que permet votre
abonnement. Les agents rendent maintenant compte au coordinateur. Chacun l'apprend une fois, à sa
prochaine étape, et personne n'est réveillé. Le Journal (`J`) en garde une ligne.

`+` sur la carte du coordinateur montre la même mission :

![La mission links vue de plus près, après votre accord. Deux lignes pour ses branches : mission/links pour shop vers main, et mission/links pour shop-docs vers main, toutes deux pas encore publiées. Puis ses trois actions, chacune avec un agent dessus.](../../../../../public/who/branches.webp)

1. La branche de la mission dans `shop`.
2. La branche de la mission dans `shop-docs`.

**Pour revenir en arrière :**

```sh
volee mission coordinate links --back
```

La mission est de nouveau sous celui qui l'a demandée. Le coordinateur apprend qu'il ne coordonne plus
rien. Sa session reste jusqu'à ce que vous y mettiez fin.

**Quand cela n'en vaut pas la peine.** Avec un seul agent, jamais : volee ne le propose pas. Avec deux
agents dont les tâches ne se croisent pas, vous pouvez vous en passer. Un coordinateur ajoute environ un
tiers au coût de deux agents, et environ un quart à partir de trois. [Ces
chiffres](../project/how-we-measured.md) viennent de peu de missions.

**Vous savez dès le début que l'objectif est gros ?** Dites-le à votre lead. Ou `espace`, `a`, `m`
ouvre une mission avec son coordinateur : vous y cochez ses projets. [Mener une
mission](run-a-mission.md)

## Un lead, plusieurs missions

Un coordinateur s'occupe d'une mission. Un lead s'occupe de tout ce que vous demandez, pendant des
jours. Ici le lead a ouvert deux autres missions, et vous en avez ouvert une vous-même :

![L'arbre avec un lead et trois missions sous lui. En haut, une carte au cadre double, LEAD lead-shop : missions 3, workers 3. Sous elle, à gauche, les missions search et refunds, un agent chacune. À droite, la mission de links-coordinator et ses trois agents. Plus bas à gauche, sous les mots Without a lead, la mission stock, puis sous On their own, une carte au cadre en tirets, try-cache.](../../../../../public/who/tree.webp)

1. Le lead. `missions 3  workers 3` : trois missions sous lui, et les trois agents de celle qui en a
   plusieurs.
2. Une mission avec un seul agent.
3. Une autre.
4. La mission qui a un coordinateur et trois agents, dans deux projets.
5. *Without a lead* (sans lead) : une mission que vous avez ouverte vous-même. Elle reste à vous.
6. *On their own* (seules) : une session que vous avez lancée dans un terminal, sans rôle. Son cadre est
   en tirets.

En haut, `all 9` compte toutes les cartes de l'arbre.

### La liste de gauche

![La liste de gauche. Sous LEADS, une ligne : lead-shop. Sous MISSIONS, quatre lignes : links-coordinator, refunds, search et stock. Sous ON THEIR OWN, une ligne : try-cache. Dessous, le panneau de l'agent sélectionné, lead-shop.](../../../../../public/who/rail.webp)

1. *LEADS* : une ligne par lead.
2. *MISSIONS* : une ligne par mission.
3. *ON THEIR OWN* (seules) : les sessions sans rôle.
4. Le panneau de l'agent sélectionné. *where a terminal* (où : un terminal) : sa session tourne dans
   un terminal, pas en arrière-plan.

La liste de gauche montre les leads, les missions et les sessions seules. Les agents d'une mission se
voient dans l'arbre, sous sa carte.

### Avec un deuxième lead

L'arbre montre un lead à la fois, et une rangée d'onglets les nomme :

![Le haut de l'arbre avec deux leads. Une rangée de trois onglets : 1 lead-shop, où un agent attend, search, 2 lead-docs, au repos, 3 on their own, deux au travail.](../../../../../public/who/tabs.webp)

`]` et `[` vont d'un onglet au suivant, un chiffre ouvre cet onglet, et `v` liste tout le monde.

## Lancé : ce qu'un agent a démarré lui-même

Un agent démarre des choses dans sa propre session : une commande qui tourne en arrière-plan, comme les
tests ou un serveur, ou un **sous-agent**, un assistant que Claude Code fait tourner pour lui. volee les
appelle toutes *launched* (**lancé**), et les montre sous la carte de leur agent.

![La carte MISSION search, au travail, avec la marque ▷4 sur son cadre. Sous la carte, une ligne : npm test, échoué.](../../../../../public/who/launched.webp)

1. `▷4` : quatre choses lancées tournent, qui n'ont pas de ligne sous la carte.
2. `✗` : une commande qui a échoué. Elle reste là jusqu'à ce que l'agent lance autre chose ou finisse son
   tour.

**Ce n'est pas un worker.**

| Comparer | Un worker | Une chose lancée |
| --- | --- | --- |
| Ce que c'est | Une session de Claude Code | Une commande, un sous-agent ou un programme, dans la session d'un agent |
| Lancé par | Vous, un lead ou un coordinateur, en passant par volee | Son agent |
| Il a | Une carte, une copie du projet, une branche, une action | Une ligne sous la carte de son agent |
| Vous pouvez | L'ouvrir, lui écrire, lire son travail | Lire ce qu'elle écrit |

volee n'en lance aucune et n'en arrête aucune. Il les montre.

`O` (`maj` et `o`) les ouvre pour l'agent sélectionné :

![Le coin en haut à gauche de la fenêtre launched by search. Une liste de cinq : npm test, échoué, puis trois commandes qui tournent, puis Explore, un sous-agent. Dessous, la commande npm test en entier, et son état : échoué.](../../../../../public/who/launched-window.webp)

1. Ce qui a échoué vient d'abord.
2. Puis ce qui tourne.
3. Un sous-agent n'écrit pas de sortie : il a une tâche.
4. La commande entière de celle que vous avez choisie, et où elle en est. Dessous vient ce que la
   commande écrit. Ici, <em lang="en">Nothing said where it writes</em> : Claude Code n'a pas dit où
   cette commande écrit, donc volee ne peut pas le montrer.

**Quand regarder.** Quand une carte dit *failed* (échoué). Ou quand un agent est *working* (au travail)
depuis longtemps : la fenêtre dit quand chaque commande a écrit pour la dernière fois. [Ce qu'il a
lancé](give-work.md#voir-ce-quil-fait-tourner)

## Une carte, signe par signe

![La carte MISSION search, avec un cadre rouge. Sur son cadre : le signe d'une mission et son nom, puis ▷3, puis un signe rouge et le mot permission. Dedans : npm publish, puis +2 −0 ↑2. Sous la carte, une ligne : Explore, depuis moins d'une minute.](../../../../../public/who/card.webp)

1. Le signe du rôle, et le nom. `▣` est une mission, `◆` est un lead.
2. `▷3` : trois choses lancées tournent, qui n'ont pas de ligne.
3. L'état. `◉` en rouge : il vous attend. Ici il demande une autorisation.
4. Ce qu'il demande : la commande attend votre réponse, elle n'a pas tourné.
5. Ses changements : lignes ajoutées, lignes retirées, et `↑2`, deux commits que `main` n'a pas.
6. Un sous-agent qu'il a lancé.

Les états :

| Signe | L'agent |
| --- | --- |
| `◉` rouge | Vous attend : une autorisation, une question |
| Un signe qui tourne | Travaille |
| `✓` vert | A fini : il y a quelque chose à lire |
| `○` | Est au repos : il est là, sans rien à faire |
| `✗` rouge | A échoué |
| `◐` jaune | Aimerait votre avis, et continue |

Les signes de ce qu'il a lancé : `◇` un sous-agent, `▷` une commande. Pendant qu'elle tourne, le signe
clignote entre creux et plein, `◇` `◆` ou `▷` `▶` : les deux sont la même chose. `✗` : elle a échoué.
Le `◆` devant *LEAD* est un autre signe, celui du lead.

Les cadres :

| Cadre | Qui |
| --- | --- |
| Double | Un lead |
| Simple, aux coins carrés | Une mission |
| Fin, aux coins arrondis | Un worker |
| En tirets | Une session seule |

Dans le panneau, la ligne *role* d'un agent d'une mission dit *agent* tant qu'il n'a modifié aucun
fichier, puis *worker* : c'est le même agent. [Tous les signes](../reference/signs.md)

## Je veux...

| Je veux | Utiliser | Dites-le à votre lead, ou la touche |
| --- | --- | --- |
| Faire une chose, et être là | Un agent, dans votre terminal | Aucune : volee le trouve |
| Confier une tâche | Un agent et sa mission | « Fais réparer les liens », ou `espace` `a` `w` |
| Ajouter une étape à cette tâche | Une action de plus | « Ajoute ceci à links », ou `+` sur la carte, puis `a` |
| Faire une deuxième chose en même temps, dans la même mission | Un deuxième agent | « Mets un deuxième agent dessus », ou `volee launch worker` avec `--mission` |
| Travailler dans un deuxième projet pour le même objectif | Un agent de plus, dans ce projet | « La documentation aussi », ou `volee launch worker` avec `--mission` |
| Que quelqu'un dise qui touche à quoi | Un coordinateur | `!` puis `y`, quand volee le propose. Ou « Donne un coordinateur à links » |
| Lancer un gros objectif, dans un projet ou plusieurs | Une mission avec son coordinateur | « C'est un gros objectif, dans les deux projets », ou `espace` `a` `m` |
| Ne plus dire à chaque agent quoi faire ensuite | Un lead | `espace` `a` `l` |
| Donner un rôle à une session que j'ai déjà | Un lien : `L` ouvre la fenêtre *link* (lien), qui met une session sous un lead ou dans une mission, ou l'en sort | `L` |
| Voir ce qu'un agent a lancé | La fenêtre de ce qu'il a lancé | `O` |
| Répondre à l'agent qui attend | Messages | `M` |
| Lire ce qui est fini | To review (à relire) | `R` |

## Les mots

- **Agent** : une session de Claude Code que volee montre. Un lead, un coordinateur et un worker sont
  des agents.
- **Worker** : un agent qui fait une tâche dans un projet.
- **Coordinateur** : un agent qui mène une mission, au-dessus de ses workers.
- **Lead** : un agent qui parle avec vous et suit tout, au-dessus des missions qu'il ouvre.
- **Seuls** (*On their own*) : les agents que vous avez lancés dans un terminal, sans rôle.
- **Mission** : un objectif, une branche dans chaque projet qu'elle touche, et une liste d'actions. Tout
  travail que vous confiez en est une.
- **Action** : une chose demandée dans une mission.
- **Branche** : la ligne de travail d'une mission dans un projet, `mission/` et son nom. Les agents de la
  mission y apportent leurs commits.
- **Carte** : le cadre d'un agent à l'écran.
- **Arbre** : les cartes, chacune sous celle qui est au-dessus d'elle.
- **Liste de gauche** : la liste des leads, des missions et des sessions seules.
- **Sous-agent** : un assistant que Claude Code fait tourner dans la session d'un agent.
- **Lancé** (*launched*) : ce qu'un agent a démarré lui-même : des commandes, des sous-agents, des
  programmes.

## Pour aller plus loin

- [Qui fait quoi](who-does-what.md) : ce qui est une IA, ce qui est volee, et ce que vous seul faites.
- [Travailler avec un lead](work-with-a-lead.md) : une journée avec un lead, et ce qu'il peut faire à
  votre place.
- [Lire un travail et le fusionner](read-and-merge.md), puis [clore la mission](tidy-up.md#clore-une-mission).
- [Ce que volee ne peut pas empêcher](../start/security.md#ce-que-volee-ne-peut-pas-empêcher).

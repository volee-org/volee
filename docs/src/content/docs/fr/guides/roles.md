---
title: Les rôles
description: Un seul agent suffit souvent. Ce qu'un worker, un lead ou un coordinateur peut vous apporter, et quand.
---

volee montre tous vos agents de code sur un seul écran et peut en lancer pour vous. Un agent n'a pas
besoin de rôle : vous l'ouvrez, vous lui parlez, il travaille. Les rôles servent quand une seule
conversation ne suffit plus. Ce sont des possibilités, pas des étapes à franchir : [votre façon de
travailler](your-way.md) passe d'abord.

Si l'une de ces situations est la vôtre, voici ce qui peut vous aider :

| Votre situation | Ce qui peut vous aider |
| --- | --- |
| Une seule tâche, que vous suivez vous-même | [Un agent](#une-seule-tâche--parlez-à-un-agent), sans rôle |
| Plusieurs tâches sans rapport entre elles | [Un worker pour chacune](#un-travail-que-vous-confiez--un-worker) |
| Un long travail, étape par étape | [Un seul worker](#un-travail-que-vous-confiez--un-worker) |
| Vous passez votre temps à dire à vos agents quoi faire ensuite | [Un lead](#vous-ne-voulez-plus-tout-suivre--un-lead) |
| Plusieurs objectifs, sur plusieurs jours | [Un lead](#vous-ne-voulez-plus-tout-suivre--un-lead) |
| Un gros objectif, dont les parties peuvent avancer en même temps | [Un coordinateur](#un-gros-objectif--un-coordinateur) |

<!-- PICTURE: roles, the only drawing of the page: the same as on the English page, in French. -->

Vous pouvez prendre un rôle plus tard, ou jamais. Dans tous les cas, vous pouvez ouvrir
n'importe quel agent et lui parler. Si vous l'avez lancé vous-même dans un terminal ordinaire, il faut
d'abord [une étape](../reference/agents.md#larrière-plan).

Quatre choses à savoir avant de choisir :

- **Chaque agent utilise votre quota**, la quantité de travail que permet votre abonnement. Plusieurs
  agents au travail l'épuisent plus vite qu'un seul.
- **Fusionner**, c'est faire entrer un travail fini dans la branche principale de votre projet. Tant
  que vous n'avez pas fusionné, cette branche ne change pas.
- **« volee le lui refuse »** veut dire que l'agent a beau le demander, volee ne le fait pas. Si
  l'un de vos réglages peut le permettre, cette page le dit.
- **« C'est sa consigne »** veut dire que l'agent a lu cette instruction. volee ne vérifie pas qu'il la
  suit.

Les touches de cette page se tapent dans volee, l'une après l'autre. Celles qui lancent un agent ouvrent
une fenêtre : écrivez votre phrase sur la ligne `what` (quoi), puis tapez `↵`.

## Une seule tâche : parlez à un agent

**Utile quand** vous avez une seule chose à faire et que vous voulez suivre le travail de près.

**Pour le lancer.** Ouvrez votre agent dans un terminal, comme d'habitude. volee le trouve.

**Ce qu'il fait.** Ce que vous lui demandez, dans votre projet, sous vos yeux. Il n'a pas de copie du
projet : il travaille dans le dossier où vous l'avez ouvert, comme vous.

**Ce que vous lui écrivez.** La même chose qu'aujourd'hui :

> Pourquoi la page des commandes est-elle lente ? Regarde les requêtes du panier.

**Ce que vous voyez.** Son nom dans volee, sous *ON THEIR OWN* (seuls). Il devient rouge, avec `◉`,
quand il vous attend.

## Un travail que vous confiez : un worker

Trois agents dans le même dossier écrasent les fichiers les uns des autres. Un **worker** a sa propre
copie du projet. Trois workers peuvent donc travailler en même temps, et votre dossier reste libre.

**Utile quand** la tâche tient en quelques phrases. Des tâches indépendantes peuvent avoir
chacune leur worker. Pour un long travail, un seul worker enchaîne les étapes. Un worker ne
travaille que dans un projet.

**Pour le lancer.** `espace`, `a`, `w`, une fois par worker. [Confier un travail à un
agent](give-work.md)

**Ce qu'il fait.** Il écrit le code dans sa copie, lance les tests, fait ses commits et finit par un
court compte rendu.

**Faut-il lancer chaque étape ?** Non, pas celles que vous avez demandées. Écrivez-les toutes dans votre
première demande, ou ajoutez-en une plus tard : le worker les prend une par une. En revanche, une étape
qu'il *propose* attend votre choix.

**Ce qu'il ne fait pas.** Il ne peut pas fusionner : volee le lui refuse. C'est vous qui lisez son
travail et qui le fusionnez. Il ne pousse rien non plus vers le dépôt distant (`git push`) : c'est sa
consigne.

**Ce que vous lui écrivez.** Ce qu'il faut faire, et ce que vous voulez voir à la fin :

> Le total de la commande oublie les lignes remboursées. Corrige-le, avec un test qui le montre. Puis
> fais pareil pour la facture.

**Ce que vous voyez.** Son nom, sous *MISSIONS* dans la liste de gauche : dans volee, tout travail que vous
confiez est une **mission**, même avec un seul agent. Sa carte dit `✓ finished` (fini) quand il y a un travail à
lire.

## Vous ne voulez plus tout suivre : un lead

Avec cinq workers, vous risquez de passer la journée à les lancer, à lire leur travail et à leur dire quoi faire
ensuite. Un **lead** s'en charge pour vous. Vous pouvez ne parler qu'à lui.

**Utile quand** vous avez plusieurs objectifs à la fois, et pour plusieurs jours. Pour trois petites
tâches à faire aujourd'hui, trois workers suffisent. Un seul lead suffit pour tous vos projets.

**Ce n'est pas la solution quand** vous suivez un seul agent d'étape en étape : prenez [un
worker](#un-travail-que-vous-confiez--un-worker) et écrivez-lui toutes les étapes d'un coup. Ni quand vos agents
s'interrompent pour demander des autorisations : un lead ne peut pas les donner. Choisissez plutôt [ce que vos
agents peuvent faire sans demander](../reference/agents.md#les-modes-dautorisation).

**Pour le lancer.** `espace`, `a`, `l`. [Travailler avec un lead](work-with-a-lead.md)

**Vos agents travaillent déjà ?** Sélectionnez-en un, tapez `L` (`maj` et `l`), choisissez sa place
sous le lead, puis `↵`. Il continue son travail là où il est.

**Ce qu'il fait.** Il lance les workers et vous tient au courant. volee le prévient quand l'un d'eux a
fini, et le réveille s'il est au repos. Pour un gros objectif, il lance de lui-même un coordinateur.

**Ce qu'il ne fait pas.** volee lui refuse de donner une **autorisation**, la réponse à un agent qui demande
à lancer une commande : c'est vous qui répondez. volee lui refuse aussi de répondre à une question à votre
place, sauf si vous [l'avez permis](work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous), et de
fusionner quand les derniers tests ont échoué. Cette dernière limite ne vaut que pour le lead : vous, vous pouvez
quand même fusionner. Il n'écrit pas de code : c'est sa consigne.

Une autre consigne lui dit de ne fusionner et de ne clore une mission que si vous le demandez, mais
**volee ne vérifie pas que vous l'avez demandé**.

**Ce que vous lui écrivez.** Tout ce que vous avez en tête, dans l'ordre où ça vient :

> Cette semaine : les clients peuvent demander un remboursement, la recherche répond plus vite, et le
> site passe à la nouvelle version de ses paquets. Commence par les remboursements. Dis-moi chaque fois
> qu'il y a quelque chose à lire.

Le mercredi, vous ajoutez un objectif dans la même conversation. Le lead connaît déjà les autres.

**Ce que vous voyez.** Au milieu de l'écran, le lead en haut, et sous lui une branche par mission, avec une carte
par agent. Vous lui parlez dans sa conversation, et c'est là qu'il vous rend compte.

Un lead qui vous parle pendant des jours porte une longue conversation, qui coûte plus cher à chaque tour. volee
peut lui en donner [une neuve](good-practice.md#un-lead-devenu-lourd), si vous le choisissez.

**Avec un deuxième lead**, l'arbre montre un lead à la fois. Une rangée d'onglets les nomme : `]` et `[` passent
de l'un à l'autre, et `v` donne la liste de tous les agents.

## Un gros objectif : un coordinateur

Certains objectifs sont trop gros pour un seul agent. « Les clients peuvent demander un remboursement »
demande une page dans le site et une route dans l'API. Une fois l'adresse de la route et sa réponse
fixées, deux agents peuvent écrire les deux côtés en même temps. Il faut quelqu'un pour fixer ces deux
points et mener le tout à terme.

C'est le **coordinateur** : l'agent responsable d'une mission.

**Utile quand** vous avez *un seul* objectif, dont les parties peuvent avancer ensemble, dans un
projet ou dans plusieurs. **Dans un seul projet, un worker peut suffire** : il fait la page, puis la
route. Un coordinateur est utile quand deux agents côte à côte feraient gagner du temps, ou quand l'objectif
touche plusieurs projets, car un worker ne travaille que dans un seul.

**Pour le lancer.** `espace`, `a`, `m`, puis cochez les projets. Si vous avez un lead, vous pouvez aussi le
lui demander. [Mener une mission](run-a-mission.md)

**Ce qu'il fait.** Il découpe l'objectif, lance un worker par partie, vérifie ce qu'ils livrent et
tranche quand deux d'entre eux veulent modifier le même fichier. Chaque worker livre son travail dans la
branche de la mission : il n'y a donc qu'un seul changement par projet.

**Ce qu'il ne fait pas.** Il ne peut ni fusionner ni clore sa mission : volee le lui refuse. C'est vous
qui le faites, ou votre lead quand vous le lui demandez. Comme un lead, il n'écrit pas de code : c'est
sa consigne.

**Ce que vous lui écrivez.** L'objectif, sans le découper :

> Les clients peuvent demander un remboursement depuis la page de commande. Cela touche le site et
> l'API. Fixe la route d'abord, puis fais avancer les deux côtés en même temps.

**Ce que vous voyez.** La mission, et ses workers en dessous. À la fin, un seul changement
à lire par projet, quel que soit le nombre de workers.

**Elle a commencé avec un seul worker, et elle a grandi ?** Inutile de recommencer : volee peut placer [un
coordinateur au-dessus des agents déjà là](good-practice.md#un-coordinateur-quand-la-mission-grandit).

![Dans l'arbre, la sélection part d'un worker en rouge, qui attend une autorisation. Elle monte au coordinateur de sa mission, puis au lead, et redescend jusqu'au worker.](../../../../../public/films/tree.webp)
*Suivez la sélection : un worker, son coordinateur, puis le lead au-dessus d'eux.*

## À la fin d'une mission

Les trois étapes sont les mêmes, quel que soit l'agent qui a fait le travail :

1. **Lire.** `R` (`maj` et `r`) ouvre To review (à relire) : chaque travail fini y tient sur une ligne.
2. **Fusionner.** Dans le travail ouvert, `m`, puis `y`. [Lire un travail et le
   fusionner](read-and-merge.md)
3. **Clore.** Sélectionnez la mission, puis `espace`, `a`, `c`. Ses agents au repos sont arrêtés, et les
   copies dont le travail est fusionné sont supprimées. La mission quitte l'écran, et `H` garde sa ligne.
   [Ranger](tidy-up.md#clore-une-mission)

Si vous avez un lead, demandez-lui les deux dernières : « fusionne les remboursements, puis clos la
mission ». Le lead lui-même reste là pour vos objectifs suivants. Pour y mettre fin, sélectionnez-le,
puis tapez `espace`, `a`, `k`, et `y`.

## Lead ou coordinateur ?

Les deux distribuent le travail. La différence tient à leur périmètre :

| Point comparé | Lead | Coordinateur |
| --- | --- | --- |
| S'occupe de | Tout ce que vous demandez, pendant des jours | Un seul objectif |
| Prend fin | Quand vous y mettez fin | Avec sa mission |
| Combien | Un seul suffit | Un par gros objectif |
| Rend compte à | Vous | Le lead qui l'a lancé, ou vous |

## Aller plus loin

- [Ce qu'un lead peut faire à votre place](work-with-a-lead.md#ce-quun-lead-peut-faire-à-votre-place), comparé
  à ce que vous et les autres agents pouvez faire.
- [Donner un rôle à une session que vous avez déjà](work-with-a-lead.md#mettre-vos-propres-sessions-sous-ses-ordres).
- [Changer la façon de travailler de vos agents](make-it-yours.md#changer-la-façon-de-travailler-de-vos-agents) : leur
  modèle, vos habitudes et ce que volee leur dit.
- [Ce que volee ne peut pas empêcher](../start/security.md#ce-que-volee-ne-peut-pas-empêcher).

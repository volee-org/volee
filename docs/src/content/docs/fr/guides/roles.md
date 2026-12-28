---
title: Les rôles
description: Quand un seul agent suffit, et quand prendre un worker, un lead, ou une mission avec un coordinateur.
---

volee montre tous vos agents de code sur un seul écran, et peut en lancer pour vous. Un agent n'a pas
besoin de rôle : vous l'ouvrez, vous lui parlez, il travaille. Les rôles aident quand il y a plus de
travail qu'une seule conversation ne peut en porter.

Trouvez votre situation :

| Votre situation | Ce qu'il faut prendre |
| --- | --- |
| Une chose à faire, et vous la suivez vous-même | [Un agent](#une-seule-tâche--parlez-à-un-agent), sans rôle |
| Plusieurs choses à faire, sans rapport entre elles | [Un worker pour chacune](#un-travail-que-vous-confiez--un-worker) |
| Un long travail, une étape après l'autre | [Un seul worker](#un-travail-que-vous-confiez--un-worker) |
| Plusieurs buts, sur plusieurs jours, que vous ne voulez plus suivre un par un | [Un lead](#vous-ne-voulez-plus-tout-suivre--un-lead) |
| Un seul but, dont les parties peuvent avancer en même temps | [Un coordinateur](#un-seul-grand-but--un-coordinateur) |

<!-- PICTURE: roles, the only drawing of the page: the same as on the English page, in French. -->

Vous pouvez commencer sans rien, et prendre un rôle plus tard. Quel que soit le rôle, vous pouvez
ouvrir n'importe quel agent et lui parler.

Quatre choses à savoir avant de choisir :

- **Chaque agent utilise votre quota**, la quantité de travail que permet votre abonnement. Plusieurs
  agents au travail l'épuisent plus vite qu'un seul.
- **Fusionner**, c'est faire entrer un travail fini dans la branche principale de votre projet. Avant
  cela, cette branche n'a pas changé.
- **« volee refuse »** veut dire que volee ne le fait pas pour cet agent, quoi qu'il demande.
- **« Il a pour consigne de »** annonce une instruction que l'agent lit. volee ne vérifie pas qu'il la
  suit.

Les touches de cette page se tapent dans volee, l'une après l'autre. Une fenêtre s'ouvre : écrivez
votre phrase sur la ligne `what` (quoi), puis tapez `↵`.

## Une seule tâche : parlez à un agent

**Prenez-le quand** vous avez une chose à faire et que vous voulez être là pendant qu'elle se fait.

**Pour le lancer.** Ouvrez votre agent dans un terminal, comme d'habitude. volee le trouve.

**Ce qu'il fait.** Ce que vous lui demandez, dans votre projet, sous vos yeux. Il n'a pas de copie du
projet : il travaille dans le dossier où vous l'avez ouvert, comme vous.

**Ce que vous lui écrivez.** Ce que vous écririez aujourd'hui :

> Pourquoi la page des commandes est-elle lente ? Regarde les requêtes du panier.

**Ce que vous voyez.** Son nom dans volee, sous *ON THEIR OWN* (seuls). Il devient rouge, avec `◉`,
quand il vous attend.

## Un travail que vous confiez : un worker

Trois agents dans le même dossier écrasent les fichiers les uns des autres. Un **worker** a une copie
du projet pour lui seul : trois workers peuvent donc travailler en même temps, et votre propre dossier
reste libre.

**Prenez-le quand** vous pouvez dire la tâche en quelques phrases. Pour plusieurs tâches qui ne
s'attendent pas l'une l'autre, prenez un worker pour chacune. Pour un long travail, prenez un seul
worker, qui fait les étapes à la suite. Un worker ne travaille que dans un projet.

**Pour le lancer.** `espace`, `a`, `w`, une fois par worker. [Confier un travail à un
agent](../../guides/give-work.md)

**Ce qu'il fait.** Il écrit le code dans sa copie, lance les tests, fait ses commits, et s'arrête avec
un court compte rendu.

**Faut-il lancer chaque étape ?** Pas celles que vous avez demandées. Écrivez-les toutes dans votre
première phrase, ou ajoutez-en une plus tard : le worker les prend une par une. Une étape que le
worker *propose*, elle, attend votre choix.

**Ce qu'il ne fait pas.** volee refuse de fusionner pour lui : vous lisez son travail, et c'est vous
qui le fusionnez. Il a pour consigne de ne rien pousser.

**Ce que vous lui écrivez.** Ce qu'il faut faire, et ce que vous voulez voir à la fin :

> Le total de la commande oublie les lignes remboursées. Corrige-le, avec un test qui le montre. Puis
> fais pareil pour la facture.

**Ce que vous voyez.** Son nom sous *MISSIONS* : dans volee, tout travail que vous confiez est une
**mission**, même avec un seul agent. Un `✓` vert dit qu'il y a quelque chose à lire.

## Vous ne voulez plus tout suivre : un lead

Avec cinq workers, vous passez la journée à les lancer, à les lire, et à dire à chacun la suite. Un
**lead** le fait pour vous. Vous lui parlez, et à lui seul si vous voulez.

**Prenez-le quand** vous avez plusieurs buts à la fois, et qu'ils durent des jours. Pour trois petites
tâches à faire aujourd'hui, trois workers suffisent. Un seul lead suffit pour tous vos projets.

**Pour le lancer.** `espace`, `a`, `l`. [Travailler avec un lead](../../guides/work-with-a-lead.md)

**Vos agents travaillent déjà ?** Sélectionnez-en un, tapez `L` (`maj` et `l`), choisissez sa place
sous le lead, puis `↵`. Il continue là où il est.

**Ce qu'il fait.** Il lance les workers, et vous dit où en sont les choses. volee le prévient quand
l'un d'eux s'arrête, et le réveille s'il est au repos. Pour un grand but, il lance de lui-même un
coordinateur.

**Ce qu'il ne fait pas.** volee refuse qu'il donne une **autorisation**, c'est-à-dire la réponse à un
agent qui demande à lancer une commande : c'est vous qui répondez. volee refuse aussi qu'il réponde à
une question à votre place, sauf si vous
[l'avez permis](../../guides/work-with-a-lead.md#let-it-answer-questions-for-you), et de fusionner pour lui quand
les derniers tests ont échoué. Il a pour consigne de ne pas écrire de code, et de ne fusionner ou clore
que si vous le demandez.

**Ce que vous lui écrivez.** Tout ce que vous voulez, comme cela vient :

> Cette semaine : les clients peuvent demander un remboursement, la recherche répond plus vite, et le
> site passe à la nouvelle version de ses paquets. Commence par les remboursements. Dis-moi chaque fois
> qu'il y a quelque chose à lire.

Le mercredi, vous ajoutez un but dans la même conversation. Le lead connaît les autres.

**Ce que vous voyez.** Au milieu de l'écran, le lead en haut, et sous lui tous les agents qu'il a
lancés. Vous demandez, et il rend compte, dans sa conversation.

## Un seul grand but : un coordinateur

Certains buts sont trop grands pour un agent. « Les clients peuvent demander un remboursement » demande
une page dans le site et une route dans l'API. Une fois que les deux côtés sont d'accord sur l'adresse
de la route et sur ce qu'elle répond, deux agents peuvent les écrire en même temps. Il faut quelqu'un
pour fixer cela, et pour aller jusqu'au bout.

C'est le **coordinateur** : l'agent responsable d'une mission.

**Prenez-le quand** c'est *un seul* but, et que ses parties peuvent avancer ensemble, dans un projet ou
dans plusieurs. Si chaque partie doit attendre la précédente, prenez un seul worker.

**Pour le lancer.** `espace`, `a`, `m`, puis cochez les projets. Si vous avez un lead, dites-le-lui
plutôt. [Mener une mission](../../guides/run-a-mission.md)

**Ce qu'il fait.** Il découpe le but, lance un worker pour chaque partie, vérifie ce qu'ils livrent, et
tranche quand deux d'entre eux veulent le même fichier. Les workers réunissent leur travail en un seul
changement par projet.

**Ce qu'il ne fait pas.** volee refuse de fusionner pour lui, et de clore sa mission pour lui. C'est
vous qui faites les deux, ou votre lead quand vous le lui demandez. Comme un lead, il a pour consigne
de ne pas écrire de code.

**Ce que vous lui écrivez.** Le but, pas les parties :

> Les clients peuvent demander un remboursement depuis la page de commande. Cela touche le site et
> l'API. Mettez-vous d'accord sur la route d'abord, puis faites les deux côtés en même temps.

**Ce que vous voyez.** La mission, et ses workers côte à côte en dessous. À la fin, un seul changement
à lire par projet, quel que soit le nombre de workers.

## À la fin d'une mission

C'est pareil avec un worker, un lead ou un coordinateur :

1. **Lire.** `M` (`maj` et `m`) ouvre Messages : les travaux finis sont sous **TO READ** (à lire).
2. **Fusionner.** Dans le travail ouvert, `m`, puis `y`. [Lire son travail et le
   fusionner](../../guides/read-and-merge.md)
3. **Clore.** Sélectionnez la mission, puis `espace`, `a`, `c`. Clore arrête ses agents, et range les
   copies dont le travail est fusionné. [Ranger](../../guides/tidy-up.md#close-a-mission)

Avec un lead, vous pouvez lui demander les deux dernières étapes : « fusionne les remboursements, puis
clos la mission ».

## Lead ou coordinateur ?

Les deux distribuent le travail. La différence, c'est ce dont ils s'occupent :

| Comparer | Lead | Coordinateur |
| --- | --- | --- |
| S'occupe de | Tout ce que vous demandez, pendant des jours | Un seul but |
| Se termine | Quand vous y mettez fin | Avec sa mission |
| Combien | Un seul suffit | Un par grand but |
| Rend compte à | Vous | Le lead qui l'a lancé, ou vous |

## Aller plus loin

- [Ce qu'un lead peut faire à votre place](../../guides/work-with-a-lead.md#what-a-lead-may-do-in-your-place), à
  côté de ce que vous et les autres pouvez faire.
- [Donner un rôle à une session que vous avez déjà](../../guides/work-with-a-lead.md#put-your-own-sessions-under-it).
- [Changer la façon de travailler de vos agents](../../guides/make-it-yours.md#change-how-your-agents-work) : leur
  modèle, vos habitudes, et ce que volee leur dit.
- [Ce que volee ne peut pas empêcher](../start/security.md#ce-que-volee-ne-peut-pas-empêcher).

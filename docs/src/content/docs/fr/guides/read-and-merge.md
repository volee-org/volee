---
title: Lire son travail et le fusionner
description: Lire ce qu'un agent a fait, le lui renvoyer s'il le faut, et le fusionner.
---

## Ouvrir un travail fini

La ligne du haut dit `1 to read` (1 à lire). Deux façons d'y entrer :

- Dans Messages (`M`, c'est-à-dire `maj` et `m`), il est sous **TO READ**. *Merge it* (le fusionner) ouvre
  d'abord le travail : rien n'est encore fusionné.
- Dans l'arbre, sélectionnez l'agent marqué d'un `✓` vert et tapez `o`. S'il mène une mission tout seul,
  son résultat vient d'abord, avec [ce qui pourrait venir
  ensuite](give-work.md#donner-létape-suivante) : `m` ouvre alors le travail.

Un travail compte comme fini quand l'agent a fait son commit et s'est arrêté. Il reste là jusqu'à ce que
vous le fusionniez ou le rangiez, même une fois l'agent parti.

<!-- PICTURE: a finished work, whole: summary, risk, review, left open, files.
     Recorded screen: act__tests__work_100x30, or the work of docs-fix in the demo. -->

## Le lire en une minute

Dans cet ordre :

1. **Left open** (ce qui reste ouvert). Ce que l'agent dit ne pas avoir fait, et ce que volee a remarqué :
   des tests qui ont échoué ou que personne n'a lancés, des changements sans commit.
2. **Risk** (le risque), avec ses raisons.
3. **Files** (les fichiers), puis `d` pour les changements eux-mêmes. `q` les ferme.
4. **Summary** (le résumé) : les mots de l'agent. Les changements, eux, viennent de git.

`e` ouvre un fichier dans votre éditeur, `↵` la conversation de l'agent : vous pouvez lui parler de ce que
vous lisez.

**Le risque suit des règles simples**, pas une IA : une migration de base de données, ou un chemin que
vous avez déclaré sensible, est élevé ; une dépendance, un grand changement, ou cinquante lignes sans test,
est au moins moyen. *Low* (faible) veut dire qu'aucune règle ne s'est appliquée, pas que le changement est
juste. Vous le jugez plus élevé ? `R` le change.

## Demander à une IA de le lire aussi

`r` le demande. Une deuxième IA lit le changement, et ce qu'elle trouve est listé sous **AI review**, au
même endroit. C'est un avis : il ne bloque rien, et il peut laisser passer quelque chose.

Cette relecture envoie le changement à Anthropic et utilise votre quota Claude. Elle peut aussi se faire
d'elle-même sur chaque travail fini : [le réglage *automatic
review*](../start/security.md#ce-qui-sort-de-votre-machine) (relecture automatique).

## Demander une correction

`f`, écrivez ce qui ne va pas, `↵`. volee n'envoie pas la relecture de l'IA à l'agent : si vous êtes
d'accord avec un de ses points, écrivez-le là. L'agent reprend votre texte dans la même conversation, même
s'il s'était arrêté. Son travail revient sous **TO READ** une fois qu'il a refait un commit.

Si l'écran dit *not delivered* (pas remis), rien n'est parti, et votre texte est là pour être copié.

## Fusionner

`m` montre où va le travail, et le commit exact. `y` fusionne. `esc` ne change rien.

Ce qui se passe ensuite dépend de votre projet :

| Votre projet | Ce que fait `y` | Ce qu'il faut |
| --- | --- | --- |
| **Chez un hébergeur de code** | Fusionne la pull request, si volee sait fusionner chez [cet hébergeur](../reference/code-hosts.md). Aujourd'hui, c'est GitHub ; ailleurs il refuse, et [vous fusionnez là-bas](../reference/code-hosts.md#chez-un-autre-hébergeur) | Une pull request ouverte qui contient ce commit |
| **Sur votre machine seulement** | Fait un commit de fusion dans votre dossier principal | Que ce dossier soit sur la branche de base, et qu'aucun fichier suivi par git n'ait de changement sans commit |

volee ne montre pas l'état des [vérifications de votre hébergeur de code](../reference/code-hosts.md) :
regardez-les là-bas avant de fusionner.

**Pas encore de pull request ?** Alors volee refuse, même si la fenêtre disait juste avant *a merge commit
on this machine* (un commit de fusion sur cette machine). Un agent lancé depuis volee a pour consigne de ne
rien pousser. Tapez `w` et demandez-lui : « pousse ta branche et ouvre une pull request ». Puis de nouveau
`m`.

Aucune branche n'est supprimée, et rien n'est jamais fait de force. Le Journal (`J`) garde la trace.

<!-- PICTURE: the merge window, with the pull request, the commit and "y merge esc cancel".
     Recorded screen: act__tests__merge_100x30. -->

## Quand volee refuse de fusionner

Il dit pourquoi, et n'a rien changé. Les raisons habituelles :

| Ce qui ne va pas | Ce que vous pouvez faire |
| --- | --- |
| La branche a bougé depuis que vous l'avez lue | L'agent a refait un commit : lisez-le, puis `m` |
| Aucune pull request ouverte à son dernier commit | Le dernier commit n'est pas poussé : demandez-le à l'agent |
| Pas de « known GitHub host » (hébergeur GitHub connu) | Votre projet est chez un autre hébergeur de code : [fusionnez-le là-bas](../reference/code-hosts.md#chez-un-autre-hébergeur) |
| Une étape de la mission n'a pas démarré | Lancez-la, ou retirez-la : une mission se fusionne une seule fois, en entier |
| C'est une version | Sa publication la fusionne : `V` [sur la mission](run-a-mission.md#préparer-une-version) |
| Un conflit | Demandez à l'agent d'amener la branche de base dans la sienne, et de le régler |
| Rien ne dit dans quelle branche il va | [Indiquez `base`](../../reference/settings.md) pour ce projet |

Si une fusion a commencé et que volee ne peut pas prouver qu'elle a réussi, il dit *not confirmed* (pas
confirmée), jamais *merged* (fusionnée) : regardez le dépôt, ou la pull request.

<details><summary>Ce que montre <code>d</code></summary>

Rien à installer : c'est le diff de git lui-même, contre la branche de base, dans les couleurs de votre
thème. Deux outils y ajoutent quelque chose si vous les avez :

- Avec [delta](https://github.com/dandavison/delta), le code est en couleurs aussi, et les mots qui ont
  changé ressortent.
- Avec [lazygit](https://github.com/jesseduffield/lazygit), volee demande lequel ouvrir. lazygit ne montre
  que ce qui n'est pas dans un commit ; celui de volee montre tout le changement.

Si vous avez choisi des couleurs pour delta ou pour le diff de git dans vos réglages git, les vôtres sont
gardées.

</details>

<details><summary>Laisser volee fusionner de lui-même</summary>

Désactivé, pour tous les projets. Vous l'activez dans un [fichier de règles](../../reference/rules.md), projet
par projet. Avec les règles d'origine, seul un changement à faible risque est fusionné ; vos propres règles
peuvent en permettre plus, jamais un changement classé à haut risque. volee n'attend pas les vérifications
de votre hébergeur de code, sauf si l'hébergeur lui-même les exige. **Avant de l'activer**, rendez ces
vérifications obligatoires chez [votre hébergeur de
code](../reference/code-hosts.md#état-des-vérifications), pour la branche de base.

</details>

## Ensuite

C'est fusionné ? [Rangez](tidy-up.md) ce qui reste. Il y a encore à faire ? [Confier un travail à un
agent](give-work.md).

---
title: Qui fait quoi
description: Ce que font vos agents, ce que volee fait sans aucune IA, et ce qui attend votre accord.
---

**Votre agent écrit le code. volee le fusionne et supprime les copies.** L'agent est une IA. volee est un programme aux
règles fixes : quand il contrôle, fusionne ou supprime, aucune IA n'intervient. Il lui faut d'abord un oui :

- **Pour fusionner dans votre branche principale**, le vôtre, ou celui d'un lead à qui vous l'avez demandé. Vos règles de fusion
  automatique peuvent aussi le donner, si vous les avez activées.
- **Pour supprimer une copie**, le vôtre ou celui d'un lead. Dans une mission, le coordinateur peut aussi faire partir un
  worker, avec sa copie, quand tout son travail est livré.

Un lead, un coordinateur et un worker sont des agents qui ont un [rôle](roles.md). Une mission est un objectif, confié à un ou plusieurs agents.

<!-- PICTURE: who-does-what -->

## Chaque geste, et qui le fait

| Le geste | Qui le fait | Qui peut le demander |
| --- | --- | --- |
| Écrire le code et en faire des commits | L'agent, dans sa copie du projet | Vous, ou l'agent qui le dirige |
| Pousser la branche, ouvrir une pull request | L'agent. volee ne pousse jamais rien | Vous |
| Fusionner dans votre branche principale | volee, ou votre hébergeur de code quand volee le lui demande | Vous, un lead, ou vos règles de fusion automatique si vous les avez activées |
| Supprimer une copie du projet | volee | Vous, un lead, ou le coordinateur d'une mission |
| Supprimer une branche | volee, sur votre machine seulement | Personne ne le demande à part. Elle disparaît dans trois cas, ci-dessous |

**Une branche disparaît** quand sa mission est close et son travail fusionné, quand son worker est parti après avoir tout livré, ou
quand son agent n'a jamais démarré. [En détail](../reference/promises.md#supprimer-une-branche)

**Un lead et un coordinateur sont des agents, donc des IA.** Ils peuvent demander un geste. C'est volee qui le
fait, avec plus de contrôles que pour vous, et il peut refuser :

- **Un lead** peut faire fusionner le travail des agents sous ses ordres et faire supprimer leurs copies. Sa consigne
  est d'attendre que vous le demandiez. volee ne le vérifie pas, mais il écrit le nom du lead dans le Journal (`J`, c'est-à-dire `maj` et `j`).
  [Ce qui lui est refusé](work-with-a-lead.md#ce-quun-lead-peut-faire-à-votre-place)
- **Un coordinateur** ne peut pas demander une fusion dans votre branche principale : volee la lui refuse toujours. Il peut mettre
  fin à un worker de sa mission sans votre accord. Tout son travail est dans la branche de la mission ? La copie et la branche du worker sont supprimées. Un autre
  agent a repris ce travail ? Les deux restent. volee refuse tant que le worker travaille, attend une réponse ou a des
  changements sans commit.

## Où il y a de l'IA

| L'IA | Ce qu'elle fait | Ce qu'elle peut modifier |
| --- | --- | --- |
| **Vos agents** | Le travail | Ce que vous leur permettez |
| **La relecture par IA** | Lit un travail fini et donne un avis, qui ne bloque rien | Rien : volee la lance sans ses outils de modification |
| **La ligne sous un agent** | Dit en une phrase à quoi sert l'agent | Rien : elle n'a aucun outil |
| **L'aide au premier démarrage** | Trouve vos projets, si vous l'acceptez | Elle n'a aucun outil pour modifier un fichier. Une commande le pourrait : Claude Code vous demande d'abord, sauf si vos réglages l'autorisent |

Les trois dernières [se désactivent ou se refusent](../start/security.md#ce-qui-sort-de-votre-machine).

## Ce que volee fait sans aucune IA

Fusionner et supprimer, comme dit plus haut. Et aussi :

- **Contrôler que rien ne sera perdu.** volee interroge git et votre hébergeur de code, et regarde les fichiers de la
  copie. Aucun modèle ne donne son avis.
- **Le risque d'un changement.** Il vient de sa taille et des fichiers qu'il touche. Vous pouvez le corriger, ou
  [écrire votre propre règle](../reference/rules.md).

## Ce qui se passe quand vous fusionnez

Vous lisez le travail, puis vous tapez `m`, puis `y`. volee avance alors étape par étape :

1. **Il contrôle ce que vous avez lu.** L'agent a fini, sa branche n'a pas de nouveau commit, et la branche de
   destination n'a pas changé. Sinon, volee s'arrête, et vous relisez.
2. **Il fusionne.**
   - *Sur GitHub :* il cherche la pull request ouverte qui contient ce commit et demande à GitHub de la
     fusionner. Les règles que vous avez posées sur GitHub s'appliquent. Sans pull request ouverte, volee refuse : demandez à
     l'agent de pousser sa branche et d'en ouvrir une.
   - *Sur votre machine seulement :* votre dossier principal doit être sur la branche de base, celle où va le travail,
     sans changement en attente de commit. volee y fait un commit de fusion, avec git.
   - *Chez un autre hébergeur de code :* il refuse, et [vous fusionnez là-bas](../reference/code-hosts.md#sur-gitlab-ou-un-autre-hébergeur).
3. **Il contrôle le résultat.** GitHub doit dire que la pull request est fusionnée, ou git que le commit est dans la
   branche de base. Sinon, volee dit *not confirmed* (non confirmé), jamais *merged* (fusionné). Regardez la pull request, ou votre branche
   principale : le travail y est peut-être, ou attend dans une file sur GitHub. S'il n'y est pas, recommencez avec `m`.
4. **Il l'écrit** dans le Journal.

Un refus ne change rien dans votre branche, et volee [dit pourquoi](read-and-merge.md#quand-volee-refuse-de-fusionner).
**Fusionner ne supprime rien** : la copie et la branche restent jusqu'à ce que quelqu'un demande [de ranger](tidy-up.md).

<!-- re-read with the next release: an automatic merge will wait for the checks of the pull request: refused when a
check fails or cannot be read, done once those that run pass, after two readings a minute apart (the Journal says once
that it waits). Right after a push, volee waits two minutes before it says that a project has no checks. A lead is
held to the same, and a merge you ask for does not change. "It does not wait for the checks" becomes wrong, and the
advice to make them required is read again. Known limit: a check listed for the first time more than a minute after
the others passed is not waited for, unless the host requires it. -->

**Vous avez activé la fusion automatique ?** Vos règles disent alors oui à votre place, et les étapes sont les mêmes. volee
essaie une seule fois pour chaque commit, jamais quand le risque est élevé. En cas de refus, le Journal le dit. Vous fusionnez
alors vous-même, ou l'agent fait un nouveau commit, que volee essaie à son tour. [Fusionner tout seul](../reference/rules.md#fusionner-tout-seul)

## Ce que volee ne contrôle pas

**Un agent a un terminal.** Il peut lancer `git merge` ou `git push`, ou effacer un dossier, sans passer par volee.
volee ne l'en empêche pas. Trois choses vous protègent, et aucune ne couvre tout :

- **Ses consignes** demandent, elles n'empêchent pas. Un agent lancé par volee a pour consigne de ne rien pousser, de ne rien fusionner dans votre branche
  principale et de ne supprimer aucune branche, sauf si vous le demandez. Un agent peut ne pas les suivre, et celui que
  vous avez lancé vous-même ne les a pas reçues au départ.
- **Ses autorisations.** S'il doit demander avant de lancer une commande, vous la voyez et vous décidez. Dans un
  [mode](../reference/agents.md#les-modes-dautorisation) qui accorde tout seul, personne ne vous demande rien.
- **Votre hébergeur de code.** Protégez-y votre branche principale, pour les administrateurs aussi, car un agent pousse avec
  votre compte. Il refusera ainsi tout push direct.

**La plus sûre est la dernière** : elle ne dépend pas de ce que décide l'agent. Mais elle ne couvre que ce qui est en ligne. Pour un
dossier effacé, ou une fusion faite sur votre machine, seules les autorisations peuvent arrêter l'agent. Et un agent pourrait encore fusionner là-bas
une pull request qui respecte vos règles : si cela compte pour vous, exigez la relecture d'une autre personne.

**Claude Code peut aussi supprimer une copie.** Quand vous quittez une session avec `/exit`, il peut demander s'il faut
garder la copie ou la supprimer. La supprimer efface aussi sa branche : dans le doute, gardez-la et laissez volee contrôler.

## Ensuite

[Quand deux changements se croisent](when-changes-conflict.md), ou [tout ce que volee promet](../start/security.md).

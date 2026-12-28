---
title: Qui fait quoi
description: Ce que font vos agents, ce que volee fait sans aucune IA, et ce qui attend votre accord.
---

**Votre agent écrit le code. volee le fusionne et supprime les copies, après un oui.** L'agent est une IA.
volee est un programme aux règles fixes : quand il contrôle, fusionne ou supprime, aucune IA n'intervient.

<!-- PICTURE: who-does-what -->

## Chaque geste, et qui le fait

| Le geste | Qui le fait | Qui peut le demander |
| --- | --- | --- |
| Écrire le code et en faire des commits | L'agent, dans sa copie du projet | Vous, ou l'agent qui le dirige |
| Pousser la branche, ouvrir une pull request | L'agent. volee ne pousse jamais rien | Vous |
| Fusionner dans votre branche principale | volee, ou votre hébergeur de code quand volee le lui demande | Vous. Un lead aussi, ou vos propres règles si vous l'avez activé |
| Supprimer une copie du projet | volee | Vous, un lead, ou le coordinateur d'une mission |
| Supprimer une branche | volee, sur votre machine seulement | Personne ne le demande à part : elle part avec sa copie, dans [trois cas](tidy-up.md) |

**Un lead et un coordinateur sont des agents, donc des IA.** Ils peuvent demander un geste. C'est volee qui le
fait, avec plus de contrôles que pour vous, et il peut refuser :

- **Un lead** peut faire fusionner le travail des agents sous ses ordres et faire supprimer leurs copies. Sa consigne
  est d'attendre que vous le demandiez. volee ne le vérifie pas, mais il écrit le nom du lead dans le Journal (`J`).
  [Ce qui lui est refusé](work-with-a-lead.md#ce-quun-lead-peut-faire-à-votre-place)
- **Un coordinateur** ne peut jamais fusionner dans votre branche principale. Il peut mettre fin à un worker sans votre
  accord, et la copie de ce worker disparaît : volee n'accepte que si tout son travail est déjà dans la branche de la mission.

## Où il y a de l'IA

| L'IA | Ce qu'elle fait | Ce qu'elle peut modifier |
| --- | --- | --- |
| **Vos agents** | Le travail | Ce que vous leur permettez |
| **La relecture par IA** | Lit un travail fini et donne un avis, qui ne bloque rien | Rien : volee la lance sans ses outils de modification |
| **La ligne sous un agent** | Dit en une phrase à quoi sert l'agent | Rien : elle n'a aucun outil |
| **L'aide au premier démarrage** | Trouve vos projets, si vous l'acceptez | Rien : elle ne peut modifier aucun fichier |

Les trois dernières [se désactivent ou se refusent](../start/security.md#ce-qui-sort-de-votre-machine).

## Ce que volee fait sans aucune IA

- **Fusionner et supprimer.** C'est git qui le fait, ou votre hébergeur de code.
- **Contrôler que rien ne sera perdu.** volee interroge git et votre hébergeur de code, et regarde les fichiers de la
  copie. Aucun modèle ne donne son avis.
- **Le risque d'un changement.** Il vient de sa taille et des fichiers qu'il touche. Vous pouvez le corriger, ou
  [écrire votre propre règle](../reference/rules.md).
- **Prévenir deux workers** d'une mission qu'ils modifient le même fichier.

## Ce qui se passe quand vous fusionnez

Vous lisez le travail, puis vous tapez `m`, puis `y`. volee avance alors étape par étape :

1. **Il contrôle ce que vous avez lu.** L'agent a fini, sa branche en est toujours au même commit, et elle va dans
   la même branche. Sinon, volee s'arrête, et vous relisez.
2. **Il fusionne.**
   - *Sur GitHub :* il cherche la pull request ouverte qui contient ce commit et demande à GitHub de la
     fusionner. Les règles que vous avez posées sur GitHub s'appliquent.
   - *Sur votre machine seulement :* votre dossier principal doit être sur la branche de base, celle où va le travail,
     sans changement en attente de commit. volee y fait un commit de fusion, avec git.
   - *Chez un autre hébergeur de code :* il refuse, et [vous fusionnez là-bas](../reference/code-hosts.md#sur-gitlab-ou-un-autre-hébergeur).
3. **Il contrôle le résultat.** GitHub doit dire que la pull request est fusionnée, ou git que le commit est dans la
   branche de base. Sinon, volee dit *not confirmed* (non confirmé), jamais *merged* (fusionné).
4. **Il l'écrit** dans le Journal.

Un refus ne change rien dans votre branche, et volee [dit pourquoi](read-and-merge.md#quand-volee-refuse-de-fusionner).
**Fusionner ne supprime rien** : la copie et la branche restent jusqu'à ce que quelqu'un demande [de ranger](tidy-up.md).

**Vous avez activé la fusion automatique ?** Vos règles disent alors oui à votre place, et les étapes sont les mêmes. volee
essaie une seule fois pour chaque commit, jamais quand le risque est élevé. En cas de refus, le Journal le dit, et c'est à vous de
fusionner. [Fusionner tout seul](../reference/rules.md#fusionner-tout-seul)

## Ce que volee ne contrôle pas

**Un agent a un terminal.** Il peut lancer `git merge` ou `git push`, ou effacer un dossier, sans passer par volee.
volee ne l'en empêche pas. Trois choses le peuvent :

- **Ses consignes.** Un agent lancé par volee a pour consigne de ne rien pousser, de ne rien fusionner dans votre branche
  principale et de ne supprimer aucune branche, sauf si vous le demandez. Un agent peut ne pas les suivre, et celui que
  vous avez lancé vous-même ne les a pas reçues au départ.
- **Ses autorisations.** S'il doit demander avant de lancer une commande, vous la voyez et vous décidez. Dans un
  [mode](../reference/agents.md#les-modes-dautorisation) qui accorde tout seul, personne ne vous demande rien.
- **Votre hébergeur de code.** Protégez-y votre branche principale, pour les administrateurs aussi, car un agent pousse avec
  votre compte. Il refuse alors qu'on y pousse directement.

**La plus sûre est la dernière** : elle ne dépend pas de ce que décide l'agent. Un agent pourrait encore fusionner là-bas
une pull request qui respecte vos règles : si cela compte pour vous, exigez la relecture d'une autre personne.

**Claude Code peut aussi supprimer une copie.** Quand vous quittez une session avec `/exit`, il peut demander s'il faut
garder la copie ou la supprimer. La supprimer efface aussi sa branche : dans le doute, gardez-la et laissez volee contrôler.

## Ensuite

[Quand deux changements se croisent](when-changes-conflict.md), ou [tout ce que volee promet](../start/security.md).

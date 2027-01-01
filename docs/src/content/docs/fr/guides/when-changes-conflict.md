---
title: Quand deux changements se croisent
description: Qui règle un conflit, ce que volee vous dit, et ce qu'il faut taper.
---

**volee ne règle aucun conflit.** Il prévient les workers d'une mission, les agents qui s'en partagent le travail, et il refuse de fusionner en disant pourquoi. C'est un
agent qui règle le conflit, ou vous.

Il y a conflit quand deux changements touchent le même endroit d'un fichier : git ne peut pas savoir lequel garder.

## Entre deux workers d'une mission

Une [mission](roles.md#lobjectif-grandit) peut avoir plusieurs workers, des agents qui font chacun une tâche dans un projet, et un coordinateur, un agent qui mène la mission. Ils apportent tous leur travail dans une seule branche, celle de la mission. Le conflit revient au second arrivé :

1. Les commits du premier sont dans cette branche.
2. Le second livre. volee refuse, car la branche a des commits que ce worker n'a pas. Rien n'a changé.
3. Le second prend ces commits dans sa propre copie, règle le conflit, lance les tests, puis livre de nouveau.
4. Si les deux ne sont pas d'accord, le coordinateur tranche. Dans une mission qui n'en a pas, ils vous demandent.

Vous n'avez rien à faire, sauf s'ils vous demandent. Quand le travail vous arrive, ses conflits sont réglés.

**volee ne vérifie ici qu'une chose** : un worker ne peut pas livrer tant que sa copie n'a pas tout ce qui est déjà dans la branche de la mission. Le reste, tests compris,
fait partie des consignes des workers. Ils peuvent mal régler un conflit : lisez le résultat comme n'importe quel travail.

### L'avertissement

Dès que volee voit deux workers d'une mission modifier le même fichier, il dit à chacun qui est
l'autre et leur demande de se mettre d'accord. Cet avertissement a des limites :

- **Il vaut pour une mission, dans un projet.** Entre deux missions, ou avec une session ouverte par vous, personne n'est prévenu.
- **Il n'arrête personne.** Les workers le lisent à leur prochaine étape, et un worker au repos quand il se remet au travail.
- **Il nomme des fichiers, pas des lignes.** Les deux changements vont peut-être très bien ensemble.
- **Il arrive pendant le travail.** Si le premier a déjà livré, le second l'apprend en livrant.

volee peut aussi le dire plus tôt, quand vous lancez un agent dont la tâche cite un fichier qu'une autre tâche
cite déjà. [Deux agents sur le même fichier](good-practice.md#deux-agents-sur-le-même-fichier)

## Quand vous fusionnez dans votre branche principale

Votre branche principale a pu bouger depuis le départ de l'agent : vous avez fusionné une autre mission, ou un collègue l'a fait.
**volee ne vous le dit pas à l'avance.** Vous l'apprenez après `m`, puis `y` :

- **Sur votre machine seulement :** volee dit `Not merged, nothing changed: a conflict in` (pas fusionné, rien n'a changé, un conflit dans), puis les fichiers. Votre dossier est comme avant.
- **Sur GitHub :** GitHub refuse, et volee affiche sa raison. La page de la pull request montre le conflit.
- **Chez un autre hébergeur de code :** vous fusionnez là-bas, c'est donc là que vous le voyez.

![Un film fait avec volee 0.30.0. Sur un travail fini, m puis y demandent la fusion. volee répond : Not merged, nothing changed, un conflit dans README.md. La fenêtre se ferme, f en ouvre une autre, une phrase demande à l'agent de fusionner main et de régler le conflit, et elle part.](../../../../../public/films/conflict.webp)
*Cherchez _Not merged, nothing changed_ (pas fusionné, rien n'a changé). La suite est la commande git qui a échoué : vous pouvez la passer. Ensuite, `f` envoie votre demande à l'agent. C'est un vrai agent, dans un projet d'essai. Le film a été fait avec volee 0.30.0 : aujourd'hui, vous arrivez au travail par To review (`R`, puis `m`), et le cadre autour de lui a changé. Une fois le travail ouvert, les touches sont celles du film.*

Demandez alors à l'agent de le régler :

1. Revenez à son travail : `R` (`maj` et `r`) ouvre To review (à relire), puis choisissez sa ligne.
2. Tapez `f` et écrivez ce qu'il faut faire. Pour un projet qui n'est que sur votre machine :

   > Fusionne main dans ta branche, règle le conflit, lance les tests, puis fais un commit.

   Pour un projet chez un hébergeur de code :

   > Fais un fetch, puis fusionne origin/main dans ta branche. Règle le conflit, lance les tests, fais un
   > commit et pousse ta branche.

3. `↵` envoie. Quand il y a plusieurs workers, c'est le coordinateur qui reçoit la demande et la transmet.
4. Le travail revient dans To review. Il a un nouveau commit : relisez-le, avec `d` pour les changements.
5. `m`, puis `y`.

![Un film fait avec volee 0.30.0. Le même travail est ouvert à nouveau, avec un nouveau commit. Son résumé dit comment le conflit a été réglé. Après m puis y, volee dit qu'il est fusionné dans main.](../../../../../public/films/conflict-solved.webp)
*L'agent a travaillé environ une minute entre les deux films. Vous relisez son travail, puis `m` et `y` : cette fois, il est fusionné. Ce film aussi a été fait avec volee 0.30.0 : aujourd'hui, le travail s'ouvre depuis To review, et ses touches sont les mêmes.*

**Lisez ce que l'agent a choisi avant de fusionner.** Ici, un côté disait `npm` et l'autre `pnpm` : il a gardé `pnpm`, et vous demande
de vérifier. git ne peut pas savoir si c'est ce que vous vouliez.

Chez un autre hébergeur de code, arrêtez-vous après l'étape 4 et fusionnez là-bas.

**L'agent est arrêté ?** `f` le relance dans sa conversation. **Sa copie n'existe plus ?** Alors `f` ne peut plus l'atteindre. Sa branche est
toujours là si son travail n'a pas été fusionné : lancez un autre agent, et demandez-lui de fusionner cette branche dans la sienne.

**Vous préférez le faire vous-même ?** Faites-le avec git dans la copie de l'agent, pendant qu'il est au repos. `W` (`maj` et `w`) liste les copies.

**Avec la fusion automatique**, volee n'essaie pas une deuxième fois le commit refusé, et le Journal (`J`, c'est-à-dire `maj` et `j`) dit pourquoi. Le commit qui
règle le conflit est nouveau : volee l'essaie tout seul dès que l'agent a fini, si vos règles le permettent encore. Dans une mission, il faut
aussi que chaque action demandée ait son résultat.

## Ce que git ne voit pas

**Deux changements peuvent entrer sans conflit, et ne pas marcher ensemble.** L'un renomme une fonction, l'autre l'appelle par son
ancien nom, dans un autre fichier. git fusionne les deux sans rien dire, et volee ne dit rien non plus.

Seuls les tests, ou quelqu'un qui lit, peuvent le voir :

- Après une fusion, lancez vos tests sur la branche principale.
- Chez votre hébergeur de code, rendez-les obligatoires, sur une branche à jour avec la branche principale.
- Deux objectifs touchent les mêmes fichiers ? Fusionnez le premier avant de lancer le second.

## Ensuite

[Lire un travail et le fusionner](read-and-merge.md), ou [mener une mission](run-a-mission.md).

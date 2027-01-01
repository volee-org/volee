---
title: Les hébergeurs de code
description: Ce que volee fait selon l'endroit où votre projet est hébergé, et ce qu'il vous reste à faire.
---

Vos agents, leurs questions, vos messages et vos missions marchent partout de la même façon. Seul ce qui suit dépend de
l'hébergeur, le site qui garde votre code en ligne :

| Ce que vous faites | Sur GitHub | Sur GitLab ou un autre hébergeur | Seulement sur votre machine |
| --- | --- | --- | --- |
| Lire le travail | Oui | Oui | Oui |
| Fusionner depuis volee | Oui, avec `gh` | **Non** : vous fusionnez là-bas | Oui |
| État des vérifications | Pas montré | Pas montré | Il n'y en a pas |
| Ranger | Oui | Oui, après un `git fetch` | Oui |

**Comment volee le sait.** Il lit uniquement l'adresse du dépôt distant `origin`.

| `origin` | Pour volee, le projet est |
| --- | --- |
| `git@host:owner/project.git`, `https://host/owner/project` | Chez un hébergeur de code, quel qu'il soit |
| Aucun, un dossier, ou une adresse sans propriétaire, comme `git@host:project.git` | Seulement sur votre machine |

## Sur GitHub

### Lire le travail

Il n'y a rien à installer. Avec `gh`, la commande de GitHub, volee montre aussi le numéro de la pull request.

**Si `gh` est déconnecté d'un seul hébergeur, volee le considère comme déconnecté de tous.** La liste des agents ne
montre alors aucune pull request, quel que soit le projet. `volee daemon status` le dit, sur sa ligne *forge*. Vous pouvez quand même
fusionner là où `gh` est connecté.

### Fusionner

volee ne fusionne que par une pull request. Il lui faut :

- `gh`, connecté : `gh auth login`.
- Une pull request ouverte, qui contient le commit que vous avez lu. Un agent lancé depuis volee ne pousse rien
  de lui-même : demandez-lui « pousse ta branche et ouvre une pull request ».

Si la pull request est un brouillon, volee la marque d'abord prête. Il fusionne avec la méthode que vous avez [choisie pour ce
projet](settings.md), ou sinon avec la première que GitHub y permet. Votre branche principale, sur votre
machine, ne bouge pas : lancez `git pull` quand vous voulez la mettre à jour.

**Sans `gh`**, volee refuse de fusionner. Fusionnez sur le site, puis faites comme pour un projet [chez un autre
hébergeur](#sur-gitlab-ou-un-autre-hébergeur).

**GitHub Enterprise.** volee ne regarde pas le nom de l'hébergeur, il interroge `gh`. La fusion devrait donc marcher une
fois `gh` connecté là-bas : `gh auth login --hostname <votre hébergeur>`. Nous ne l'avons pas essayé.

### État des vérifications

<!-- re-read with the next release: an automatic merge will wait for the checks of the pull request: refused when a
check fails or cannot be read, done once those that run pass, after two readings a minute apart (the Journal says once
that it waits). Right after a push, volee waits two minutes before it says that a project has no checks. A lead is
held to the same, and a merge you ask for does not change. "It does not wait for the checks" becomes wrong, and the
advice to make them required is read again. Known limit: a check listed for the first time more than a minute after
the others passed is not waited for, unless the host requires it. -->

volee ne le montre pas : regardez la pull request avant de fusionner. Votre propre fusion, et une [fusion
automatique](../guides/read-and-merge.md), n'attendent pas les vérifications, sauf si GitHub lui-même les
exige. Un [lead](../guides/work-with-a-lead.md), lui, ne peut pas fusionner tant qu'elles échouent ou tournent encore.
Mais si volee n'en voit aucune, le lead peut fusionner.

**Avant d'activer la fusion automatique**, rendez ces vérifications obligatoires sur GitHub, pour la branche de base.
Rien ne pourra alors y entrer sans elles.

### Ranger

volee demande à GitHub si la pull request est fusionnée. Cela suffit, même si ses commits ont été réunis en un seul :
vous n'avez rien à récupérer.

## Sur GitLab ou un autre hébergeur

GitLab, Bitbucket, Codeberg ou un serveur à vous : volee les traite tous de la même façon.

### Lire le travail

C'est comme partout, sauf que volee ne montre pas le numéro de la demande de fusion (*merge request*).

### Fusionner

**volee ne sait pas le faire.** `m` ouvre une fenêtre qui annonce *a merge commit on this machine* (un commit de fusion
sur cette machine), mais après `y`, volee refuse et rien ne change. Le message affiché vient de `gh` et vous dit de vous
connecter. C'est inutile : `gh` ne connaît que GitHub. À la place :

1. Tapez `w` et demandez à l'agent : « pousse ta branche ». Il ne pousse rien de lui-même.
2. Ouvrez la demande de fusion et fusionnez-la chez votre hébergeur.
3. Dans votre projet, lancez `git fetch`. volee ne le fait lui-même qu'avant de lancer un worker.

volee lit alors dans git que le travail est fusionné. Si votre hébergeur a réuni ou réécrit les commits (*squash*,
*rebase*), la ligne de l'agent ne le dit qu'une fois sa session terminée.

**Votre hébergeur n'a pas de page pour fusionner ?** Fusionnez avec git dans votre dossier principal, puis poussez :
vous n'avez rien à récupérer.

### État des vérifications

volee ne les connaît pas. Regardez-les chez votre hébergeur.

### Ranger

Après le `git fetch`, `W` liste les copies dont le travail est dans la branche de base, et vous pouvez [les
supprimer](../guides/tidy-up.md). Des commits réunis ou réécrits comptent aussi : volee compare les changements, pas les
commits.

Dans un cas, volee n'a pas de preuve : les commits ont été réunis ou réécrits, et quelqu'un a modifié les mêmes lignes
depuis. La copie reste alors. Une fois sa mission close, mettez-la de côté avec `s` : la branche est gardée.

## Seulement sur votre machine

### Lire le travail

C'est comme partout.

### Fusionner

`y` fait un commit de fusion dans votre dossier principal. Ce dossier doit être sur la branche de base et ne
contenir aucun changement hors d'un commit. Aucune pull request n'est nécessaire.

volee ne pousse rien. Si votre `origin` est un dossier ou un petit serveur, poussez quand vous voulez.

### État des vérifications

Il n'y en a pas. Le travail d'un agent montre [les derniers tests qu'il a lancés](../guides/read-and-merge.md).

### Ranger

Vous pouvez le faire tout de suite : le travail est déjà dans votre branche principale.

## Ensuite

[Lire un travail et le fusionner](../guides/read-and-merge.md), puis [ranger](../guides/tidy-up.md).

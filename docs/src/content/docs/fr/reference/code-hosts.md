---
title: Les hébergeurs de code
description: Ce que volee fait avec votre projet, où qu'il soit hébergé, et ce qu'il vous reste à faire.
---

Vos agents, leurs questions, vos messages et vos missions marchent partout de la même façon. Seul ce qui suit dépend de
l'hébergeur, le site qui garde votre code en ligne :

| Ce que vous faites | Sur GitHub | Chez un autre hébergeur | Seulement sur votre machine |
| --- | --- | --- | --- |
| Lire le travail | Oui | Oui | Oui |
| Fusionner depuis volee | Oui, avec `gh` | **Non** : vous fusionnez là-bas | Oui |
| État des vérifications | Pas montré | Pas montré | Il n'y en a pas |
| Ranger | Oui | Oui, après un `git fetch` | Oui |

**Comment volee le sait.** Il lit l'adresse du dépôt distant nommé `origin`, et d'aucun autre.

| `origin` | Pour volee, le projet est |
| --- | --- |
| `git@host:owner/project.git`, `https://host/owner/project` | Chez un hébergeur de code, quel qu'il soit |
| Aucun, un dossier, ou une adresse sans propriétaire, comme `git@host:project.git` | Seulement sur votre machine |

## Sur GitHub

### Lire le travail

Rien à installer. Avec `gh`, la commande de GitHub, volee montre aussi le numéro de la pull request.

**Déconnecté d'un seul hébergeur, `gh` compte comme déconnecté de tous.** La liste des agents ne montre alors aucune
pull request, quel que soit le projet. `volee daemon status` le dit, sur sa ligne *forge*. Vous pouvez quand même
fusionner là où `gh` est connecté.

### Fusionner

volee fusionne une pull request, et ne fusionne pas autrement. Il lui faut :

- `gh`, connecté : `gh auth login`.
- Une pull request ouverte, qui contient le commit que vous avez lu. Un agent lancé depuis volee ne pousse pas de
  lui-même : demandez-lui « pousse ta branche et ouvre une pull request ».

Un brouillon est d'abord marqué prêt. volee fusionne avec la méthode que vous avez [choisie pour ce
projet](../../reference/settings.md), ou sinon avec la première que GitHub y permet. La branche principale sur votre machine ne bouge
pas : `git pull` quand vous la voulez.

**Sans `gh`**, volee refuse de fusionner. Fusionnez sur le site, puis faites comme pour un projet [chez un autre
hébergeur](#chez-un-autre-hébergeur).

**GitHub Enterprise.** volee ne regarde pas le nom de l'hébergeur, il demande à `gh`. Il est donc fait pour marcher une
fois `gh` connecté là-bas : `gh auth login --hostname <votre hébergeur>`. Nous ne l'avons pas essayé.

### État des vérifications

volee ne le montre pas : regardez la pull request avant de fusionner. Votre propre fusion, et une [fusion
automatique](../guides/read-and-merge.md), n'attendent pas les vérifications. Ce que GitHub exige lui-même compte
toujours. Un [lead](../guides/work-with-a-lead.md) est refusé tant qu'elles échouent ou tournent encore. Quand GitHub
n'en montre aucune à volee, le lead n'est pas refusé.

**Avant d'activer la fusion automatique**, rendez ces vérifications obligatoires sur GitHub, pour la branche de base.
Rien n'y entre alors sans elles.

### Ranger

volee demande à GitHub si la pull request est fusionnée. Cela suffit, que ses commits aient été réunis en un seul ou
non : il n'y a rien à récupérer.

## Chez un autre hébergeur

GitLab, Bitbucket, Codeberg, un serveur à vous.

### Lire le travail

Comme partout. Le numéro de la demande de fusion (*merge request*) n'est pas montré.

### Fusionner

**volee ne sait pas le faire.** `m` ouvre sa fenêtre, qui dit *a merge commit on this machine* (un commit de fusion sur
cette machine). Ensuite `y` refuse, et rien n'a changé. La raison affichée vient de `gh`, et vous dit de vous connecter.
Se connecter n'y change rien : `gh` ne connaît que GitHub.

1. Tapez `w` et demandez à l'agent : « pousse ta branche ». Il ne pousse pas de lui-même.
2. Ouvrez la demande de fusion, et fusionnez-la chez votre hébergeur.
3. Dans votre projet, lancez `git fetch`. volee ne le fait qu'avant d'y lancer un worker.

volee lit alors dans git que le travail est fusionné. Si votre hébergeur a réuni ou réécrit les commits (*squash*,
*rebase*), la ligne de l'agent ne le dit qu'une fois sa session terminée.

**Pas de page où fusionner ?** Fusionnez avec git dans votre dossier principal, puis poussez : il n'y a rien à
récupérer.

### État des vérifications

volee n'en sait rien. Regardez chez votre hébergeur.

### Ranger

Après le `git fetch`, `W` liste les copies dont le travail est dans la branche de base, et elles [peuvent
partir](../guides/tidy-up.md). Des commits réunis ou réécrits comptent aussi : volee compare les changements, pas les
commits.

Un cas reste sans preuve : les commits ont été réunis ou réécrits, et quelqu'un a changé les mêmes lignes depuis. La
copie reste alors. Une fois sa mission close, `s` la range, et la branche est gardée.

## Seulement sur votre machine

### Lire le travail

Comme partout.

### Fusionner

`y` fait un commit de fusion dans votre dossier principal. Ce dossier doit être sur la branche de base, sans changement
hors d'un commit. Il ne faut pas de pull request.

volee ne pousse rien. Si votre `origin` est un dossier ou un petit serveur, poussez quand vous voulez.

### État des vérifications

Il n'y en a pas. Le travail d'un agent montre [les derniers tests qu'il a lancés](../guides/read-and-merge.md).

### Ranger

Tout de suite : la fusion est dans votre branche principale.

## Ensuite

[Lire son travail et le fusionner](../guides/read-and-merge.md). Puis [ranger](../guides/tidy-up.md).

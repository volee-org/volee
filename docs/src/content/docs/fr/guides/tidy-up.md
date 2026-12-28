---
title: Ranger
description: Ranger ce qui est fini, et savoir ce que volee refuse de supprimer.
---

**Rien ici n'est urgent.** Une **mission** finie (un but et ses agents), une copie de votre projet, un agent
arrêté peuvent rester des semaines. Ils prennent seulement de la place, sur l'écran et sur le disque.

Plus bas, une majuscule veut dire `maj` : `W`, c'est `maj` et `w`.

## Clore une mission

1. Sélectionnez-la, puis tapez `espace`, `a`, `c`.
2. Lisez la fenêtre : ce qui s'arrête, ce qui part, ce qui reste et pourquoi.
3. `↵` clôt, `esc` ne change rien.

Clore arrête ses agents et les programmes qu'ils ont laissés tourner, et supprime les copies dont le travail
est fusionné. **Ce qui n'est pas prouvé fusionné reste**, avec la raison.

C'est refusé tant qu'un de ses agents travaille, ou attend votre réponse. Un agent ne peut jamais clore sa
propre mission : c'est vous, ou [un lead](work-with-a-lead.md) quand vous le lui demandez. volee ne vérifie
pas que vous l'avez demandé.

<!-- PICTURE: the window "close mission?".
     Recorded screen: screen_tests__close_100x30. -->

**Plusieurs d'un coup.** Une mission finie affiche *to close* (à clore). Sur l'une d'elles, `espace`, `a`,
`z` les passe toutes en revue, et `y` clôt celles qui ne font rien perdre.

## Supprimer les copies dont vous n'avez plus besoin

Chaque agent d'une mission travaille dans une copie de votre projet. `W` les liste, et dit de chacune
*can go* (peut partir), ou ce qui la retient.

| Tapez | Cela supprime |
| --- | --- |
| `c`, puis `y` | La copie sélectionnée |
| `C`, puis `y` | Toutes celles qui peuvent partir. La fenêtre les nomme d'abord |

volee vérifie chacune encore une fois juste avant de la supprimer.

<!-- PICTURE: Worktrees, with copies that can go and others that stay.
     Recorded screen: act__lists__tests__worktrees_120x40. -->

### Quand une copie reste

| Ce qui la retient | Ce que vous pouvez faire |
| --- | --- |
| Des changements sans commit | Demandez un commit à son agent, ou regardez avec `d` |
| Rien ne prouve que son travail est arrivé | [Fusionnez-le](read-and-merge.md), ou mettez-le de côté, plus bas |
| Un programme y tourne | Arrêtez-le vous-même. volee donne son numéro, et ne l'arrête pas ici |
| Des fichiers que git ignore | Déplacez-les si vous les voulez, supprimez-les sinon |
| *Can go if you say so* (peut partir si vous le dites) | volee n'a pas fait cette copie. Elle est peut-être à vous : c'est vous qui décidez |

Ce qu'une compilation ou une installation refait, comme `node_modules`, part avec la copie sans un mot.
**Un fichier à vous dans un tel dossier part avec.**

## Ranger un travail dont vous ne voulez pas maintenant

Dans `W`, `s` puis `y` le met de côté. **La copie part, la branche reste**, avec tous ses commits. Le Journal
(`J`) garde la commande qui fait revenir la copie. Sa mission doit d'abord être close, et tout doit être dans
un commit.

## Récupérer de la place sur le disque

Le titre de `W` dit ce qui est libre, et chaque ligne ce que pèse sa copie.

- `z`, puis `y` : supprime les compilations de la copie sélectionnée.
- `Z`, puis `y` : pareil pour toutes les copies où il n'y a pas d'agent.

Le travail reste. La prochaine compilation prend plus de temps.

## Arrêter un agent

Sélectionnez-le, `espace`, `a`, `k`, puis `y`. volee lui demande de quitter, et ne tape rien. Ce qu'il était
en train de faire s'arrête là.

Sa copie et sa branche restent, avec ce qui n'est pas dans un commit. Une exception : un agent qui a livré
tout son travail à la branche de sa mission. Sa propre copie et sa propre branche partent, puisque ce travail
est déjà là-bas.

## Faire revenir des agents coupés

Votre ordinateur a redémarré, ou un terminal s'est fermé ? Le haut de l'écran dit combien d'agents vous
pouvez reprendre, et **rien ne démarre tout seul**.

`A` ouvre la liste. `↵` reprend celui qui est sélectionné. `a`, puis `y`, reprend tous ceux dont volee est
sûr que vous ne les avez pas arrêtés vous-même. Chacun continue dans la même conversation, et reste au repos
jusqu'à ce que vous lui écriviez.

Un agent que vous avez arrêté vous-même avec `espace`, `a`, `k` n'est pas dans la liste.

<!-- PICTURE: the list of agents to resume.
     Recorded screen: act__again__tests__again_100x30. -->

<details><summary>Retrouver une branche que volee a supprimée</summary>

Quand une mission est close, volee ne supprime une branche que s'il l'a créée, et que son travail est
fusionné. Le Journal garde la commande qui la fait revenir :

```sh
git branch <name> <commit>
```

volee ne supprime jamais une branche chez votre hébergeur de code.

</details>

<details><summary>Renoncer aux fichiers qui retiennent une copie</summary>

Quand vous demandez de clore une mission, les fichiers que git ignore retiennent leur copie, et la fenêtre dit
combien il y en a, et où. Pour accepter de les perdre, nommez cette copie :

```sh
volee mission close <name> --remove <copy>
```

Ajoutez `--dry-run` à la place pour lire ce qui se passerait, sans rien changer.

</details>

## Ensuite

Toutes les promesses sur ce qui est supprimé sont dans [Est-ce sans
danger ?](../start/security.md#ce-quil-ne-fait-jamais-et-les-exceptions). Pour choisir à quoi volee ressemble et
quels sons il fait, [réglez-le à votre goût](make-it-yours.md).

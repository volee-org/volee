---
title: Ranger
description: Ranger ce qui est fini, et savoir ce que volee refuse de supprimer.
---

**Rien ici n'est urgent.** Une **mission** finie (un objectif et ses agents), une copie de votre projet ou un
agent arrêté peuvent rester des semaines. Ils prennent seulement de la place, à l'écran et sur le disque.

Sur cette page, une majuscule se tape avec `maj` : `W`, c'est `maj` et `w`.

## Clore une mission

1. Sélectionnez-la, puis tapez `espace`, `a`, `c`.
2. Lisez la fenêtre : ce qui sera arrêté, ce qui sera supprimé, ce qui reste et pourquoi.
3. `↵` clôt la mission, `esc` ne change rien.

Ses agents, tous au repos à ce moment-là, sont arrêtés, avec les programmes qu'ils ont laissés tourner. Les
copies dont le travail est fusionné sont supprimées. **Tout ce dont la fusion n'est pas certaine est
conservé**, et la fenêtre dit pourquoi.

volee refuse de clore une mission tant qu'un de ses agents travaille ou attend votre réponse. Un agent ne peut
jamais clore sa propre mission : c'est vous qui le faites, ou [un lead](work-with-a-lead.md), un agent qui parle avec vous et suit tout, quand vous le lui
demandez. volee ne vérifie pas que vous l'avez demandé.

Il refuse aussi quand personne ne peut dire ce qui serait perdu. Rien n'est arrêté, et le message dit quoi faire :

- **Un projet ne répond pas**, parce que git ou GitHub est injoignable. Le message le nomme. Rétablissez le disque ou
  le réseau, puis recommencez.
- **Le daemon ne répond pas.** Le message donne la commande qui le démarre.

![Sur la mission docs-fix, dont le travail est fusionné, le menu s'ouvre avec espace, puis a et c. Une fenêtre demande s'il faut clore la mission. Son agent serait arrêté, sa copie retirée et sa branche gardée. Après Entrée, volee dit que c'est fait, et la mission n'est plus dans l'arbre.](../../../../../public/films/close.webp)
*La fenêtre dit ce qui s'arrête, ce qui part et ce qui reste, avant votre accord.*

**Plusieurs d'un coup.** Une mission finie affiche *to close* (à clore). Sélectionnez-en une et tapez `espace`,
`a`, `z` : volee les passe toutes en revue, et `y` clôt celles qu'on peut clore sans rien perdre.

**Ou laissez volee le proposer.** Il peut vous dire qu'une mission est finie, ou la clore de lui-même si vous
le choisissez. [Les bonnes pratiques](good-practice.md#une-mission-finie)

### Retrouver une mission close

Une mission close quitte l'arbre. `H` (`maj` et `h`) ouvre History (l'historique) : les missions closes, la plus
récente d'abord, chacune avec son jour, son projet, sa version ou sa pull request, qui l'a faite, et la ligne
laissée à sa clôture. `↵` ouvre tout ce qui a été gardé de l'une d'elles.

Ce qu'une mission close a laissé sur le disque est dans `W`, sous **left by** (laissé par) et son nom. La fenêtre
qui clôt n'en dit rien. Une limite connue : la ligne de History peut dire `not proven to be in its base` (pas
prouvé dans sa base) pour une copie gardée pour une autre raison. `W` donne la vraie.

![H ouvre History : deux missions closes, chacune sur une ligne avec son jour et sa version ou sa pull request. La sélection descend sur stock-alerts, et Entrée ouvre tout ce qui en a été gardé : son projet, sa pull request, et ce qu'elle a laissé dans Worktrees.](../../../../../public/films/history.webp)
*Une mission close quitte l'arbre et garde une ligne ici.*

## Supprimer les copies dont vous n'avez plus besoin

Chaque agent d'une mission travaille dans une copie de votre projet. `W` les liste. À côté de chacune, vous
lisez *can go* (peut être supprimée), ou ce qui la retient.

| Tapez | Pour supprimer |
| --- | --- |
| `c`, puis `y` | La copie sélectionnée |
| `C`, puis `y` | Toutes celles qui peuvent l'être. La fenêtre en donne d'abord la liste |

volee vérifie chaque copie une dernière fois juste avant de la supprimer.

![La liste des copies s'ouvre et dit qu'une peut partir. Une fenêtre nomme old-links, à retirer, puis les autres avec la raison pour laquelle elles restent. Après y, volee dit qu'une copie est retirée.](../../../../../public/films/worktrees.webp)
*Chaque copie qui reste dit pourquoi.*

### Quand une copie reste

| Ce qui la retient | Ce que vous pouvez faire |
| --- | --- |
| Des changements sans commit | Demandez à son agent de faire un commit, ou regardez-les avec `d` |
| Rien ne prouve que son travail est fusionné | [Fusionnez-le](read-and-merge.md), ou mettez-le de côté, plus bas |
| Un programme y tourne | Arrêtez-le vous-même. volee donne son numéro, mais ne l'arrête pas ici |
| Des fichiers que git ignore | Déplacez ceux que vous voulez garder, supprimez les autres |
| *Can go if you say so* (peut être supprimée si vous le dites) | volee n'a pas créé cette copie. Elle est peut-être à vous : c'est vous qui décidez |

Ce qu'une compilation ou une installation refait, comme `node_modules`, est supprimé avec la copie, sans
avertissement. **Si vous avez mis un fichier à vous dans un tel dossier, il est supprimé aussi.**

Deux limites connues de cette liste. Dès que le poids d'un dossier est affiché, la raison écrite sur sa ligne
est coupée : les lignes sous la liste la donnent en entier. Dans un terminal de moins de 90 colonnes, les mots *not
committed* (pas de commit) décalent cette raison vers la droite.

## Mettre un travail de côté

Vous ne voulez pas de ce travail maintenant ? Dans `W`, tapez `s`, puis `y`. **La copie est supprimée, mais la
branche reste**, avec tous ses commits. Le Journal (`J`) garde la commande qui recrée la copie. Il faut d'abord
que sa mission soit close et que tout soit dans un commit.

## Récupérer de la place sur le disque

Le titre de `W` donne la place libre, et chaque ligne le poids de sa copie.

- `z`, puis `y` : supprime ce que les compilations ont produit dans la copie sélectionnée.
- `Z`, puis `y` : fait la même chose dans toutes les copies où il n'y a pas d'agent.

Le travail reste. La prochaine compilation sera seulement plus longue.

## Arrêter un agent

Sélectionnez-le, tapez `espace`, `a`, `k`, puis `y`. volee demande à son programme de se fermer. Si l'agent était
en train de faire quelque chose, c'est interrompu.

Sa copie et sa branche restent, même ce qui n'est pas dans un commit. Il y a une exception : un agent qui a
livré tout son travail dans la branche de sa mission. Sa copie et sa branche à lui sont supprimées, puisque ce
travail est déjà là-bas.

## Reprendre des agents coupés

Votre ordinateur a redémarré, ou un terminal s'est fermé ? Le haut de l'écran dit combien d'agents vous
pouvez reprendre. **Rien ne repart tout seul.**

`A` ouvre la liste. `↵` reprend l'agent sélectionné. `a`, puis `y`, reprend tous les agents,
sauf ceux que vous avez peut-être arrêtés vous-même. Chacun retrouve sa conversation et reste au repos
jusqu'à ce que vous lui écriviez.

Un agent que vous avez arrêté vous-même avec `espace`, `a`, `k` n'est pas dans la liste.

<!-- PICTURE: the list of agents to resume.
     Recorded screen: act__again__tests__again_100x30. -->

<details><summary>Retrouver une branche que volee a supprimée</summary>

volee ne supprime que des branches qu'il a créées, sur votre machine, et dans trois cas seulement : sa mission est
close et son travail est fusionné ; son agent a tout livré dans la branche de la mission ; ou son agent n'a jamais
démarré, et personne ne s'est donc servi de la branche. Pour un travail fusionné, le Journal garde la commande qui
recrée la branche :

```sh
git branch <name> <commit>
```

volee ne supprime jamais une branche chez votre hébergeur de code.

</details>

<details><summary>Renoncer aux fichiers qui retiennent une copie</summary>

Quand vous demandez de clore une mission, une copie qui contient des fichiers ignorés par git est conservée. La fenêtre dit
combien il y en a, et où. Pour accepter de les perdre, nommez cette copie. La première commande dit seulement ce
qui se passerait :

```sh
volee mission close <name> --remove <copy> --dry-run
volee mission close <name> --remove <copy>
```

</details>

## Ensuite

[Qui supprime quoi](who-does-what.md), l'agent ou volee ? Tout ce que volee s'engage à ne pas supprimer est dans [Est-ce sans
danger ?](../start/security.md#ce-quil-ne-fait-jamais-et-les-exceptions). Pour choisir ses couleurs et ses sons,
[réglez volee à votre goût](make-it-yours.md).

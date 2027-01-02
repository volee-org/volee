---
title: Mener une mission
description: Suivre un objectif de la première action à la dernière, avec un agent ou plusieurs.
---

Une **mission**, c'est un objectif, les agents qui y travaillent et la liste de ce qu'ils ont à faire.
volee en ouvre une chaque fois que vous confiez un travail, même à un seul agent.

Une mission n'est pas un agent : elle a des agents. Chaque **worker** est un agent qui fait une tâche dans un projet.
Une mission à plusieurs agents peut aussi avoir un **coordinateur**, un agent qui mène une mission : il répartit
l'objectif entre les workers, et suit leur travail. Sans coordinateur, c'est celui qui a demandé la mission qui la
dirige : vous, ou votre lead.

volee propose un coordinateur quand les tâches de deux agents se croisent, ou à partir de trois agents. Vous pouvez
aussi ouvrir la mission avec un coordinateur : `espace`, `a`, `m`. [L'objectif grandit](roles.md#lobjectif-grandit)
montre une mission qui reçoit le sien en chemin.

## Une mission, sans lead

Une mission n'a pas besoin de lead. Vous l'ouvrez, vous la suivez, vous la fusionnez : personne ne se tient entre
vous et ses agents.

<!-- PICTURE: one-mission -->

**Quand cela suffit.** Vous avez un seul objectif, et vous voulez le suivre vous-même.

**Comment l'ouvrir.** `espace`, `a`, `w` pour un agent dans un projet, ou `espace`, `a`, `m` pour un coordinateur
et ses workers : [les étapes sont plus bas](#lancer-une-mission-avec-un-coordinateur).

**Ce que vous faites vous-même, et qu'un lead ferait :**

| Vous | Comment | En savoir plus |
| --- | --- | --- |
| Répondre aux agents | `M` ouvre Messages, où vous répondez à ceux qui vous attendent | [Répondre à un agent](answer-an-agent.md) |
| Suivre | L'arbre, et `+` pour vous rapprocher d'une mission ou d'un agent | [Voir où elle en est](#voir-où-elle-en-est) |
| Donner l'étape suivante | `w` écrit à un agent, `↵` puis `i` ouvre sa conversation | [Réorienter la mission](#réorienter-la-mission) |
| Lire et fusionner | `m` sur un travail fini | [Lire et fusionner son travail](read-and-merge.md) |
| Clore | `espace`, `a`, `c` | [Clore la mission](#clore-la-mission) |

Une autorisation vient à vous dans les deux cas : un lead n'autorise jamais une commande.

**Mettre un lead au-dessus plus tard.** Cela dépend de qui est dans la mission :

- **Elle a un coordinateur.** Sélectionnez le coordinateur, tapez `L` et choisissez *new mission under* (nouvelle
  mission sous) votre lead. volee demande un nom : donnez celui de la mission, puis `↵`. La mission se place sous le
  lead, avec ses workers.
- **Elle a un seul agent, sans coordinateur.** Sélectionnez cet agent, tapez `L` et choisissez *worker of lead*
  (worker du lead), avec le nom de votre lead. Sa mission vient avec lui.

Les deux mêmes gestes depuis un shell :

```sh
# Le coordinateur d'une mission :
volee link <session> mission <name> --lead <lead>
# Le seul agent d'une mission :
volee link <session> worker --lead <lead>
```

`<session>` est le nom de cet agent, `<name>` celui de la mission, `<lead>` celui de votre lead. `volee ls` en donne la
liste. Rien n'est tapé dans les agents et rien ne bouge : la branche, les copies et le travail restent tels quels.
Ce qui change, c'est qui est prévenu : désormais volee dit au lead quand la mission finit, échoue ou demande quelque
chose, et le lead peut lui donner l'action suivante.
[Mettre vos propres sessions sous ses ordres](work-with-a-lead.md#mettre-vos-propres-sessions-sous-ses-ordres)

**Quand un lead en vaut la peine.** Plusieurs objectifs à la fois, ou vous ne voulez plus suivre chacun. C'est un
choix, pas une étape : [une journée avec un lead](work-with-a-lead.md).

## Lancer une mission avec un coordinateur

Il y a deux façons, et les deux donnent la même mission.

**Avec un lead, dites-le au lead.** Un [lead](work-with-a-lead.md) est un agent qui parle avec vous et suit tout. Dites-lui ce que vous voulez, avec vos mots : il ouvre la mission, et la confie à un coordinateur quand
l'objectif est gros. [Une journée avec un lead, du souhait à la fusion](work-with-a-lead.md#du-souhait-à-la-fusion)
en suit une. Cette page est la mission en détail. Un lead est un choix : sans lead, les touches ci-dessous font la même chose.

**Vous-même, avec les touches :**

1. Dans volee, tapez `espace`, `a`, `m`, l'un après l'autre.
2. Dans `what` (quoi), écrivez l'objectif. Le coordinateur le découpe lui-même.
3. Dans `repositories` (les projets), cochez chaque projet concerné avec `espace`.
4. Lisez la commande sous **WILL RUN** (ce qui va être lancé), puis tapez `↵`.

Vous choisissez ici deux modèles : celui du coordinateur et, sur les lignes *its agents* (ses agents),
celui des agents qu'il lance.

La consigne du coordinateur est de ne pas écrire de code, et volee ne le vérifie pas : il garde le terminal.
Sa consigne est aussi de ne pas dépasser trois workers à la fois sans votre accord. Chaque worker utilise
votre quota.

![Dans la fenêtre d'une nouvelle mission, un objectif est tapé : Let people ask for a refund. Le nom vient tout seul. Un deuxième projet est coché à côté du premier, et la commande qui sera lancée est écrite en dessous. Après Entrée, la mission est dans l'arbre, au travail.](../../../../../public/films/mission-start.webp)
*Deux projets sont cochés, et **WILL RUN** montre la commande. `↵` lance la mission. La démo ne lance rien en vrai, et le dit.*

## Voir où elle en est

Dans l'arbre, une mission est une branche : la carte de son coordinateur, ou celle de la mission seule quand elle n'en a pas, et dessous une carte par worker. La
carte de la mission ne dit `finished` (fini) que lorsque plus personne n'y travaille. D'ici là, elle compte :
`1 finished · 1 working` (1 fini, 1 au travail).

`+` rapproche la vue, un cran à la fois, et `-` recule. Une mission vue de près montre ce que dit son
coordinateur au-dessus de ses agents. Sur une mission qu'un seul agent mène, `+` montre ce qu'elle a à faire :
ses **actions**.

| Signe | L'action |
| --- | --- |
| `✓` | Est faite : vous voyez qui l'a faite et ce que cela a donné |
| `●` | Est en cours : un agent y travaille |
| `○` | A été demandée. Elle démarre d'elle-même quand un agent est libre |
| `?` | Est proposée par un agent. Elle ne démarre que si vous, ou l'agent responsable, la choisissez |

`↑` `↓` en sélectionnent une, et `o` ouvre son résultat en entier.

![Dans l'arbre, la mission slow-cart tient sur une carte : une action faite, trois à venir. La touche + se rapproche et donne la liste : la première est faite, avec son résultat, et l'agent en propose trois autres. La touche - revient à la carte.](../../../../../public/films/mission-actions.webp)
*`✓` est fait, et son résultat est à lire (_to read_). _Nothing written yet_ (rien d'écrit) : aucun fichier n'a changé. Chaque `?` n'est que proposé, et attend un choix.*

Pour voir ce qu'elle a consommé, tapez `volee usage` et le nom de la mission dans un terminal. La commande donne
[les tokens de chaque agent](../reference/commands.md#ce-que-vos-agents-ont-consommé), avec ceux qui sont déjà partis.

## Réorienter la mission

| Pour | Faites |
| --- | --- |
| Ajouter quelque chose | `a` dans la mission, puis dites quoi. L'action attend son tour |
| Lancer ce qu'un agent a proposé | `s` sur cette action |
| Dire quelque chose au coordinateur | Sélectionnez le coordinateur, tapez `w` et écrivez |
| Donner à la mission un nom plus clair | Sélectionnez la mission, puis `espace`, `a`, `n`, ou la ligne `name` dans les réglages de son coordinateur (`S`). Sa branche garde le premier nom |

Vous pouvez faire la même chose avec des commandes :

```sh
# Ses actions, avec leur numéro :
volee mission show refunds
# Une de plus :
volee mission ask refunds \
  "Envoie un e-mail une fois accepté"
# Retire l'action 4, si elle n'est pas faite :
volee mission drop refunds 4
```

## Un sujet, une mission

Deux missions sur le même sujet lisent deux fois les mêmes fichiers, et se gênent à la fusion. volee compare donc
chaque lancement aux missions ouvertes de son projet :

- **Le même sujet** : le lancement rejoint cette mission, comme une action de plus. volee dit laquelle, et pourquoi.
- **Pas sûr** : rien ne démarre. volee nomme la mission dont il s'agit peut-être. L'agent qui a demandé le lancement y
  ajoute sa tâche, ou dit pourquoi c'est un autre sujet.
- **Un autre sujet** : sa mission s'ouvre. volee dit aussi à un agent quelles autres missions sont ouvertes.

Quand un agent dit que c'est un autre sujet, **vous seul répondez**, même si un autre répond à vos autres questions. La
question arrive dans Messages (`M`), et la ligne du haut la compte. Elle dit ce que l'agent veut, ce qui est ouvert, ce
que les deux ont en commun, et la raison de l'agent :

- **Join** (rejoindre) : une action de plus dans la mission ouverte.
- **Open it beside** (ouvrir à côté) : une mission à elle, et son agent démarre.
- **Drop it** (abandonner) : personne ne le fait.

Rien n'est choisi pour vous : choisissez avec `↓` ou un chiffre, puis `↵`. Si la mission ouverte se ferme avant, la
question disparaît, et volee demande à l'agent de relancer.

Dans un terminal :

```sh
# Ce qui vous attend, avec la raison :
volee mission choose
# C'est un autre sujet, son agent démarre :
volee mission choose 3 open
# C'est le même :
volee mission choose 3 join refunds
# Personne ne le fait :
volee mission choose 3 drop
```

**Quand vous lancez une mission vous-même**, la fenêtre le dit avant que vous tapiez `↵` :

- `SAME SUBJECT` (même sujet) : `↵` rejoint la mission ouverte, et `ctrl+n` en ouvre une autre.
- `NOT SURE` (pas sûr) : vous dites lequel, *the same* (le même) ou *another subject* (un autre sujet), et `↵` le fait.

volee lit des mots, pas des idées : il arrête les doublons qu'il voit, et pas tous.

### Quand volee s'est trompé

Une action peut quitter sa mission, ou en rejoindre une autre. Son numéro est dans `volee mission show`, et le Journal
donne la commande chaque fois que volee joint un lancement à une mission, ou en ouvre une à côté d'une autre :

```sh
# L'action 3 est un autre sujet : une mission à elle.
volee mission split landing/3
# La mission « menu » était bien le même sujet.
volee mission split menu/1 --into landing
```

| L'action | Ce qui se passe |
| --- | --- |
| N'est pas commencée | Elle change de mission. Une mission où il ne reste rien est close |
| A un agent dans sa propre copie, et n'a rien livré | Son agent part avec elle et garde ses commits. Il doit être au repos |
| Est mêlée au travail de sa mission | Elle reste. volee donne la liste des commits faits depuis son début, et propose dans l'autre mission une action pour les reprendre |

Aucune branche ne change, et aucun commit n'est perdu. Une action terminée reste où elle est.

## Une branche par projet

Une mission crée une branche dans chaque projet qu'elle touche, nommée `mission/` suivi du nom de la
mission. Aucun worker lancé par la mission ne travaille dans votre propre dossier. Dans chaque projet, le premier
travaille dans la copie que volee crée pour la mission, directement sur sa branche. Chacun des autres reçoit une copie
à lui, et **livre** : il apporte ses commits dans cette branche, morceau par morceau. Quand deux d'entre eux modifient le
même fichier, volee les prévient tous les deux. [Qui règle le conflit](when-changes-conflict.md#entre-deux-workers-dune-mission)

![Dans l'arbre, la mission start-guide a deux actions en cours, et deux agents au travail. La touche plus ouvre la mission : ce qui est demandé, puis ses deux actions. Plus tard, la même vue dit qu'un agent se repose et que l'autre a fini : chaque action dit ce que son agent a fait, et la ligne du haut compte un travail à relire. La touche moins revient à l'arbre, où les trois cartes ont une coche.](../../../../../public/films/deliver.webp)
*Deux agents livrent dans la branche de la mission, et il reste un seul changement à lire. Une vingtaine de secondes sont coupées. Ce sont de vrais agents, dans le mode auto de Claude Code, dans un projet d'essai où quelques commandes étaient autorisées d'avance.*

**Pour livrer, un agent lance deux commandes** que volee lui demande : `git rebase` sur la branche de la mission, puis
`volee deliver`. Dans le mode auto de Claude Code, il arrive que Claude Code lui refuse la première : *Permission for
this action was denied by the Claude Code auto mode classifier* (cette action a été refusée par le mode auto de Claude
Code). L'agent vous pose alors une question, et **rien n'est livré tant que vous n'avez pas répondu**. [Répondre à un
agent](answer-an-agent.md)

<!-- to try: what the agent does after each answer to that question. -->

Vous avez donc **un seul changement à lire par projet**, que deux agents ou six y aient travaillé. Il
est dans To review (`R`) quand tout le monde a fini. [Lire un travail et le
fusionner](read-and-merge.md)

Tant que vous n'avez pas fusionné, votre propre branche ne change pas.

## Préparer une version

C'est facultatif. Si votre projet numérote ses versions avec des étiquettes git, comme `v1.4.0`, volee peut réunir
au même endroit tout ce qu'il faut corriger pour la prochaine :

```sh
volee fix web \
  "Le menu reste ouvert sur un téléphone"
```

La première fois, cette commande ouvre la mission de la prochaine version, `web-1.4.1`. Ensuite, chaque
`volee fix` y ajoute une action. Vous pouvez lancer cette commande, et un agent qui trouve un
problème en chemin le peut aussi.

**La publication est la dernière action, et elle ne démarre jamais d'elle-même.** `V` (`maj` et `v`) sur
la mission montre le numéro, que vous pouvez changer, puis `release` (publier), qui demande votre `y`. Ce
choix est proposé quand il ne reste rien à faire et qu'aucun test n'a échoué. Si volee n'a pas vu les
tests réussir, il vous le dit avant que vous confirmiez.

**L'écran affiche *tests not known* (résultat des tests inconnu) ?** volee ne se fie qu'à une commande simple
qui lance tous les tests, comme `npm test`, après le dernier changement. Avec `npm test | tail`, ou une partie
des tests seulement, il ne peut pas savoir. Demandez à l'agent de tous les relancer, avec la commande simple.

L'agent pousse ensuite les commits, pose l'étiquette et publie. Sa consigne est de demander votre accord
avant chacune de ces opérations. **volee vérifie qui a lancé la publication, mais pas que l'agent vous a demandé votre accord.** Un
lead peut aussi en lancer une, et si vous [le laissez répondre pour
vous](work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous), son oui à l'agent vaut le vôtre.

## Clore la mission

`espace`, `a`, `c` la clôt. La fenêtre dit d'abord ce qui sera arrêté, supprimé ou gardé.
Le coordinateur ne peut pas clore sa mission, et un lead ne doit le faire que si vous le demandez.
[Ranger](tidy-up.md#clore-une-mission)

volee peut aussi proposer de clore une mission finie, ou la clore de lui-même si vous le choisissez.
[Les bonnes pratiques](good-practice.md#une-mission-finie)

## Quand tout ne se passe pas comme prévu

**Le coordinateur ne dit rien.** Il est au repos pendant que ses workers travaillent : volee le réveille
quand l'un d'eux a fini. Ouvrez-le avec `↵` pour lire ce qu'il a dit en dernier.

**Une mission dit `! stuck`** (coincée). Son agent a dit en dernier qu'il est coincé. La mission n'est pas comptée
comme un travail fini, tant qu'une action suivante n'est pas faite. Ouvrez l'agent pour lire ce qu'il a essayé.

**Une action dit `no result yet`** (pas encore de résultat). Son agent a fini son tour sans compte rendu. Ses
commits sont là : lisez-les, ou écrivez à l'agent avec `w`.

**Une action dit `not received`** (pas reçue). Elle n'est pas arrivée jusqu'à l'agent. `s` sur cette action la
renvoie.

**Deux agents s'attendent l'un l'autre.** Dites-le au coordinateur, avec `w` : c'est à lui de trancher.

**Un agent échoue deux fois sur la même chose.** Sa consigne est de s'arrêter et de le dire, et l'agent au-dessus
de lui décide. volee peut [vous le dire aussi](good-practice.md#un-agent-coincé).

**Une action n'a personne pour la faire.** Messages la montre sous `NOBODY DOES IT` (personne ne la fait).
[Ce que vous pouvez faire](answer-an-agent.md)

**Le coordinateur est devenu lourd, ou un agent a laissé du travail.** volee peut donner à la mission [un
coordinateur neuf](good-practice.md#un-lead-devenu-lourd), et passer [le travail qui
reste](good-practice.md#le-travail-qui-reste) à une autre mission. Ce sont deux choix.

**Un worker demande s'il doit livrer.** Claude Code lui a refusé une commande que volee demande : [rien n'est livré tant
que vous n'avez pas répondu](#une-branche-par-projet).

## Ensuite

[Lire un travail et le fusionner](read-and-merge.md), une fois qu'il est prêt.

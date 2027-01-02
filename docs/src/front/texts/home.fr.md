<!-- La page d'accueil en français, dans le même ordre que home.en.md. Chaque affirmation
     se lit dans le code, une décision ou le CHANGELOG. Les mots de l'interface restent en anglais, tels qu'à l'écran. -->

# volee, la tour de contrôle de vos agents de code

volee est un orchestrateur d'agents de code pour votre terminal. Il montre quel agent a besoin de
vous, réunit ce qui attend votre réponse, et vérifie avant de fusionner un travail. Chaque agent que volee
lance travaille dans sa propre copie de votre projet, et vous pouvez l'ouvrir et lui parler quand vous
voulez.

*Libre et open source. macOS et Linux. L'interface est en anglais.*

Agent pris en charge aujourd'hui : Claude Code.

volee est en bêta : il sert pour de vrai tous les jours, mais rien n'est définitif. [Ce que cela veut dire](what-volee-is.md#volee-est-en-bêta)

Boutons : **Jouer la démo** · **Installer**

## Voyez-le à l'œuvre

### 1. Un agent vous attend

Le rouge vous le dit : `search-spike` a une question depuis 4 minutes. Vous pouvez l'ouvrir et
répondre là, comme pour n'importe quel agent. Les autres continuent, et votre silence n'autorise
rien.

### 2. Vous parlez à un agent

Vous pouvez parler à tout moment à un agent que volee a lancé : `refunds-web` travaille et ne vous
attend pas. `↵` ouvre sa conversation : vous pouvez la lire. `i` permet de lui écrire, et il s'occupe de votre
demande. `ctrl+q` arrête d'écrire, `esc` revient à l'arbre.

### 3. Vous voyez tout ce qui vous attend

`M` ouvre Messages. Messages réunit au même endroit ce qui attend votre réponse, de tous les agents.
Vous pouvez répondre ici, ou dans la conversation. Pour `search-spike`, `1` choisit et `↵` envoie.
Pendant cinq secondes, `u` reprend votre réponse. Ensuite, il continue, avec votre réponse.

### 4. Vous donnez votre avis

`refunds-web`, celui à qui vous avez parlé, voudrait savoir quels mots vous préférez sur son
bouton. Il est en jaune : il n'est pas bloqué, donc rien ne prend de retard. Choisissez, ou écrivez vos propres mots. Un avis n'est
jamais une autorisation.

### 5. Vous lisez le changement

`docs-fix` a fini. `R` ouvre To review (à relire) : ce que vous avez demandé, ce qu'il dit avoir
fait et ce que volee a vérifié. `↵` ouvre la fenêtre de relecture : les fichiers, et le changement
à côté. Rien n'est encore dans `main`. Quelque chose ne va pas ? `f` demande une correction.

### 6. Vous fusionnez

`d` finit la relecture là où vous lisez : `2` dit que vous n'avez rien à signaler et demande la
fusion. volee montre le commit exact, où il va et son risque : faible, car il n'a touché qu'à la
documentation. `y` le fusionne, `esc` ne change rien. Si la branche a bougé depuis, volee
refuse. La branche reste, et le journal garde la trace.

## Le problème

Un agent, c'est facile à suivre. Avec quatre, dans trois projets, vous passez d'un terminal
à l'autre. L'un attend depuis dix minutes que vous répondiez à sa question. Un autre a
fini, et vous ne savez pas ce qu'il a changé. Les deux derniers modifient peut-être le même
fichier.

Les agents écrivent vite. Ce qui manque, c'est votre attention. volee répond à trois
questions, à tout moment :

- **Qui m'attend ?** Avec son nom et depuis quand.
- **Qu'est-ce qui est fini ?** Avec ce qui a changé et ce qui reste à faire.
- **Qui travaille sur quoi ?** Et pour qui.

## Les bonnes pratiques, suivies pour vous

Dès que plusieurs agents travaillent pour vous, quelques règles épargnent votre temps et votre quota. La
plupart sont dans la documentation de Claude Code. volee s'en occupe pour vous : il propose, ou il fait là où vous l'avez choisi, et chacune
se désactive.

| Sans volee | Avec volee |
| --- | --- |
| Quand un agent travaille pour un autre, chaque message qu'il envoie fait renvoyer à l'autre toute sa conversation, et cela compte dans votre quota | Là où vous l'avez choisi, un message qui ne demande rien attend que l'autre agent reprenne la main de toute façon |
| Le plus gros modèle pour toutes les tâches, ou un modèle changé en cours de route | Un modèle et un effort proposés quand vous lancez un agent, d'après les mots de sa tâche. Le vôtre l'emporte toujours |
| Deux agents modifient le même fichier, et vous l'apprenez à la fusion | Chaque agent a sa propre copie du projet. volee le dit quand vous en lancez un sur un fichier qu'un autre a déjà, et prévient les deux quand il le voit plus tard |
| Un agent essaie une troisième voie, puis une quatrième, sans rien dire | Les consignes que volee donne à un agent avec sa tâche lui disent de s'arrêter après deux essais ratés et de le dire. volee propose alors de confier cette tâche à un agent neuf |
| Un agent qui dirige les autres pendant des jours renvoie des jours de conversation chaque fois qu'il reprend la main | volee lui propose une conversation neuve, qui part de ce qui a été décidé. L'ancienne est gardée, et vous pouvez y revenir |

[Chaque pratique, et comment la désactiver](guides/good-practice.md). [Comment nous avons mesuré, et ce
qui va contre volee](project/how-we-measured.md).

## Il trouve vos projets, vous choisissez

1. volee regarde quels outils sont là, et où une IA a déjà travaillé.
2. Si vous voulez, une IA complète la liste. Elle n'a aucun outil pour modifier un fichier.
3. Vous validez chaque projet. Rien n'est ajouté avant.

[Le premier démarrage, écran par écran](start/first-start.md)

## Votre façon de travailler

**Lancez vos agents comme aujourd'hui, et volee montre qui a besoin de vous.** Vous pouvez en rester
là. Le reste est là si vous le voulez, et rien n'est une étape à atteindre.
Lead, coordinateur, worker : chacun est un agent, la même session Claude Code. Seul son rôle change : ce qui lui est demandé.

- **Une seule tâche.** Vous parlez à un agent, comme aujourd'hui.
- **Plusieurs tâches sans lien.** Chacune peut avoir son **worker**, un agent qui fait une seule tâche, dans sa propre copie du projet,
  pour qu'ils ne se gênent pas.
- **Une seule mission, sans lead.** Un objectif trop gros pour un seul agent, ou sur plusieurs projets :
  vous ouvrez la mission vous-même, et son **coordinateur** la partage entre des workers.
- **Plusieurs objectifs.** Un **lead** suit toutes vos missions à la fois : un agent à qui vous parlez, qui
  les ouvre pour vous et vous tient au courant. Lui-même ne code pas.

Quel que soit votre choix, une demande d'autorisation vous arrive directement, et vous pouvez écrire à
n'importe quel agent. [Ce que vous pouvez ajouter, et ce dont vous pouvez vous
passer](guides/your-way.md)

Pourquoi répartir le travail ? Chaque agent ne garde en tête que sa tâche, et le lead suit l'ensemble d'après de
courts comptes rendus. Cela consomme aussi davantage de votre quota, et une petite tâche se fait mieux avec un seul agent :
[une journée avec un lead, du souhait à la fusion](guides/work-with-a-lead.md).

## Un travail, d'une phrase à sa fusion

Les écrans sont ceux de volee 0.34.0, dans un projet inventé. L'agent est joué par un script : aucun modèle d'IA n'a tourné. La bande au-dessus de l'écran ne fait pas partie de volee : elle dit l'étape et ses touches.

1. **Lancez un travail** : `espace`, `a`, `w`, votre phrase, `tab`, `→` pour choisir le projet, `↵`. volee montre la commande, puis la lance. Dès que vous avez un lead, vous lui dites la même phrase et c'est lui qui ouvre la mission : les deux donnent la même mission.
2. **L'agent travaille** : `esc` quitte sa conversation, que volee ouvre après un lancement. Sa carte dit ce qu'il fait.
3. **Il demande, vous répondez** : `M`, puis `1` et `↵`.
4. **Son travail est fini** : `esc`, puis `R` ouvre To review.
5. **Lisez le changement** : `d`, puis `tab` d'un fichier à l'autre.
6. **Écrivez une remarque sur une ligne** : `j` pour descendre jusqu'à la ligne, `c`, votre remarque, `↵`, puis `d`, `↵` et `↵` pour l'envoyer.
7. **Il corrige, vous fusionnez** : `esc`, `R`, puis `m`, `m` et `y`.

## Une mission, une branche

Quand vous confiez un travail depuis volee, il entre dans une **mission** : un résultat que vous
voulez obtenir. Tapez `espace`, `a`, `w` et décrivez-le : volee montre la commande qu'il va lancer, puis démarre un agent sur une copie
séparée de votre projet.

Avec un lead, vous le lui dites à lui, et il ouvre la mission : la même.

Pour un travail plus grand, le lead, ou vous avec `espace`, `a`, `m`, peut le partager entre plusieurs agents. Quel que
soit leur nombre, une mission a **une seule branche par dépôt**. Le premier agent y travaille
directement, les autres y livrent leur travail. Quand deux changements se
croisent, c'est le deuxième agent à livrer qui règle le conflit, pas vous. Une fois que tous
ont fini, vous lisez un seul changement par dépôt et vous le fusionnez une seule fois.

## Une question, ou juste votre avis

**Un agent bloqué**, `◉` rouge, ne peut pas continuer sans vous. Il passe avant tout le reste,
et une question déclenche aussi un son. Répondez dans sa conversation, ou dans Messages, qui
les réunit toutes : la première réponse compte. Votre silence ne vaut jamais accord.

**Un agent qui voudrait votre avis**, `◐` jaune, continue de travailler. Il peut vous montrer
une page, une image ou un fichier. Il passe après ceux qui sont bloqués et ne sonne que si
vous le voulez. Là aussi, vous pouvez simplement le lui dire.

## Avant de fusionner ou d'effacer

- **Vous fusionnez ce que vous avez lu.** Si la branche a bougé depuis, volee refuse.
- **Pas de fusion automatique**, sauf si vous l'activez, projet par projet, et jamais pour un
  changement que vos règles classent à haut risque.
- **Pas d'effacement forcé.** La copie du projet où travaille un agent reste tant qu'elle
  contient du travail sans commit, ou un agent. Les fichiers que git ignore la gardent aussi,
  sauf si vous acceptez de les perdre ou si une compilation les refait.
- **Pas de `git push`** de la part de volee.

**Les limites.** volee n'est pas un bac à sable : un agent peut faire tout ce que ses propres
autorisations permettent, et dans un mode qui les accorde sans demander, comme `auto` dans
Claude Code, volee ne voit passer aucune demande. Un « lead », un agent que vous mettez à la
tête des autres, peut fusionner leur travail : il a pour consigne de ne le faire que si vous le
demandez. [Est-ce sans danger ?](security.md) dit tout.

## Réglez-le à votre goût

`,` ouvre les réglages. Vous choisissez ce qui vous appelle : quels sons, une notification, un
rappel, des heures de silence. Ce qui décide à votre place ou utilise votre quota : la
relecture automatique, et si un lead peut répondre aux questions pour vous. Et l'apparence :
le thème, les animations. Un changement s'applique tout de suite. `tab` passe aux [bonnes
pratiques](guides/good-practice.md), et `S` ouvre les réglages de l'agent sélectionné : son modèle, son niveau d'effort,
son mode d'autorisation.

Vous préférez un fichier ? `config.lua` dit les mêmes choses. Ce que vous choisissez dans volee l'emporte
sur sa ligne, et volee ne touche plus à ce fichier une fois qu'il existe :

```lua
-- ~/.config/volee/config.lua
return {
  repos = {
    api = { path = "~/code/api", base = "develop", merge = "squash" },
  },
  review = { auto = false },                 -- pas de relecture par IA sauf si vous la demandez
  sound  = { quiet_hours = "22:00-08:00" },
  lead   = { answers = false },              -- les questions vous attendent
}
```

## Avec quoi il marche

| Agent | Ce qui marche |
| --- | --- |
| **Claude Code** 2.1.330 ou plus récent | Tout ce qui est sur cette page. [Ce que volee fait avec lui](agents.md#claude-code) |

| Terminal | Ce qui marche |
| --- | --- |
| **N'importe quel terminal** | Tout ce qui est sur cette page. Un agent lancé depuis volee s'ouvre dans volee. Si vous l'avez lancé vous-même dans une autre fenêtre, vous voyez son état, `w` lui écrit, et vous pouvez lui répondre depuis Messages ; pour ouvrir aussi sa conversation, [passez-le d'abord en arrière-plan](agents.md#larrière-plan) |
| **Rex, tmux, tuios, herdr** | Vous lisez aussi les agents qui tournent dans leurs panneaux, vous leur écrivez, et `p` vous y emmène |
| **Zellij** | Comme n'importe quel terminal : volee ne peut pas vous emmener à un panneau |

| Votre projet | Ce qui marche |
| --- | --- |
| **Sur GitHub** | Tout ce qui est sur cette page. volee fusionne la pull request ouverte avec `gh`, la commande de GitHub |
| **Chez un autre hébergeur de code**, comme GitLab | Tout, sauf la fusion : vous la faites là-bas. [Ce qui change](code-hosts.md) |
| **Seulement sur votre machine** | Tout ce qui est sur cette page. La fusion se fait sur place, sans pull request |

## Quand vous vous éloignez

Après cinq minutes sans une touche, vos agents deviennent de petits oiseaux dans un grand
chêne : celui qui travaille tisse son nid, celui qui vous attend devient rose vif et appelle.
C'est juste pour le plaisir : n'importe quelle touche ramène votre écran, `b` les fait venir
quand vous voulez, et cela se désactive. [Les oiseaux, état par état](guides/birds.md)

## Installer

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

- **macOS**, Apple Silicon ou Intel.
- **Linux**, x86_64 ou ARM64, avec glibc 2.35 ou plus récent (Ubuntu 22.04, Debian 12).
- **git** 2.40 ou plus récent, et [votre agent](agents.md).
- `gh`, connecté, pour fusionner les projets qui sont sur GitHub. Chez [un autre hébergeur de
  code](code-hosts.md), vous fusionnez là-bas.

Pas de version Windows. Pour regarder avant de relier quoi que ce soit, `volee demo` ouvre la
vraie interface avec des agents inventés : il n'en lance aucun et ne coûte rien.

**Vous reliez votre agent une seule fois.** La première fois, `volee` regarde votre machine et
demande avant d'écrire quoi que ce soit. Si vous êtes d'accord, il ajoute ses propres lignes aux
réglages de votre agent. Ensuite, lancez vos agents comme d'habitude : ils apparaissent dans
volee. [Premiers pas](first-steps.md) va de là à votre première fusion.

## Questions

Qui fusionne, que devient un conflit, comment volee est testé : [d'autres questions](questions.md).

### Est-ce que ça envoie mon code quelque part ?

volee n'a ni serveur ni compte. Mais il lance `claude`, avec votre propre compte Claude. Le début de la tâche de
chaque agent part chez Anthropic, pour écrire la ligne qui dit à quoi sert l'agent. Un changement fini y part aussi
quand vous en demandez une relecture par IA ou une explication, ou à chaque travail fini si vous l'avez activé.
Sur une nouvelle installation, aucune ne démarre d'elle-même. Une installation d'avant la 0.31.0 garde la relecture
automatique activée. Un compte rendu, un message, votre avis ou l'action suivante y part aussi, quand volee le donne
à un agent au repos : de ceux-là, seuls les comptes rendus se désactivent. Les autres envois, plus haut, se désactivent tous.

### Est-ce que ça utilise mes tokens ?

Suivre vos agents : non. Ce qui utilise votre quota Claude : cette ligne sur chaque agent (un
appel court à un petit modèle), les relectures par IA et l'explication d'un changement, et l'aide d'une IA au premier démarrage
si vous l'acceptez. De plus, tout ce qui parvient à un agent au repos le fait repartir : un
message, le compte rendu d'un agent sous ses ordres, l'action suivante d'une mission.

### Faut-il tmux, ou un autre multiplexeur ?

Non. volee marche dans un terminal ordinaire. Si vous utilisez déjà Rex, tmux, tuios ou herdr,
il retrouve vos agents dans leurs panneaux.

### Que se passe-t-il si je ferme volee ?

Vos agents continuent. `q` ferme l'écran, et un petit programme reste en arrière-plan pour
suivre ce qui se passe. S'il s'arrête aussi, vos agents posent leurs questions dans leur
propre terminal, comme si volee n'existait pas.

### Puis-je tout enlever ?

Oui. `volee agents remove` retire ses lignes des réglages de votre agent et laisse les vôtres.
Il reste ensuite à supprimer le programme et deux dossiers. Vos projets, vos branches et les
copies où les agents ont travaillé restent. [Les commandes](security.md#tout-enlever).

### Dois-je changer ma façon de travailler ?

Non. Lancez vos agents dans vos projets comme avant, et volee les montre. Les missions et les
leads sont là pour le jour où vous en voudrez.

### Un agent peut-il répondre à ma place ?

Jamais pour une autorisation. Pour une question, seulement un lead, seulement pour les agents
sous ses ordres, et seulement si vous l'avez permis : c'est désactivé au départ. volee vérifie
quel programme l'appelle. Cela arrête un agent qui va trop loin, pas un programme fait pour se
faire passer pour vous.

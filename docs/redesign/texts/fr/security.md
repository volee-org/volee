<!-- Page 6 de plan.md, en français. Mêmes faits que ../en/security.md, vrais pour
     la 0.26.0. À essayer avant de publier : ../to-try.md -->

# Est-ce sans danger ?

volee surveille des programmes qui modifient votre code. Avant de l'installer, vous
devez savoir ce qu'il fait sur votre machine. Cette page le dit, avec ses limites,
et vous donne à chaque fois un moyen de vérifier.

## En bref

| Votre question | Ce qui y répond | À l'installation |
| --- | --- | --- |
| Peut-il autoriser une commande sans moi ? | volee refuse qu'un agent réponde à une demande d'autorisation, et un silence ne vaut jamais un oui | Toujours |
| Peut-il fusionner sans moi ? | Par des règles que vous écrivez, pour des changements à faible risque, dans les projets que vous nommez | Désactivé |
| Un agent peut-il fusionner ? | Seulement un « lead », une session que vous avez mise à la tête des autres, et seulement le travail fait sous ses ordres | [Si vous avez un lead](#qui-peut-dire-oui) |
| Un projet peut-il assouplir mes règles ? | Les règles d'un projet peuvent seulement rendre volee plus strict, sauf si vous lui faites confiance | Pas de confiance |
| Quelqu'un sur le réseau peut-il l'atteindre ? | volee n'écoute que sur votre machine | Toujours |
| Envoie-t-il mon code quelque part ? | Pas lui-même. Mais il lance `claude`, `git` et `gh`, qui le font | [Voir la liste](#ce-qui-sort-de-votre-machine) |
| Arrête-t-il un agent qui dérape ? | **Non.** volee n'est pas un bac à sable | [Voir les limites](#ce-que-volee-ne-peut-pas-empêcher) |

## Ce qu'il lit

- **Ce que Claude Code lui signale** : vos demandes, les commandes et les fichiers
  de vos agents, le moment où ils démarrent, posent une question, s'arrêtent. Une
  fois Claude Code relié, cela vaut pour toutes les sessions de votre compte.
- **L'historique que Claude Code garde d'une session**, pour résumer un travail
  fini.
- **Vos projets**, avec votre propre `git` : branches, commits, changements.
- **Les pull requests**, avec votre propre `gh`. volee ne voit jamais votre jeton
  GitHub.
- **La liste des programmes ouverts**, pour savoir dans quel terminal se trouve un
  agent, et qui s'adresse à volee.
- **L'écran d'un agent**, seulement pendant que vous l'avez ouvert dans volee.

La première fois, volee cherche aussi vos projets : il parcourt votre dossier
personnel, sur quatre niveaux, et regarde les noms de dossiers et ce qui signale un
projet.

*Pour vérifier : `volee setup --detect` affiche ce que trouve ce premier regard, et
n'écrit rien.*

## Ce qu'il écrit

| Où | Quoi | Quand |
| --- | --- | --- |
| `~/.claude/settings.json` | Ses propres lignes, grâce auxquelles Claude Code le prévient. Le reste du fichier est gardé. Aucune copie de secours n'est faite | Quand vous lancez `volee agents setup`, ou dites oui la première fois |
| `~/.config/volee` | Vos réglages | Quand vous les choisissez |
| `~/.local/state/volee/daemon` | Sa mémoire : événements, décisions, messages | Pendant qu'il tourne |
| Vos projets | Des copies de travail pour les agents (des « worktrees » git, dans `.claude/worktrees`) et leurs branches | Quand vous, ou un de vos agents, en lancez un avec volee |

**Sa mémoire contient vos demandes et les commandes de vos agents, non chiffrées.**
Seul votre utilisateur peut ouvrir ce dossier. Les événements sont effacés au bout
de 14 jours ; un résumé de chaque session et la trace des décisions restent.

volee ne démarre avec votre ordinateur que si vous le demandez, par
`volee daemon install`.

*Pour vérifier : `volee agents setup --dry-run` dit ce qui serait écrit.
`ls -la ~/.local/state/volee/daemon` montre le dossier et qui peut l'ouvrir.*

## Ce qui sort de votre machine

volee n'a pas de serveur, pas de compte, ne mesure pas votre usage et ne cherche
pas de mise à jour. Mais il lance trois programmes qui, eux, vont sur le réseau
avec vos identifiants : `claude`, `gh` et `git`. Voici quand il les lance de
lui-même.

| Ce qui part | Vers qui | Quand | Pour l'arrêter |
| --- | --- | --- | --- |
| Le début de la tâche d'un agent (1 500 caractères au plus), pour écrire la ligne qui dit à quoi il sert | Anthropic, par `claude` | **Activé.** Une fois par agent, puis si sa tâche change | `descriptions = { model = false }` |
| Les changements d'un travail fini, pour une relecture par une IA | Anthropic, par `claude` | Quand vous la demandez. De lui-même aussi, sauf si vous n'avez pas coché ce choix la première fois, ou si vous l'avez coupé | `review = { auto = false }` |
| Les noms et emplacements de vos projets, et des fichiers comme leur README | Anthropic, par `claude` | Seulement si vous acceptez de l'aide la première fois | Dites non : vous faites la même chose à la main |
| Un compte rendu, un message ou la tâche suivante, à un agent au repos | Anthropic, par cet agent | Quand un agent sous ses ordres finit ou pose une question, ou quand vous lui écrivez | `reports = { wake = false }` garde les comptes rendus pour son prochain tour |
| Des questions sur vos pull requests | GitHub, par `gh` | Pendant que des agents travaillent sur des branches | Sans `gh`, il n'y en a pas |
| Un `git fetch` d'`origin`, et la liste de ses étiquettes | L'hébergeur de votre projet, par `git` | Avant que volee lance un agent, et pendant qu'une mission prépare une version | Pas de réglage |

Ces réglages vont dans `~/.config/volee/config.lua` ; lancez ensuite
`volee daemon stop`.

volee ne lance jamais `git push`. Un agent le peut, comme dans toute session Claude
Code. Et fusionner une pull request la modifie bien sûr sur GitHub.

volee écoute sur `127.0.0.1`, une adresse que les autres machines ne peuvent pas
atteindre, et exige un secret rangé dans un fichier que vous seul pouvez lire.

*Pour vérifier : pendant que volee tourne, `lsof -nP -iTCP -sTCP:LISTEN | grep volee`
montre l'adresse sur laquelle il écoute.*

## Ce qu'il ne fait jamais, et les exceptions

- **Il ne lance jamais un nouvel agent de sa propre initiative.** C'est vous, ou un
  de vos agents avec la commande de volee. Exception : il peut réveiller un agent
  qui existe déjà, pour lui donner un message, un compte rendu ou sa tâche suivante.
- **Il ne tape jamais rien dans un agent.** Exception : vos propres touches, quand
  vous avez ouvert l'écran de cet agent.
- **Il n'exécute jamais une commande qu'il propose.** Il l'écrit dans un terminal ;
  c'est vous qui appuyez sur Entrée.
- **Il ne lance jamais les commandes de préparation d'un projet sans votre oui.** Une
  nouvelle copie d'un projet en a souvent besoin, par exemple pour installer ses
  paquets. volee vous montre les commandes exactes ; tant que vous n'avez pas dit
  oui, elles ne tournent pas et l'agent démarre sans elles. Votre oui vaut pour ces
  commandes, et pour les fichiers que volee connaît et qui changent ce qu'elles
  font, comme la liste des paquets. Si l'un d'eux change, il redemande. Cette liste
  de fichiers ne peut pas être complète : ne dites oui que pour un projet en qui
  vous avez confiance.
- **Il ne supprime jamais de force la copie de travail d'un agent.** Un changement
  non enregistré dans git, un fichier que git ne connaît pas, un programme encore
  dedans : elle reste. Vous seul pouvez accepter de perdre des fichiers que git
  ignore.
- **Il ne supprime jamais une branche sur GitHub.** Sur votre machine, il en
  supprime une dans deux cas : à la clôture d'une mission, une branche qu'il a
  créée et dont il a prouvé que le travail est bien arrivé dans la branche de base ;
  ou une branche qu'il venait de créer et que personne n'a utilisée. Dans le premier
  cas, il note la commande qui la fait revenir.
- **Il ne tue jamais un agent.** Il lui demande de s'arrêter : quand vous le
  confirmez, quand une mission est close, ou quand l'agent au-dessus de lui dit que
  son travail est livré.
- **Il ne fusionne jamais de lui-même un changement à haut risque**, quoi que
  disent vos règles.

## Qui peut dire oui

volee regarde quel programme s'adresse à lui. Un agent qui utilise ses commandes est
reconnu comme un agent ; en cas de doute, volee ne le prend pas pour vous.

| | Vous | Un « lead », la session à qui vous laissez répartir le travail | Un autre agent |
| --- | --- | --- | --- |
| Autoriser une commande | Oui | Non | Non |
| Répondre à la question d'un autre agent | Oui | Seulement si vous l'activez, et pour les agents sous ses ordres | Non |
| Fusionner | Oui | Le travail fait sous ses ordres, si les derniers tests et contrôles n'ont pas échoué | Non |
| Arrêter un agent dont le travail est livré, et ranger sa copie | Oui | Un agent sous ses ordres | Seulement le coordinateur de sa mission |
| Clore une mission | Oui | Une mission sous ses ordres, ou qu'aucun autre lead ne suit | Non |
| Lancer un agent | Oui | Oui | **Oui** |

Un lead a pour consigne de ne fusionner, ou de ne clore, que si vous le lui demandez.
volee ne peut pas vérifier que vous l'avez fait : il note qui a fusionné. Si vous ne
voulez pas de cela, n'ayez pas de lead : volee marche sans.

Vous n'êtes pas tenu aux règles du lead : volee vous montre un contrôle en échec, et
vous laisse fusionner.

**Si vous ne répondez pas**, rien n'est décidé. volee garde une demande
d'autorisation une heure, et une question un jour. Pendant tout ce temps, Claude Code
affiche aussi sa propre fenêtre, et la garde ensuite. Si volee s'arrête ou tombe en
panne, c'est pareil : Claude Code demande dans son terminal, comme si volee n'était
pas là.

*Pour vérifier : quand un agent attend une autorisation, lancez `volee daemon stop`.
La demande est toujours dans le terminal de Claude Code.*

## Ce que volee ne peut pas empêcher

- **Un agent qui fait des dégâts avec ce qu'il a le droit de faire.** Ce sont les
  permissions de Claude Code qui en décident. Dans son mode `auto`, volee ne voit
  passer aucune demande d'autorisation.
- **Un programme fait pour tromper.** volee refuse à un agent ce qui sort de son rôle. Un
  programme qui tourne sous votre nom peut ouvrir un terminal semblable au vôtre, ou
  modifier les fichiers de volee.
- **Un agent qui contourne un refus.** Votre non arrête cette demande-là. L'agent
  peut essayer autre chose.
- **Une relecture qui laisse passer une erreur.** La relecture par l'IA est un avis.
  Le niveau de risque aussi : il suit des règles, il ne comprend pas votre code.
- **Une version falsifiée.** L'installeur vérifie que le fichier est arrivé entier,
  avec une empreinte qui vient du même endroit. Les versions ne sont pas signées.

volee est jeune (avant la 1.0), et seule sa dernière version reçoit les correctifs de
sécurité. Vous avez trouvé un problème ?
[Signalez-le en privé](https://github.com/volee-org/volee/security/advisories/new)
(en anglais).

## Ce que cela coûte

volee est gratuit et son code est ouvert. Il utilise **votre compte Claude** pour les
descriptions, les relectures et l'aide du premier démarrage, listées plus haut. Une
description est un appel court à un petit modèle. Une relecture coûte plus : elle lit
tout le changement. Pour n'en avoir aucune automatique :

```lua
-- ~/.config/volee/config.lua
return {
  descriptions = { model = false },
  review = { auto = false },
}
```

Si le fichier existe déjà, ajoutez-y ces deux lignes. Réveiller un agent le fait aussi
travailler, sur votre compte.

## Tout enlever

Dans cet ordre : la première commande a besoin que volee soit encore là.

```sh
volee agents remove          # ses lignes dans les réglages de Claude Code
volee daemon uninstall       # seulement si vous le faisiez démarrer avec l'ordinateur
volee daemon stop
rm ~/.local/bin/volee
rm -r ~/.config/volee ~/.local/state/volee/daemon
```

Si vous aviez relié un seul projet avec `--project`, lancez aussi, avant tout le
reste, `volee agents remove --project <son dossier>`.

L'installeur laisse encore quelques traces. Dans les fichiers de votre shell
(`.profile`, `.bashrc`, `.bash_profile`, `.bash_login`, `.zshrc` ou `.zshenv`),
effacez la ligne qui parle de `volee-cli`. Puis :

```sh
rm -r ~/.config/volee-cli
rm -f ~/.config/fish/conf.d/volee-cli.env.fish
```

**Ce qui reste, parce que c'est à vous :** vos projets, les copies où des agents ont
travaillé (`.claude/worktrees`) et leurs branches, les sessions de Claude Code, et les
agents encore ouverts.

*Pour vérifier : avant d'effacer le programme, `volee agents status` doit dire
`claude: found, missing`.*

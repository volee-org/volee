<!-- Page 6 de plan.md, en français. Mêmes faits que ../en/security.md, vrais pour
     la 0.27.0. À essayer avant de publier : ../to-try.md. Une exception à une
     promesse n'est jamais seulement dans un repli <details>. La phrase sur les
     dossiers jugés à leur nom change avec une version à venir : la suivante est prête
     dans ../../security-md-fixes.md -->

# Est-ce sans danger ?

Vous êtes pressé ? Lisez le tableau. Et vous pouvez toujours [tout
enlever](#tout-enlever). Cette page parle de volee avec Claude Code, l'agent qu'il prend en
charge aujourd'hui.

## En bref

| Votre question | La réponse |
| --- | --- |
| Peut-il autoriser une commande sans moi ? | **Non.** Un silence ne vaut jamais un oui, et volee refuse un agent qui essaie |
| Envoie-t-il mon code quelque part ? | **Oui, à Anthropic, avec votre propre compte Claude.** Sans qu'on le lui demande : le début de la tâche de chaque agent. Les changements eux-mêmes, si la relecture automatique est activée. Jamais à nous : volee n'a pas de serveur |
| Peut-il fusionner sans moi ? | **Pas si vous ne l'activez pas**, projet par projet. Ensuite, les changements à faible risque, ou plus si vos propres règles le disent ; jamais un changement classé à haut risque |
| Un agent peut-il fusionner ? | **Seulement un « lead »**, un agent que vous avez mis à la tête des autres, et seulement leur travail |
| Quelqu'un sur le réseau peut-il l'atteindre ? | **Non.** Il n'écoute que sur votre machine |
| Arrête-t-il un agent qui dérape ? | **Non.** volee n'est pas un bac à sable. Voir [ce qu'il ne peut pas empêcher](#ce-que-volee-ne-peut-pas-empêcher) |

**Si vous ne répondez pas, rien n'est décidé.** L'agent pose aussi la question
dans son propre terminal, et continue de la poser là si volee s'arrête ou tombe en
panne.

*Pour vérifier : quand un agent attend une autorisation, lancez `volee daemon stop`.
La demande est toujours dans le terminal de l'agent.*

## Ce qui sort de votre machine

volee n'a pas de compte, ne mesure pas votre usage et ne cherche pas de mise à jour.
Mais il lance trois programmes qui vont sur le réseau avec vos identifiants :
`claude`, `gh` et `git`.

| Ce qui part | Quand | Pour l'arrêter |
| --- | --- | --- |
| **Vers Anthropic :** le début de la tâche d'un agent, pour écrire la ligne qui dit à quoi il sert | **Activé.** Une fois par agent, puis si sa tâche change | `descriptions`, plus bas |
| **Vers Anthropic :** les changements d'un travail fini, pour une relecture par une IA | Quand vous la demandez. D'elle-même seulement si vous avez coché ce choix la première fois, ou si votre `config.lua` n'en dit rien | `review`, plus bas |
| **Vers Anthropic :** un compte rendu, un message ou la tâche suivante, à un agent au repos | Quand un agent sous ses ordres finit ou pose une question, ou quand quelqu'un lui écrit | `reports`, plus bas, pour les comptes rendus seulement |
| **Vers Anthropic :** les noms et emplacements de vos projets, et des fichiers comme leur README | Seulement si vous acceptez de l'aide la première fois | Dites non : vous faites la même chose à la main |
| **Vers GitHub :** des questions sur vos pull requests | Pendant que des agents travaillent sur des branches | Sans `gh`, il n'y en a pas |
| **Vers l'hébergeur de votre projet :** un `git fetch`, et la liste de ses étiquettes | Avant que volee lance un agent ; pendant qu'une mission prépare une version | Pas de réglage |

Tout ce qui part vers Anthropic compte dans votre quota Claude. Une description est un
appel court à un petit modèle ; une relecture lit tout le changement. Pour les couper,
mettez ceci dans `~/.config/volee/config.lua`, puis lancez `volee daemon stop` :

```lua
return {
  descriptions = { model = false },
  review = { auto = false },
  reports = { wake = false },
}
```

volee ne lance jamais `git push`. Vos agents le peuvent, comme ils le pourraient
sans volee.

## Ce qu'il lit et ce qu'il écrit

**Il lit** ce que vos agents lui signalent (vos demandes, leurs commandes et les fichiers
qu'ils touchent), l'historique que Claude Code garde d'une session finie, vos projets
avec `git`, et la liste des programmes ouverts. Il lit l'écran d'un agent seulement tant
que cet écran est ouvert dans volee.

**Il écrit :**

| Où | Quoi |
| --- | --- |
| `~/.claude/settings.json` | Ses propres lignes, quand vous le dites. Le reste est gardé. Il ne fait pas de copie de secours ; pour en avoir une : `cp ~/.claude/settings.json ~/.claude/settings.json.bak` |
| `~/.config/volee` | Vos réglages |
| `~/.local/state/volee/daemon` | Sa mémoire. **Elle contient vos demandes et les commandes de vos agents, non chiffrées.** Seul votre utilisateur peut l'ouvrir |
| `.claude/worktrees`, dans vos projets | Les copies où travaillent les agents, chacune avec sa branche |

**Vos secrets locaux peuvent arriver dans la copie d'un agent.** Elle reçoit des
fichiers que git ignore : ceux que votre projet liste dans `.worktreeinclude`, sans
question, et ceux que vous cochez, comme `.env.local`. L'agent peut les lire. volee
refuse ceux dont le **nom** évoque la production, une clé ou un certificat ; il ne
regarde pas le contenu.

<details><summary>Combien de temps il garde tout cela, et ce qu'il lit la première fois</summary>

Les événements sont effacés au bout de 14 jours. Un résumé de chaque session reste plus
longtemps, avec la première demande que vous y avez faite (8 000 caractères au plus).
Il part quand la session n'existe plus, sauf si volee l'avait lancée. La trace des
décisions reste.

La première fois, volee cherche vos projets : il parcourt votre dossier personnel, sur
quatre niveaux, et regarde les noms de dossiers et ce qui signale un projet.
`volee setup --detect` affiche ce qu'il trouve et n'écrit rien.

volee ne démarre avec votre ordinateur que si vous lancez `volee daemon install`.

</details>

*Pour vérifier : `volee agents setup --dry-run` dit ce qui serait écrit.*

## Ce que volee ne peut pas empêcher

- **Un agent qui fait des dégâts avec ce qu'il a le droit de faire.** Ce sont
  ses propres autorisations qui en décident. Dans un
  [mode](../en/agents.md#permission-modes) (en anglais) qui les accorde sans demander, comme
  `auto` dans Claude Code, volee ne voit passer aucune demande.
- **Un agent qui en lance d'autres.** N'importe quel agent peut en lancer un avec volee,
  et cela dépense votre quota. Aucun réglage ne l'empêche aujourd'hui.
- **Un agent qui contourne un refus.** Votre non arrête cette demande-là. Il peut essayer
  autre chose.
- **Un programme fait pour tromper.** S'il tourne sous votre nom, il peut se faire passer
  pour vous.
- **Une relecture qui laisse passer une erreur.** C'est un avis. Le niveau de risque
  aussi, qui suit des règles simples : la taille du changement, les fichiers touchés.
- **Une version falsifiée.** L'installeur vérifie que le fichier est arrivé entier. Les
  versions ne sont pas signées.

volee est jeune (avant la 1.0), et seule sa dernière version reçoit les correctifs de
sécurité. Vous avez trouvé un problème ?
[Signalez-le en privé](https://github.com/volee-org/volee/security/advisories/new) (en
anglais).

## Ce qu'il ne fait jamais, et les exceptions

- **Il ne lance pas de nouvel agent de sa propre initiative.** Il peut en réveiller un qui
  existe, et lance `claude` un court moment, sans ses outils d'édition, pour écrire une
  description ou une relecture.
- **Il ne tape jamais rien dans un agent.** Sauf vos propres touches, une fois que vous
  avez choisi d'écrire dans sa conversation. L'ouvrir, c'est seulement la lire.
- **Il n'exécute jamais une commande qu'il propose.** Il l'écrit ; vous appuyez sur
  Entrée.
- **Il ne prépare jamais un projet sans votre oui**, par exemple pour installer ses
  paquets. Vous acceptez des commandes exactes, pas tout ce qu'elles peuvent faire.
- **Il ne supprime jamais une copie de force.** Ce qui n'est pas enregistré dans git la
  retient. Les fichiers que git ignore aussi, sauf si vous acceptez de les perdre, ou s'ils
  sont dans un dossier dont le nom sert aux compilations, comme `build`, `out` ou `dist` :
  **volee se fie au nom**, n'y rangez donc rien à vous.
- **Il ne supprime jamais une branche sur GitHub.** Sur votre machine, il supprime les
  siennes : quand il est prouvé que leur travail est dans la base, la branche où vous
  fusionnez, ou quand personne ne s'en est servi.
- **Il ne tue jamais un agent.** Il lui demande de s'arrêter. Sans vous le demander,
  seulement une copie que Claude Code a démarrée par erreur. Clore une mission, ce qu'un
  lead peut faire aussi, demande également aux programmes laissés par ses agents de
  s'arrêter.

<details><summary>Le détail de ces promesses</summary>

**Préparer un projet.** volee vous montre les commandes exactes. Tant que vous n'avez pas
dit oui, elles ne tournent pas, et l'agent démarre sans elles. Si un des fichiers qu'il
sait capables de changer ce qu'elles font est modifié, comme la liste des paquets, il
redemande. Cette liste ne peut pas être complète : ne dites oui que pour un projet auquel
vous faites confiance.

**Supprimer une copie.** Un programme encore dedans la retient aussi. Un travail qui n'est
pas fusionné peut être mis de côté : la copie part, la branche reste.

**Supprimer une branche.** Quand vous clôturez une mission, volee supprime une branche
qu'il a créée si son travail est dans la base, et note la commande qui la fait revenir. Il
reprend aussi une branche qu'il venait de créer, si l'agent n'a jamais démarré.

**Arrêter un agent.** Quand vous le confirmez, quand sa mission est close, ou quand l'agent
au-dessus de lui dit que son travail est livré. Quand Claude Code démarre une copie d'une
session au lieu de la reprendre, volee arrête aussitôt cette copie. Les programmes laissés par une mission
reçoivent la demande un par un, et seulement ceux dont il est prouvé qu'ils viennent de
ses agents.

**Les règles d'un projet.** Sauf si vous dites que vous faites confiance à ce projet, elles
peuvent relever un risque, jamais l'abaisser, et jamais permettre une fusion. Elles peuvent
quand même sauter la relecture par l'IA, ou décider de ce qui compte comme un travail fini.

**Dans une mission.** Ce qu'un agent livre rejoint la branche de la mission sans qu'on vous
le demande. volee ne fait avancer votre branche de base que par une fusion.

**Un programme fait pour tromper.** Il peut ouvrir un terminal semblable au vôtre, ou
modifier les fichiers de volee. volee arrête un agent qui sort de son rôle, pas un
programme conçu pour tricher.

**Le réseau.** volee écoute sur `127.0.0.1`, et exige un secret rangé dans un fichier que
vous seul pouvez lire. Pendant que volee tourne,
`lsof -nP -iTCP -sTCP:LISTEN | grep volee` le montre.

</details>

## Qui peut dire oui

volee regarde quel programme s'adresse à lui. En cas de doute, il ne le prend pas pour
vous.

- **Autoriser une commande :** vous seul.
- **Fusionner :** vous, ou un lead pour le travail fait sous ses ordres. Il a pour consigne
  de ne le faire que si vous le demandez ; volee ne peut pas vérifier que vous l'avez
  demandé.
- **Lancer un agent :** vous, et n'importe quel agent.

Vous pouvez vous passer de lead. Le tableau complet :
[Travailler avec un lead](../en/work-with-a-lead.md) (en anglais).

## Tout enlever

Dans cet ordre : la première commande a besoin que volee soit encore là.

```sh
volee agents remove          # ses lignes dans les réglages de votre agent
volee daemon uninstall       # seulement si vous le faisiez démarrer avec l'ordinateur
volee daemon stop
rm ~/.local/bin/volee
rm -r ~/.config/volee ~/.local/state/volee/daemon
```

Si vous aviez relié un seul projet, lancez d'abord
`volee agents remove --project <son dossier>`. L'installeur laisse aussi une ligne dans les
fichiers de votre shell, et quelques petits fichiers :

<details><summary>Enlever ce que l'installeur a laissé</summary>

Dans `.profile`, `.bashrc`, `.bash_profile`, `.bash_login`, `.zshrc` ou `.zshenv`, effacez
la ligne qui parle de `volee-cli`. Puis :

```sh
rm -r ~/.config/volee-cli
rm -f ~/.config/fish/conf.d/volee-cli.env.fish
```

</details>

**Ce qui reste, parce que c'est à vous :** vos projets, les copies où des agents ont
travaillé et leurs branches, les sessions de vos agents, et les agents encore ouverts.

*Pour vérifier, avant les `rm` : `volee agents status` dit `claude: found, missing`.*

<!-- La page d'accueil en français, dans le même ordre que home.en.md. Preuves dans
     proofs.md. Les mots de l'interface restent en anglais, tels qu'à l'écran. -->

# Voyez lequel de vos agents a besoin de vous

volee réunit tous vos agents Claude Code sur un seul écran, dans votre terminal. Il nomme
celui qui vous attend, vous permet de lui répondre de là, et garde le travail fini jusqu'à
ce que vous l'ayez lu.

*Gratuit et ouvert. macOS et Linux. L'interface est en anglais.*

Boutons : **Jouer la démo** · **Installer**

## Le problème

Un agent, c'est facile à suivre. Avec quatre, dans trois projets, vous passez d'un terminal
à l'autre. L'un s'est arrêté il y a dix minutes pour vous poser une question. Un autre a
fini, et vous ne savez pas ce qu'il a changé. Les deux derniers modifient peut-être le même
fichier.

Les agents écrivent vite. Ce qui manque, c'est votre attention. volee répond à trois
questions, à tout moment :

- **Qui m'attend ?** Avec son nom, et depuis quand.
- **Qu'est-ce qui est fini ?** Avec ce qui a changé, et ce qui reste à faire.
- **Qui travaille sur quoi ?** Et pour qui.

## Comment ça marche

### 1. Reliez-le une fois

La première fois, volee regarde votre machine et demande avant d'écrire quoi que ce soit.
Si vous dites oui, il ajoute ses propres lignes aux réglages de Claude Code. Vous continuez
à lancer `claude` comme d'habitude : vos sessions apparaissent dans volee.

### 2. Répondez depuis un seul endroit

La ligne du haut nomme ceux qui attendent. `M` montre la demande en entier : la commande
qu'un agent veut lancer, ou sa question. Un chiffre choisit, `↵` envoie. Pendant cinq
secondes, `u` reprend votre réponse.

### 3. Lisez, puis fusionnez

Quand un agent a enregistré son travail dans un commit et s'arrête, volee montre son résumé,
les fichiers modifiés, le risque estimé et ce qui reste à faire. `d` ouvre les changements,
`f` demande une correction, `m` puis `y` fusionne.

## Une mission, une branche

Une mission, c'est une chose que vous voulez voir faite. Tapez `espace`, `a`, `w` et dites
laquelle : volee montre la commande qu'il va lancer, puis démarre un agent sur une copie
séparée de votre projet. Pour un travail plus grand, `espace`, `a`, `m` démarre un
coordinateur, qui le partage entre plusieurs agents, dans un ou plusieurs projets.

Quel que soit leur nombre, une mission a **une seule branche par dépôt**. Le premier agent y
travaille directement, les autres y livrent leur travail. Quand deux changements se
croisent, c'est le deuxième agent à livrer qui règle le conflit, pas vous. Une fois que tous
ont fini, vous lisez un seul changement par dépôt, et vous le fusionnez une seule fois.

## Une question, ou juste votre avis

**Un agent arrêté** ne peut pas continuer sans vous. Il est en rouge, marqué `◉`, et passe
avant tout le reste. Une question fait aussi entendre un son. Votre silence ne vaut jamais un
oui : si vous ne répondez pas, Claude Code continue de poser la question dans son propre
terminal.

**Un agent qui voudrait votre avis** continue de travailler. Il peut vous montrer une page,
une image ou un fichier, et demande ce que vous en pensez. Il est en jaune, marqué `◐`, passe
après ceux qui sont arrêtés, et ne sonne que si vous le voulez. Votre réponse lui parvient
sous forme de message. Un avis n'est jamais une autorisation de publier ou d'effacer.

## Avant de fusionner ou d'effacer

- **Vous fusionnez ce que vous avez lu.** Si la branche a bougé depuis, volee refuse.
- **Pas de fusion automatique**, sauf si vous l'activez, projet par projet, et jamais pour un
  changement que vos règles classent à haut risque.
- **Pas d'effacement forcé.** La copie du projet où travaille un agent reste tant qu'elle
  contient du travail sans commit, ou tant qu'un agent s'y trouve. Les fichiers que git
  ignore la gardent aussi, sauf si vous acceptez de les perdre ou si une compilation les
  refait.
- **Pas de `git push`** de la part de volee.

**Les limites.** volee n'est pas un bac à sable : un agent peut faire tout ce que Claude Code
lui permet. Dans son mode `auto`, Claude Code accorde lui-même les autorisations, et volee ne
les voit pas. Et un « lead », une session que vous mettez à la tête des autres, peut fusionner
leur travail : il a pour consigne de ne le faire que si vous le demandez. [Est-ce sans
danger ?](security.md) dit tout.

## Réglez-le à votre goût

`,` ouvre les réglages. Vous choisissez ce qui vous appelle : quels sons, une notification, un
rappel, des heures de silence. Ce qui décide à votre place ou utilise votre quota : la
relecture automatique, et si un lead peut répondre aux questions pour vous. Et l'apparence :
le thème, les animations. Un changement s'applique tout de suite. `tab` passe à l'agent
sélectionné : son modèle, son niveau d'effort, son mode de permission.

Vous préférez un fichier ? `config.lua` l'emporte toujours, et volee n'y touche plus une fois
qu'il existe :

```lua
-- ~/.config/volee/config.lua
return {
  repos = {
    api = { path = "~/code/api", base = "develop", merge = "squash" },
  },
  review = { auto = false },                 -- pas de relecture par IA sans vous
  sound  = { quiet_hours = "22:00-08:00" },
  lead   = { answers = false },              -- les questions vous attendent
}
```

## Avec quoi il marche

| Agent | Ce qui marche |
| --- | --- |
| **Claude Code** 2.1.330 ou plus récent | Tout ce qui est sur cette page |
| **Codex CLI, Gemini CLI** et les autres qui acceptent un serveur MCP | Ils peuvent vous poser une question ou demander votre avis, et lire votre réponse. volee ne les liste pas, ne les lance pas et ne voit pas leur travail |

| Terminal | Ce qui marche |
| --- | --- |
| **N'importe quel terminal** | Tout ce qui est sur cette page. Un agent lancé depuis volee s'ouvre dans volee. Si vous l'avez lancé vous-même dans une autre fenêtre, vous voyez son état et vous lui répondez ; pour lire son écran, passez-le en arrière-plan de Claude Code avec `←` |
| **Rex, tmux, tuios, herdr** | Vous lisez aussi les agents qui tournent dans leurs panneaux, vous leur écrivez, et `p` vous y emmène |
| **Zellij** | Comme n'importe quel terminal : volee ne sait pas encore vous emmener à un panneau |

## Quand vous vous éloignez

Après cinq minutes sans une touche, vos agents deviennent de petits oiseaux dans un grand
chêne : celui qui travaille tisse son nid, celui qui vous attend devient rouge et appelle.
C'est juste pour le plaisir : n'importe quelle touche ramène votre écran, `b` les fait venir
quand vous voulez, et cela se désactive.

## Installer

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

- **macOS**, Apple Silicon ou Intel.
- **Linux**, x86_64 ou ARM64, avec glibc 2.35 ou plus récent (Ubuntu 22.04, Debian 12).
- **Claude Code** 2.1.330 ou plus récent, et **git** 2.40 ou plus récent.
- Facultatif : `gh`, pour fusionner sur GitHub.

Pas de version Windows. Pour regarder avant de relier quoi que ce soit, `volee demo` ouvre la
vraie interface avec des agents inventés : il n'en lance aucun et ne coûte rien. Ensuite,
`volee` démarre pour de bon.

## Questions fréquentes

### Est-ce que ça envoie mon code quelque part ?

volee n'a ni serveur ni compte. Mais il lance Claude Code, avec votre propre compte Claude. Le
début de la tâche de chaque agent part chez Anthropic, pour écrire la ligne qui dit à quoi sert
l'agent. Un changement fini y part aussi quand vous demandez une relecture par IA, ou à chaque
fois si vous avez activé la relecture automatique. Les deux se coupent.

### Est-ce que ça coûte des tokens ?

Suivre vos agents : non. Ce qui utilise votre quota Claude : cette ligne sur chaque agent (un
appel court à un petit modèle), les relectures par IA, et l'aide d'une IA au premier démarrage
si vous l'acceptez. De plus, tout ce qui parvient à un agent au repos le fait repartir : un
message, le compte rendu d'un agent sous ses ordres, l'étape suivante d'une mission. Le premier
démarrage laisse la relecture automatique désactivée, sauf si vous la cochez. Si vous sautez
cette étape, elle est activée.

### Faut-il tmux, ou un autre multiplexeur ?

Non. volee marche dans un terminal ordinaire. Si vous utilisez déjà Rex, tmux, tuios ou herdr,
il retrouve vos agents dans leurs panneaux.

### Que se passe-t-il si je ferme volee ?

Vos agents continuent. `q` ferme l'écran, et un petit programme reste en arrière-plan pour
suivre ce qui se passe. S'il s'arrête aussi, Claude Code pose ses questions dans son propre
terminal, comme si volee n'existait pas.

### Puis-je tout enlever ?

Oui. `volee agents remove` retire ses lignes des réglages de Claude Code et laisse les vôtres.
Il reste ensuite à supprimer le programme et deux dossiers. Vos projets, vos branches et les
copies où les agents ont travaillé restent. [Les commandes](security.md#tout-enlever).

### Est-ce que ça marche avec une autre IA que Claude Code ?

Très peu. Une autre IA peut vous poser une question ou demander votre avis à travers volee. Elle
n'est ni listée, ni lancée, ni suivie.

### Dois-je changer ma façon de travailler ?

Non. Lancez `claude` dans vos projets comme avant, et volee montre ces sessions. Les missions et
les leads sont là pour le jour où vous en voudrez.

### Un agent peut-il répondre à ma place ?

Jamais pour une autorisation. Pour une question, seulement un lead, seulement pour les agents
sous ses ordres, et seulement si vous l'avez permis : c'est désactivé au départ. volee vérifie
quel programme l'appelle. Cela arrête un agent qui va trop loin, pas un programme fait pour se
faire passer pour vous.

## Un extrait de la documentation

> **Votre première réponse**
>
> `M` ouvre Messages sur la demande. Vous lisez la commande en entier, telle qu'elle est.
>
> `1` choisit *Allow, this time only* (autoriser cette fois seulement), `2` choisit *Deny*
> (refuser). Rien ne part tant que vous n'avez pas tapé `↵`. Vous avez ensuite cinq secondes :
> `u` reprend votre réponse.

Tiré de [Premiers pas](first-steps.md) : de l'installation à votre première fusion.

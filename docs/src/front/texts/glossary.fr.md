<!-- Les mots français du site : un seul pour chaque chose, le même sur l'accueil, dans la démo et
     dans la documentation. À lire avant d'écrire ou de corriger une page française. -->

# Les mots du site en français

## Comment on écrit

- Au « vous », en phrases courtes, comme on parlerait à quelqu'un. Une phrase qui sent la
  traduction est à réécrire, pas à polir.
- L'interface de volee est en anglais. Ce qui s'affiche garde ses mots exacts, et le français
  l'explique la première fois : *Merge it* (le fusionner). On ne traduit jamais un mot de l'écran, une
  commande, un réglage ou un nom de fichier.
- Dans un bloc de code, seuls les commentaires se traduisent.
- Une page française a les titres, les listes, les blocs de code et les liens de la page anglaise,
  dans le même ordre. Elle change dans le même commit qu'elle.
- « (en anglais) » suit un lien vers une page qui n'existe pas en français.
- On garde le sens de l'anglais, pas la forme de ses phrases.
- Pas de virgule avant « et » entre deux verbes qui ont le même sujet : « volee l'arrête et le relance ».
- Un titre se comprend seul, sans pronom : « Lancer un agent », pas « En lancer un ».
- On dit « vous » au lecteur, mais « tu » à l'agent dans les phrases à lui écrire : « pousse ta branche ».
- Ce que volee empêche et ce qu'on demande seulement à l'agent ne se disent pas pareil : « volee le lui
  refuse » pour le premier ; « c'est sa consigne, mais volee ne le vérifie pas » pour le second.
- Pas de tiret cadratin : deux-points, virgule ou parenthèses.

## Les mots

| En anglais | En français | À ne pas écrire |
| --- | --- | --- |
| agent | un agent | une IA, un bot |
| AI (another one that reads the work, or finds the projects) | une IA | |
| lead | un lead | un chef, un responsable |
| worker | un worker | un ouvrier, un exécutant |
| coordinator | un coordinateur | un coordinator |
| role | un rôle | |
| mission | une mission | |
| goal | un objectif ; un gros objectif | un but |
| action (of a mission) | une action | une étape |
| session | une session | |
| background (session) | en arrière-plan | en tâche de fond |
| at work, at rest | au travail, au repos | en cours, inactif |
| to end one's turn | finir son tour | s'arrêter |
| stopped (its session is closed) | arrêté | |
| to wait for you | vous attendre | être bloqué, sauf s'il l'est vraiment |
| permission (that an agent asks for) | une autorisation | une permission |
| permission mode | le mode d'autorisation | le mode de permission |
| without your yes | sans votre accord | sans votre oui |
| to allow, to deny | autoriser, refuser | approuver, rejeter |
| question | une question | |
| opinion | un avis | une opinion |
| decision | une décision | |
| finished work | un travail fini | un travail terminé |
| report | un compte rendu | un rapport |
| message | un message | |
| copy of the project, worktree | une copie du projet | un arbre de travail |
| base branch | la branche de base | |
| to merge | fusionner | merger |
| to push | pousser ; la première fois, pousser vers le dépôt distant | |
| to commit, a commit | faire un commit, un commit | commiter |
| pull request | une pull request | une demande de tirage |
| to deliver (in a mission) | livrer | |
| to close a mission | clore une mission | fermer, terminer, clôturer |
| to tidy up (what is finished) | ranger | nettoyer |
| to set aside, to put away (work kept for later) | mettre de côté | ranger |
| code host | l'hébergeur de code | la forge |
| automatic review | la relecture automatique | la revue |
| AI review | la relecture par IA | la revue, la relecture par l'IA, par une IA |
| reviewer (the AI that reads) | un relecteur | un réviseur |
| review session | la session de relecture | |
| finding (of the AI review) | une remarque ; « une remarque de l'IA » quand il faut la distinguer des vôtres | une trouvaille, un constat |
| explanation (of a change) | l'explication d'un changement | |
| diagram, drawing | un schéma ; un dessin pour ce que volee dessine lui-même, et le verbe dessiner | un diagramme |
| the flow (a path through the code) | le flux ; un chemin à travers le code | |
| backtick | une apostrophe inversée | un accent grave |
| a word the screen shows | tel que l'écran l'écrit, en italique ou en code, avec le français entre parenthèses à sa première mention : *only on a key* (seulement sur une touche) | le traduire seul |
| risk: low, medium, high | risque : faible, moyen, élevé ; un changement à faible risque, à haut risque | |
| diff | le diff | |
| settings | les réglages | la configuration, les paramètres |
| effort | le niveau d'effort | |
| quota | le quota | |
| rule | une règle | |
| daemon | le daemon | le démon |
| hook | un hook, expliqué à sa première apparition | un crochet |
| to connect (your agent to volee) | relier | connecter, brancher |
| signed in | connecté (à un compte) | |
| pane, tab, window | un panneau, un onglet, une fenêtre | un volet |
| multiplexer | un multiplexeur | |
| the control tower for your coding agents | la tour de contrôle de vos agents de code | une tour de contrôle pour |
| coding agent orchestrator | un orchestrateur d'agents de code | |
| plain terminal | un terminal ordinaire | |
| shell | le shell | |
| key; to press | une touche ; taper | presser |
| capital letter: `shift` | une majuscule : `maj` | |
| `space` | `espace` | |
| tick, untick | cocher, décocher | |
| to select | sélectionner | |
| sound, notification, reminder | un son, une notification, un rappel | |
| quiet hours | les heures de silence | |
| to start again, to resume | relancer, reprendre | redémarrer (réservé à l'ordinateur) |
| release, version | une version | une release |
| sandbox | un bac à sable | |
| on, off (a setting) | activé, désactivé | coupé, éteint |
| default | la valeur de départ ; au départ | la valeur par défaut |
| token | un token | un jeton |
| check (of a pull request, of a project) | une vérification | un contrôle |
| whole test run | une suite de tests entière | une série de tests |
| git tag | une étiquette | un tag |
| what it left open | ce qui reste à faire | ce qui reste ouvert |
| fix, fix request | une correction, une demande de correction | |
| guess (a wait volee only guessed) | une supposition | |
| to set aside a guess, an opinion (`x`) | mettre de côté | écarter |
| advice | un conseil | |
| fresh (conversation, agent, lead) | neuf : une conversation neuve, un agent neuf, un lead neuf | frais |
| stuck: what an agent or an action is when the agent says it cannot go on after two failed tries. The screen says `stuck` | coincé : un agent coincé, une action coincée, après deux essais ratés | bloqué |
| blocked: what is held because it waits on something else (you, an answer), and the state the birds call `blocked` | bloqué | coincé |
| helper (an agent inside a session) | un assistant | |
| subagent | un sous-agent : un assistant que Claude Code fait tourner dans la session d'un agent | |
| launched (what an agent started itself; the screen says `launched`) | lancé : ce qu'un agent a lancé, une chose lancée | |
| the rail | la liste de gauche | le rail |
| on their own (the screen says `ON THEIR OWN`) | seules : une session seule, sans rôle | isolées, autonomes |
| to read (a finished work) | lire ; « relire » seulement pour la fenêtre de relecture et To review (à relire) | |
| to hand over (an agent, to another mission) | passer à une autre mission | transmettre |
| filesystem monitor | un surveillant de fichiers | un moniteur |
| badge | une pastille | un badge |
| a command that hangs | une commande figée | bloquée, coincée |
| the agents under a lead | les agents sous lui, sous ses ordres | |
| next step (of an agent) | sa prochaine étape | sa prochaine action (une action est une ligne d'une mission) |
| the birds, the oak, the nest | les oiseaux, le chêne, le nid | |
| How to check | Pour vérifier | |
| You will see | Vous verrez | |
| Take it when, How to start it | À choisir quand, Pour le lancer | Prenez-le quand |

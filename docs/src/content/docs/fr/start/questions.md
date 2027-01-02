---
title: Questions
description: Les questions qu'on se pose d'abord, avec une réponse courte et un lien vers les détails.
---

## Est-ce Claude qui fusionne et supprime les dossiers ?

Non. Votre agent écrit le code et en fait des commits, dans sa propre copie du projet. volee le
fusionne et supprime les copies, après avoir contrôlé que rien ne sera perdu. Pour fusionner dans votre branche principale, il faut votre
accord, celui d'un [lead](../guides/roles.md) à qui vous l'avez demandé, ou vos règles de fusion automatique. Dans une mission, le [coordinateur](../guides/roles.md) peut faire partir un
[worker](../guides/roles.md), avec sa copie, quand tout son travail est livré.

Deux exceptions. Un agent a un terminal et pourrait lancer git lui-même : ce sont alors ses autorisations et votre hébergeur de code qui
vous protègent, pas volee. Et quand vous quittez une session avec `/exit`, Claude Code peut proposer de supprimer sa copie. [Qui fait quoi](../guides/who-does-what.md)

## volee utilise-t-il une IA pour fusionner et supprimer ?

Non. Fusionner, supprimer, contrôler et estimer le risque suivent des règles fixes. Il y a de l'IA dans vos agents, et dans trois
aides qui ne changent rien à votre projet : la relecture par IA, la ligne qui dit à quoi sert un agent, et le premier
démarrage. [Où il y a de l'IA](../guides/who-does-what.md#où-il-y-a-de-lia)

## Comment volee gère-t-il les conflits ?

Il n'en règle aucun. Dans une mission, volee prévient deux workers qu'ils modifient le même fichier, et le second à livrer règle
le conflit. Quand vous fusionnez, volee refuse, ne change rien et nomme les fichiers, ou donne la raison de votre hébergeur de code : vous demandez à l'agent de le régler.
[Quand deux changements se croisent](../guides/when-changes-conflict.md)

## Que font les tests, exactement ?

À chaque changement, de petits tests essaient chaque morceau du programme. Avant une version, des scripts se servent de volee comme vous, au clavier, avec de
vrais agents sur un compte d'essai, et la nouvelle version est comparée à la précédente. Une vraie fusion sur GitHub ne fait pas
partie de ces essais. [Comment volee est testé](../project/how-volee-is-tested.md)

## Est-ce que ça envoie mon code quelque part ?

volee n'a ni serveur ni compte. Mais il lance `claude`, avec votre propre compte Claude. Le début de la tâche de
chaque agent part chez Anthropic, pour écrire la ligne qui dit à quoi sert l'agent. Un changement fini y part aussi
quand vous en demandez une relecture par IA ou une explication, ou à chaque travail fini si vous l'avez activé.
Sur une nouvelle installation, aucune ne démarre d'elle-même. Une installation d'avant la 0.31.0 garde la relecture
automatique activée. Un compte rendu, un message, votre avis ou l'action suivante y part aussi, quand volee le donne
à un agent au repos : de ceux-là, seuls les comptes rendus se désactivent. Les autres envois, plus haut, se désactivent tous.

## Est-ce que ça utilise mes tokens ?

Suivre vos agents : non. Ce qui utilise votre quota Claude : cette ligne sur chaque agent (un
appel court à un petit modèle), les relectures par IA et l'explication d'un changement, et l'aide d'une IA au premier démarrage
si vous l'acceptez. De plus, tout ce qui parvient à un agent au repos le fait repartir : un
message, le compte rendu d'un agent sous ses ordres, l'action suivante d'une mission.

## Faut-il tmux, ou un autre multiplexeur ?

Non. volee marche dans un terminal ordinaire. Si vous utilisez déjà Rex, tmux, tuios ou herdr,
il retrouve vos agents dans leurs panneaux.

## Existe-t-il d'autres outils ?

Oui. Ce qui suit vient de leurs pages officielles, toutes en anglais, lues le 29 décembre 2026. Ils changent vite : regardez la page avant de choisir.

- **[La vue des agents de Claude Code](https://code.claude.com/docs/en/agent-view)** montre toutes vos sessions en arrière-plan sur un
  seul écran : ce qui tourne, ce qui a besoin de vous, ce qui est fini.
- **[Les équipes d'agents de Claude Code](https://code.claude.com/docs/en/agent-teams)** permettent à une session d'en diriger d'autres,
  qui se parlent aussi entre elles. Elles sont expérimentales, et désactivées tant que vous ne les activez pas.
- **[Conductor](https://www.conductor.build/)** est une application qui fait travailler une équipe d'agents dans le cloud, chacun dans son bac à sable.
- **[Paradev](https://paradev.com/)**, auparavant Superset, est une application open source qui fait travailler des agents côte à côte,
  chacun sur sa branche, sur votre machine ou dans le cloud.
- **[Agent Orchestrator](https://github.com/OrchestratorInc/agent-orchestrator)**, ou Orchestrator.inc, est une application de bureau
  open source : un agent principal organise le travail et lance un worker pour chaque morceau.
- **[Agent of Empires](https://github.com/agent-of-empires/agent-of-empires)** est un orchestrateur open source qui fait travailler des
  agents sur votre machine, au-dessus de tmux, et que vous utilisez depuis un terminal ou un navigateur.
- **[herdr](https://herdr.dev/)** héberge vos agents, qui continuent quand vous le fermez, sur une ou plusieurs machines. Il est open source, et
  existe en application ou en programme de terminal. volee a aussi [un adaptateur](../reference/multiplexers.md#herdr) pour le programme de terminal : vous pouvez utiliser les deux.
- **[La gestion des agents de GitHub](https://docs.github.com/en/copilot/concepts/agents/coding-agent/agent-management)**, annoncée sous
  le nom de *mission control*, lance, suit et guide des agents sur github.com.

**Un autre vous convient mieux si vous voulez :**

| Vous voulez | Regardez |
| --- | --- |
| Des agents dans le cloud | Conductor, Paradev, GitHub |
| Une application avec des fenêtres, plutôt qu'un terminal | Conductor, Paradev, Agent Orchestrator, herdr |
| Une autre IA que Claude Code | Tous, sauf les deux de Claude Code |
| Windows, sans WSL | Agent Orchestrator, herdr |
| Claude Code, sans rien installer de plus | Sa vue des agents |

**volee est fait pour** Claude Code sur macOS ou Linux, dans un terminal, quand vous voulez lire un travail avant qu'il soit fusionné.

## Que se passe-t-il si je ferme volee ?

Vos agents continuent. `q` ferme l'écran, et un petit programme reste en arrière-plan pour
suivre ce qui se passe. S'il s'arrête aussi, vos agents posent leurs questions dans leur
propre terminal, comme si volee n'existait pas.

## Puis-je tout enlever ?

Oui. `volee agents remove` retire ses lignes des réglages de votre agent et laisse les vôtres.
Il reste ensuite à supprimer le programme et deux dossiers. Vos projets, vos branches et les
copies où les agents ont travaillé restent. [Les commandes](security.md#tout-enlever).

## Dois-je changer ma façon de travailler ?

Non. Lancez vos agents dans vos projets comme avant, et volee les montre. Les missions et les
leads sont là pour le jour où vous en voudrez. [Ce que vous pouvez ajouter, et ce dont vous pouvez vous
passer](../guides/your-way.md).

## Un agent peut-il répondre à ma place ?

Jamais pour une autorisation. Pour une question, seulement un lead, seulement pour les agents
sous ses ordres, et seulement si vous l'avez permis : c'est désactivé au départ. volee vérifie
quel programme l'appelle. Cela arrête un agent qui va trop loin, pas un programme fait pour se
faire passer pour vous.

## Ensuite

[Installation](installation.md), ou [Premiers pas](first-steps.md).

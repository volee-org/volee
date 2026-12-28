---
title: Questions
description: Les questions qu'on se pose d'abord, avec une réponse courte et un lien vers les détails.
---

## Est-ce Claude qui fusionne et supprime les dossiers ?

Non. Votre agent écrit le code et en fait des commits, dans sa propre copie du projet. volee le
fusionne et supprime les copies, après avoir contrôlé que rien ne sera perdu. Pour fusionner dans votre branche principale, il faut votre
oui, celui d'un lead à qui vous l'avez demandé, ou vos règles de fusion automatique. Dans une mission, le coordinateur peut faire partir un
worker, avec sa copie, quand tout son travail est livré.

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

volee n'a ni serveur ni compte. Mais il lance `claude`, avec votre propre compte Claude. Le
début de la tâche de chaque agent part chez Anthropic, pour écrire la ligne qui dit à quoi sert
l'agent. Un changement fini y part aussi quand vous demandez une relecture par IA, ou à chaque
fois si la relecture automatique est activée : vous l'avez cochée au premier démarrage, ou vous
avez sauté cette étape. Les deux se coupent.

## Est-ce que ça coûte des tokens ?

Suivre vos agents : non. Ce qui utilise votre quota Claude : cette ligne sur chaque agent (un
appel court à un petit modèle), les relectures par IA, et l'aide d'une IA au premier démarrage
si vous l'acceptez. De plus, tout ce qui parvient à un agent au repos le fait repartir : un
message, le compte rendu d'un agent sous ses ordres, l'action suivante d'une mission. Le premier
démarrage laisse la relecture automatique désactivée, sauf si vous la cochez. Si vous sautez
cette étape, elle est activée.

## Faut-il tmux, ou un autre multiplexeur ?

Non. volee marche dans un terminal ordinaire. Si vous utilisez déjà Rex, tmux, tuios ou herdr,
il retrouve vos agents dans leurs panneaux.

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
leads sont là pour le jour où vous en voudrez.

## Un agent peut-il répondre à ma place ?

Jamais pour une autorisation. Pour une question, seulement un lead, seulement pour les agents
sous ses ordres, et seulement si vous l'avez permis : c'est désactivé au départ. volee vérifie
quel programme l'appelle. Cela arrête un agent qui va trop loin, pas un programme fait pour se
faire passer pour vous.

## Ensuite

[Installation](installation.md), ou [Premiers pas](first-steps.md).

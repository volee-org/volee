---
title: Le détail des promesses
description: Chaque promesse de volee sur vos agents, vos fichiers et vos branches, avec ses limites exactes.
---

[Est-ce sans danger ?](../start/security.md) dit ce que volee ne fait jamais. Voici chaque promesse
avec ses limites, pour quand vous voulez savoir exactement.

## Préparer un projet

volee vous montre les commandes exactes. Tant que vous n'avez pas dit oui, elles ne tournent pas, et
l'agent démarre sans elles. Si un des fichiers qu'il sait capables de changer ce qu'elles font est
modifié, comme la liste des paquets, il redemande. Cette liste ne peut pas être complète : ne dites
oui que pour un projet auquel vous faites confiance.

## Changer les réglages d'un agent

Claude Code prend un modèle, un effort ou un mode de permission au démarrage d'une session. volee
attend donc que l'agent soit au repos, l'arrête, puis le relance dans sa conversation. Ce qu'il
avait laissé tourner s'arrête aussi, comme un serveur : volee le nomme d'abord, et redemande un oui
si autre chose est apparu. Les mots tapés dans son invite et pas envoyés sont perdus. S'il ne
revient pas, volee remet ses anciens réglages, une fois, et dit pourquoi. Quand il ne peut pas
savoir si l'agent tourne, il ne lance rien et vous le dit.

## Supprimer une copie

Un programme encore dedans la retient aussi, comme un dossier que volee ne peut pas lire, ou un
autre dépôt à l'intérieur. Pour quelques dossiers où seul un outil écrit, comme `__pycache__`, le
nom suffit. Un travail qui n'est pas fusionné peut être mis de côté : la copie part, la branche
reste.

## Supprimer une branche

Quand vous clôturez une mission, volee supprime une branche qu'il a créée si son travail est dans la
base, et note la commande qui la fait revenir. Il reprend aussi une branche qu'il venait de créer,
si l'agent n'a jamais démarré.

## Arrêter un agent

volee demande à un agent de quitter :

- quand vous le confirmez ;
- quand sa mission est close, par vous ou par un lead ;
- quand l'agent au-dessus de lui dit que son travail est livré ;
- quand ses réglages changent, pour quelques secondes.

Quand Claude Code démarre une copie d'une session au lieu de la reprendre, volee arrête aussitôt
cette copie. Quand une mission est close, les programmes qu'elle a laissés reçoivent la demande un
par un, et seulement ceux dont il est prouvé qu'ils viennent de ses agents.

## Les règles d'un projet

Sauf si vous dites que vous faites confiance à ce projet, elles peuvent relever un risque, jamais
l'abaisser, et jamais permettre une fusion. Elles peuvent quand même sauter la relecture par l'IA,
ou décider de ce qui compte comme un travail fini.

## Dans une mission

Ce qu'un agent livre rejoint la branche de la mission sans qu'on vous le demande. volee ne fait
avancer votre branche de base que par une fusion.

## Ce qu'un agent vous montre

Quand il demande votre avis, il peut donner l'adresse d'une page, ou un fichier. volee ne l'ouvre
que si vous tapez `e`, et refuse une adresse faite pour ressembler à une autre.

## Un programme fait pour tromper

Il peut ouvrir un terminal semblable au vôtre, ou modifier les fichiers de volee, vos réglages
compris. volee arrête un agent qui sort de son rôle, pas un programme conçu pour tricher.

## Le réseau

volee écoute sur `127.0.0.1`, et exige un secret rangé dans un fichier que vous seul pouvez lire.
Pendant que volee tourne, `lsof -nP -iTCP -sTCP:LISTEN | grep volee` le montre.

## Ce qu'il garde, et combien de temps

Les événements sont effacés au bout de 14 jours. Un résumé de chaque session reste plus longtemps,
avec la première demande que vous y avez faite (8 000 caractères au plus). Il part quand la session
n'existe plus, sauf si volee l'avait lancée. La trace des décisions reste, avec ce que les agents
vous ont demandé.

La première fois, volee cherche vos projets : il parcourt votre dossier personnel, sur quatre
niveaux, et regarde les noms de dossiers et ce qui signale un projet. `volee setup --detect` affiche
ce qu'il trouve et n'écrit rien.

volee ne démarre avec votre ordinateur que si vous lancez `volee daemon install`.

Pour choisir ce que volee a le droit de faire : les [réglages](../../reference/settings.md) et les
[règles](../../reference/rules.md) (en anglais).

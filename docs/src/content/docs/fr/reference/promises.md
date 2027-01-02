---
title: Le détail des promesses
description: Chaque promesse de volee sur vos agents, vos fichiers et vos branches, avec ses limites exactes.
---

[Est-ce sans danger ?](../start/security.md) dit ce que volee ne fait jamais. Voici chaque promesse
et ses limites exactes.

## Préparer un projet

volee vous montre les commandes exactes et n'en lance aucune sans votre accord. En attendant, ce que fait
l'agent dépend de ce que vous avez déjà répondu :

- vous n'avez jamais accepté : l'agent démarre sans la préparation ;
- vous aviez accepté, et quelque chose a changé depuis : l'agent ne démarre pas. Il attend votre nouvel
  accord, ou que vous le lanciez sans préparation.

volee voit les changements des commandes et des fichiers dont il sait qu'ils changent ce qu'elles font,
comme la liste des paquets. Il ne peut pas les connaître tous : n'acceptez que pour un projet auquel vous
faites confiance.

## Changer les réglages d'un agent

Le modèle, le niveau d'effort et le mode d'autorisation d'une session Claude Code se fixent à son démarrage. volee
attend donc que l'agent soit au repos, l'arrête, puis le relance dans sa conversation. Les programmes
qu'il avait laissés tourner, un serveur par exemple, sont arrêtés aussi : volee en donne d'abord la liste,
et redemande votre accord si un autre est apparu. Ce qui était tapé et pas envoyé est perdu. Si l'agent ne
repart pas, volee remet ses anciens réglages, une seule fois, et dit pourquoi. S'il ne peut pas savoir
si l'agent tourne, il ne lance rien et vous le dit.

## Supprimer une copie

En plus des cas décrits dans [Ranger](../guides/tidy-up.md#quand-une-copie-reste), volee garde une copie si un programme y tourne encore, si elle contient un autre dépôt, ou s'il ne
peut pas lire un de ses dossiers. Quelques dossiers ne sont remplis que par un outil, comme
`__pycache__` : volee les reconnaît à leur nom seul et les supprime avec la copie. Un travail qui n'est pas
fusionné peut être mis de côté : la copie est supprimée, la branche reste.

## Supprimer une branche

Quand une mission est close, volee supprime une branche qu'il a créée si son travail est dans la
branche de base, et il note la commande qui la recrée. Quand un agent d'une mission est arrêté, sa propre branche est
supprimée aussi, si son travail est dans la branche de la mission. Si un autre agent a repris ce travail, sa copie et sa branche restent. Enfin, volee supprime une branche qu'il venait
de créer si l'agent n'a jamais démarré.

## Arrêter un agent

volee demande à un agent de se fermer :

- quand vous le confirmez ;
- quand sa mission est close, par vous ou par un [lead](../guides/roles.md) ;
- quand l'agent qui le dirige dit que son travail est livré ;
- quand ses réglages changent, le temps de le relancer.

Quand Claude Code démarre une copie d'une session au lieu de la reprendre, volee arrête aussitôt
cette copie. Quand une mission est close, ou qu'un agent est arrêté parce que son travail est livré, volee demande aussi
aux programmes laissés de s'arrêter, un par un, mais seulement s'il a la preuve qu'ils viennent de ces agents.

## Les règles d'un projet

Tant que vous n'avez pas dit que vous faites confiance à ce projet, ses règles peuvent relever un
risque, mais ni l'abaisser ni permettre une fusion. Deux choses restent entre leurs mains : elles peuvent
désactiver la relecture par IA pour ce projet et décider de ce qui compte comme un travail fini.

## Dans une mission

Ce qu'un [worker](../guides/roles.md) livre rejoint la branche de la mission sans qu'on vous le demande. volee ne fait
avancer votre branche de base que par une fusion.

## Ce qu'un agent vous montre

Quand il demande votre avis, il peut donner l'adresse d'une page ou un fichier. volee ne l'ouvre
que si vous tapez `e`, et il refuse une adresse faite pour ressembler à une autre.

## L'aide au premier démarrage

Seulement si vous l'acceptez, une session de Claude Code cherche vos projets. Depuis la 0.32.0, elle a quatre outils
et aucun serveur MCP, et un hook de volee juge chacun de ses appels d'outil avant que vos propres réglages soient lus.
Elle liste des dossiers, lit les fichiers qui décrivent un projet sous votre dossier personnel, et lance deux
commandes de volee. Tout le reste lui est refusé, et un hook qui échoue refuse.

- Elle voit quand même les noms de vos fichiers et dossiers, et elle lit ces fichiers en entier. Ce qu'elle lit part
  chez Anthropic.
- Des réglages imposés par une organisation peuvent désactiver les hooks.
- Elle n'a aucun outil pour modifier un fichier.
- `m` fait cette étape à la main, sans IA.

[Ce que peuvent faire les sessions d'IA de volee](../start/security.md#ce-que-peuvent-faire-les-sessions-dia-de-volee)

## La relecture par IA et l'explication

volee les lance quand vous le demandez, ou de lui-même à chaque travail fini, si vous l'avez activé : sur une
nouvelle installation, aucune des deux ne démarre d'elle-même. Depuis la 0.34.0, la session ne fait que lire : trois
outils, pas de shell, aucun outil qui écrit, aucun outil réseau, aucun outil d'un serveur MCP, aucun hook, et un
plafond sur son coût. Elle charge vos propres réglages Claude Code, jamais ceux de la copie qu'elle lit.

- Qu'elle ne puisse pas lire hors de la copie qu'elle relit, et qu'elle ne charge pas le `CLAUDE.md` de cette copie,
  est mesuré sur Claude Code 2.1.358. Aucune option de Claude Code ne le promet.
- Les serveurs MCP de votre compte sont listés à la session. Ils n'ont pas été appelés en deux essais.

[Ce qu'est la session, et ce qu'elle lit](settings.md#la-relecture-par-ia)

## Ce que git lance

Quand la configuration git d'un projet nomme elle-même un programme (un surveillant de fichiers, un filtre, une
commande ssh, un hook), git le lance quand volee lit l'état de ce projet, comme le fait tout git à cet endroit. volee
ne les désactive pas encore, sauf pour ce que lit la relecture : c'est une limite connue de la 0.34.0.

## Un programme fait pour tromper

Un tel programme peut ouvrir un terminal semblable au vôtre ou modifier les fichiers de volee, vos
réglages compris. volee empêche un agent de sortir de son rôle, pas un programme conçu pour tricher.

## Le réseau

volee écoute sur `127.0.0.1` et exige un secret rangé dans un fichier que vous seul pouvez lire.
Pendant que volee tourne, `lsof -nP -iTCP -sTCP:LISTEN | grep volee` le montre.

## Ce qu'il garde, et combien de temps

Les événements sont effacés au bout de 14 jours. Un résumé de chaque session reste plus longtemps,
avec la première demande que vous y avez faite (8 000 caractères au plus). Il est effacé quand la
session n'existe plus, sauf si volee l'avait lancée. volee garde la trace des décisions et de ce que les
agents vous ont demandé.

La première fois, volee cherche vos projets : il parcourt votre dossier personnel, sur quatre
niveaux, et regarde les noms de dossiers et ce qui signale un projet. `volee setup --detect` affiche
ce qu'il trouve et n'écrit rien.

volee ne démarre avec votre ordinateur que si vous lancez `volee daemon install`.

Pour choisir ce que volee a le droit de faire : les [réglages](settings.md) et les
[règles](rules.md).

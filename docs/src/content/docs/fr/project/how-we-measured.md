---
title: Comment nous avons mesuré
description: Les chiffres derrière les bonnes pratiques de volee, d'où ils viennent, ce qu'ils ne peuvent pas dire, et les résultats qui vont contre volee.
---

[Les bonnes pratiques](../guides/good-practice.md) reposent sur des chiffres. Cette page dit d'où ils viennent, jusqu'où
l'on peut s'y fier, et ce qu'ils disent contre volee. **C'est une seule mesure, d'une seule personne, sur un seul
projet.** Elle ne prouve encore rien pour vous.

## Ce qui a été lu

Les conversations que Claude Code a gardées pour le dépôt de volee lui-même, du 21 novembre au 29 décembre 2026.

| Ce qui a été compté | Combien |
| --- | --- |
| Jours d'activité | 18 |
| Sessions principales | 183 |
| Sous-agents | 432 |
| Requêtes à un modèle | 44 623 |
| Personnes | 1 |
| Projets | 1 |

Seuls des nombres ont été lus : le compte des tokens de chaque requête, son heure, son modèle, et ce qui a ouvert chaque
tour. Aucun texte de conversation n'a été lu. Le rôle de chaque session (lead, coordinateur ou worker : [chacun est un agent](../guides/roles.md)) vient des
registres de volee : 1 lead, 17 coordinateurs et 74 workers, et 91 sessions sans rôle enregistré.

Ces sessions se ressemblent toutes. Un seul modèle a fait 60 % des requêtes. Claude Code compactait chaque conversation
vers 367 000 tokens. Chaque écriture dans le cache était gardée une heure.

## Les prix publics, pris comme poids

Une requête contient quatre sortes de tokens : lus dans le cache, écrits dans le cache, entrée simple et sortie. Pour les
additionner, chaque sorte est pesée par son prix public, relevé le 29 décembre 2026. Un dollar, sur cette page, est donc
une unité, pas une facture : avec un abonnement personne ne le paie, et l'usage est décompté d'un quota.

Un seul rapport porte la plupart des résultats : ce que coûte l'écriture d'un token dans le cache, comparé à sa lecture.
D'après les prix publics, il valait 20, 40 ou 80, selon la taille du modèle. Si un quota pèse les tokens autrement que la
liste des prix, tous les rapports de cette page bougent avec lui.

## Ce que disent les chiffres

| Ce qui a été vu | Le chiffre | Compté sur |
| --- | --- | --- |
| Où va le prix | 48 % écrits dans le cache, 35 % lus dans le cache, 16 % de sortie | 44 623 requêtes |
| Le prix d'une requête suit la taille de sa conversation | une ligne droite | 35 000 requêtes |
| Après un repos, toute la conversation est réécrite | 0,7 % des requêtes jusqu'à 55 minutes, 78 % entre 60 et 65 minutes, toutes au-delà | 37 000 requêtes |
| Un réveil qui trouve le cache froid | sa première requête a coûté 28 fois celle d'un réveil à chaud | 234 réveils à froid, 5 018 à chaud |
| Un message d'un autre agent qui en réveille un au repos | 45 % de ce qu'ont coûté les sessions principales | 5 252 réveils |
| Un changement de modèle dans une conversation | la conversation a été réécrite à chaque fois ; un changement a coûté autant que 38 requêtes ordinaires | 15 changements |
| Une retenue de 5 minutes sur ces messages | 52 % des réveils en auraient rejoint un autre | 5 252 réveils |
| La taille à partir de laquelle une conversation neuve coûte moins | 250 000 tokens, ou 120 000 une fois le cache froid | 129 à 169 sessions |

La dernière ligne est un calcul, pas un essai : un prix mesuré, mis dans une formule. Sa vraie place est entre 150 000 et
300 000 tokens, et elle bouge avec ce que la conversation neuve doit relire, que rien ne mesure à l'avance.

Chaque taille dont se sert volee est donc une valeur de départ, et peut changer d'une version à la suivante.

## Ce qui va contre volee

- **Un coordinateur coûte cher.** Avec un seul worker, il représentait 43 % de ce que coûtait toute la mission
  (6 missions, de 32 à 89 %). Avec deux ou trois workers, environ un quart (8 missions, de 13 à 52 %). Un réveil coûtait
  autant chez un coordinateur que chez un lead : un coordinateur ne se rembourse donc pas en tokens. Ce qu'il apporte par
  ailleurs n'est dans aucun chiffre.
- **Les messages entre agents sont la plus grosse part.** Les comptes rendus et les réponses sont la façon dont volee fait
  travailler les agents ensemble, et ils font 45 % du prix. Dans 29 % des réveils, l'agent a dit quelques mots et n'a rien
  fait.
- **Retenir les comptes rendus rapporte peut-être peu.** Entre 1,3 % et 12 % du total. Les chiffres ne peuvent pas dire où, dans
  cet intervalle, parce qu'ils ne disent pas quels messages auraient pu attendre.
- **Claude Code en fait déjà une bonne part.** Sa propre compaction tient une conversation entre 160 000 et 367 000 tokens
  environ : 50 requêtes coûtent donc autant à la fin d'une session qu'au début. Et un repos de 5 à 60 minutes n'a rien
  coûté de plus qu'un repos de 10 secondes.
- **Aucune limite au nombre d'agents n'a été trouvée.** Le prix par agent montait jusqu'à 4 ou 5 agents à la fois, puis ne
  bougeait plus. Le conseil de trois à cinq n'est ni confirmé ni contredit.
- **Deux comptages ne sont pas d'accord.** Un second comptage, fait par une autre main sur les mêmes conversations, compte
  aussi les repos d'une journée et trouve des tailles plus basses pour une conversation neuve : 110 000 à 150 000 tokens
  environ. Et une phrase sur le premier a été fausse un temps : les 43 % ci-dessus sont une part de la mission, soit
  70 à 75 % environ en plus de ce que coûte le worker.
- **volee lui-même a coûté plus cher.** Pendant que les agents travaillent, volee 0.32.0 prenait environ deux fois le
  processeur de la 0.31.0 : un cœur entier contre la moitié d'un, avec 40 agents. La version 0.33.0 l'a réparé, et prend
  40 % à 57 % de moins que la 0.31.0.
- **Trois essais avec de vrais agents n'ont pas donné ce qu'on espérait.** Un coordinateur lancé par volee seul n'a pas
  démarré une fois sur trois. Un agent passé à une autre mission n'a livré de lui-même qu'une fois sur trois. Un lead
  neuf à qui l'on disait de lire son résumé dans un fichier a répondu deux fois sans l'ouvrir. C'est pourquoi volee
  demande d'abord, dans cette version, pour ces trois pratiques, et pourquoi le résumé se trouve maintenant dans les
  consignes mêmes du lead neuf.

## Ce qui n'est pas mesuré

- **La qualité.** Rien ne dit si une conversation neuve travaille aussi bien que celle qu'elle remplace, si un compte rendu
  retenu a fait attendre quelqu'un, ni si un coordinateur a rendu le travail meilleur. Aucune taille n'a été vérifiée en
  faisant la chose.
- **Quelqu'un d'autre.** Une personne, un projet, une façon de travailler, presque toujours le même modèle.
- **Un autre compte.** Là où le cache vit cinq minutes au lieu d'une heure, chaque « 55 minutes » devient 4.
- **Un quota.** Aucune conversation n'en porte un, et la façon dont un quota pèse chaque sorte de token n'est pas
  publiée.
- **Ce qu'était un message.** Un compte rendu, une question et une réponse se ressemblent dans les chiffres.
- **Le lead.** Il n'y en avait qu'un. Tout chiffre sur un lead vient d'une seule session.
- **Les grandes missions.** Une seule mission avait cinq workers, aucune n'en avait plus.
- **Ce que Claude Code dépense hors d'une conversation.** Ses propres totaux dépassent de 3 à 4 % les requêtes qu'il
  enregistre.

## La comparaison plus complète

Elle n'est pas encore faite. Cette section ne contient aucun chiffre tant qu'elle ne l'est pas.

## Ensuite

[Comment volee est testé](how-volee-is-tested.md) : ce qu'on essaie avant de sortir une version.

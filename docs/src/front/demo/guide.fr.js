/* The guide of the demo, in French. */
import { GUIDE } from './words.js';
GUIDE.fr = {
    first: 'Appuyez sur <kbd>esc</kbd> pour revenir à l’arbre.', title: 'Quatre choses à essayer', sub: 'Ou explorez\u00a0: les touches de cette démo sont dans\u202f?.', focus: 'Cliquez sur l’écran, ou appuyez sur Tab jusqu’à ce qu’il s’allume. Ensuite\u00a0:', start: 'Commencer', again: 'Recommencer', reset: 'Tout remettre à zéro', done: 'Fait', next: 'La suivante', skip: 'Cacher le guide', show: 'Montrer le guide',
    screen: 'L’écran de volee, avec des agents inventés', live: 'Démo', hint: 'Le clavier agit dans l’écran. Tab en sort. Dans Messages, tab change de partie, comme dans volee\u00a0: appuyez d’abord sur esc, ou sur maj+tab.', english: 'volee parle anglais.', byHand: 'Les boutons sous l’écran sont ses touches.', pressed: 'Boutons pour les touches',
    missions: [
      { name: 'Répondre à une question', steps: [
        ['Appuyez sur <kbd>M</kbd>.', 'Messages réunit au même endroit ce qui attend votre réponse, de tous les agents.'],
        ['Appuyez sur <kbd>n</kbd> jusqu’à voir <b>search-spike</b>.', 'n passe au suivant qui attend. Celui que vous passez revient.'],
        ['Choisissez <kbd>1</kbd> ou <kbd>2</kbd>.', 'Un chiffre choisit seulement. Rien n’est encore parti.'],
        ['Appuyez sur <kbd>↵</kbd> pour envoyer.', 'La réponse part après cinq secondes\u00a0: d’ici là, <kbd>u</kbd> la reprend.']],
        end: 'search-spike se remet au travail. Dans volee, vous auriez aussi pu répondre dans sa conversation.' },
      { name: 'Refuser une commande risquée', steps: [
        ['Appuyez sur <kbd>M</kbd>, puis sur <kbd>n</kbd> jusqu’à voir <b>search-spike</b>\u00a0: il demande une autorisation.', 'Il veut supprimer tout le dossier <code>data</code> pour vider un seul index.'],
        ['Lisez la ligne rouge, puis choisissez <kbd>2</kbd>, Deny.', 'volee dit ce que fait la commande quand il la connaît. Sinon, il se tait.'],
        ['Appuyez sur <kbd>↵</kbd> pour envoyer le refus.', 'Votre silence ne vaut jamais accord\u00a0: si vous ne faites rien, volee n’autorise rien.']],
        end: 'La commande n’a pas tourné. search-spike cherche un autre moyen.', wrong: 'Vous l’avez autorisée. Ici rien n’est supprimé, mais dans un vrai projet le dossier serait perdu.' },
      { name: 'Lire, puis fusionner', steps: [
        ['Appuyez sur <kbd>R</kbd>.', 'To review (à relire) réunit le travail fini. Il ne fait attendre personne\u00a0: vous le lisez quand vous voulez.'],
        ['Avec <b>docs-fix</b> sous le curseur, appuyez sur <kbd>↵</kbd>.', 'La fenêtre de relecture s’ouvre\u00a0: les fichiers à gauche, le changement à côté. Ce qui était demandé, ce que l’agent dit avoir fait et ce que volee a vérifié restent en haut.'],
        ['Lisez, puis appuyez sur <kbd>d</kbd>.', 'La relecture se termine là où vous lisez. <kbd>]</kbd> passe au changement suivant, <kbd>espace</kbd> marque un fichier comme lu.'],
        ['Choisissez <kbd>2</kbd>, <em lang="en">Nothing to report, and merge</em>, puis appuyez sur <kbd>↵</kbd>.', 'Un fichier que vous n’avez pas lu n’empêche pas la fusion\u00a0: volee vous dit seulement lesquels. Il retient quel commit vous avez approuvé, puis redemande avant de fusionner.'],
        ['Appuyez sur <kbd>y</kbd>.', 'Rien n’est fusionné ici avant votre <kbd>y</kbd>.']],
        end: 'C’est fusionné. La branche est toujours là, et <kbd>J</kbd> en garde la trace.' },
      { name: 'Demander une explication', steps: [
        ['Appuyez sur <kbd>R</kbd>, descendez jusqu’à <b>web 1.4.1</b>, puis appuyez sur <kbd>↵</kbd>.', 'Ses changements s’ouvrent dans la fenêtre de relecture\u00a0: cinq fichiers cette fois.'],
        ['Appuyez sur <kbd>a</kbd>.', 'volee demande d’abord, et dit ce que cela coûterait en temps et en tokens. Rien ne part avant <kbd>↵</kbd>.'],
        ['Choisissez <kbd>2</kbd>, l’explication seule, puis appuyez sur <kbd>↵</kbd>.', 'Dans volee, elle est écrite par une session qui ne peut que lire. Ici elle était déjà écrite, et rien n’est dépensé.'],
        ['Appuyez sur <kbd>l</kbd> pour voir les schémas, puis sur <kbd>esc</kbd>.', 'volee dessine les parties touchées à partir de git. Le chemin est un avis de l’IA, et volee vérifie chaque lien dans le code.']],
        end: 'Une explication aide à lire. C’est un avis\u00a0: elle n’approuve rien.' }],
    keys: { click: 'clic', 'its conversation': 'sa conversation', write: 'écrire', send: 'envoyer', 'stop writing': 'arrêter d’écrire', back: 'retour', choose: 'choisir', next: 'suivant', result: 'résultat', close: 'fermer', 'the work': 'le travail', merge: 'fusionner', yes: 'oui', 'To review': 'à relire', 'the changes': 'les changements', 'end the review': 'finir la relecture' },
    all: 'Vous avez fait le tour\u00a0: répondre, refuser, lire, fusionner, demander pourquoi.',
  };

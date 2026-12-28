/* The guide of the demo, in French. */
import { GUIDE } from './words.js';
GUIDE.fr = {
    first: 'Appuyez sur <kbd>esc</kbd> pour revenir à l’arbre.', title: 'Quatre missions à essayer', sub: 'Ou explorez : les touches de cette démo sont dans ?.', focus: 'Cliquez sur l’écran, ou appuyez sur Tab jusqu’à ce qu’il s’allume. Ensuite :', start: 'Commencer', again: 'Recommencer', reset: 'Tout remettre à zéro', done: 'Fait', next: 'Mission suivante', skip: 'Cacher le guide', show: 'Montrer le guide',
    screen: 'L’écran de volee, avec des agents inventés', live: 'Démo', hint: 'Le clavier agit dans l’écran. Tab en sort.', english: 'volee parle anglais.', byHand: 'Les boutons sous l’écran sont ses touches.', pressed: 'Boutons pour les touches',
    missions: [
      { name: 'Parler à un agent', steps: [
        ['Choisissez <b>refunds-web</b>, puis appuyez sur <kbd>↵</kbd>.', 'Il travaille et ne vous attend pas : vous ouvrez n’importe quel agent quand vous voulez.'],
        ['Appuyez sur <kbd>i</kbd>.', 'Avant cela, rien de ce que vous tapez ne lui parvient. La dernière ligne dit qui reçoit vos touches.'],
        ['Choisissez une demande, ou écrivez la vôtre, puis appuyez sur <kbd>↵</kbd>.', 'Elle va à cet agent, et à aucun autre.'],
        ['Appuyez sur <kbd>esc</kbd>, puis encore sur <kbd>esc</kbd>.', 'La première arrête d’écrire, la deuxième revient à l’arbre. Dans volee, c’est <kbd>ctrl+q</kbd> qui fait la première.']],
        end: 'refunds-web fait ce que vous avez demandé, et les autres ne se sont pas arrêtés.', unread: 'Dans volee, refunds-web serait en train de s’en occuper.' },
      { name: 'Répondre à une question', steps: [
        ['Appuyez sur <kbd>M</kbd>.', 'Messages réunit tout ce qui vous attend, pour que rien ne se perde.'],
        ['Appuyez sur <kbd>n</kbd> jusqu’à voir <b>search-spike</b>.', 'n passe au suivant qui attend. Celui que vous passez revient.'],
        ['Choisissez <kbd>1</kbd> ou <kbd>2</kbd>.', 'Un chiffre choisit seulement. Rien n’est encore parti.'],
        ['Appuyez sur <kbd>↵</kbd> pour envoyer.', 'La réponse part après cinq secondes : d’ici là, <kbd>u</kbd> la reprend.']],
        end: 'search-spike se remet au travail. Dans volee, vous auriez aussi pu répondre dans sa conversation.' },
      { name: 'Refuser une commande risquée', steps: [
        ['Ouvrez <kbd>M</kbd>, puis <b>search-spike</b> : il demande une autorisation.', 'Il veut effacer tout le dossier <code>data</code> pour vider un seul index.'],
        ['Lisez la ligne rouge, puis choisissez <kbd>2</kbd>, Deny.', 'volee dit ce que fait la commande quand il la connaît. Sinon, il se tait.'],
        ['Appuyez sur <kbd>↵</kbd> pour envoyer le refus.', 'Un silence n’est jamais un oui : si vous ne faites rien, volee n’approuve rien.']],
        end: 'La commande n’a pas tourné. search-spike cherche un autre moyen.', wrong: 'Vous l’avez autorisée. Ici rien n’est effacé, mais dans un vrai projet le dossier serait perdu.' },
      { name: 'Relire, puis fusionner', steps: [
        ['Choisissez <b>docs-fix</b>, puis appuyez sur <kbd>o</kbd>.', 'Son résultat s’ouvre : ce qui est fait, et ce qui reste.'],
        ['Appuyez sur <kbd>d</kbd> pour le diff, puis <kbd>esc</kbd>.', 'Lisez le changement avant qu’il entre dans main.'],
        ['Appuyez sur <kbd>m</kbd>.', 'Le travail entier s’ouvre, avec son risque.'],
        ['Appuyez encore sur <kbd>m</kbd>.', 'volee demande avant, et montre le commit exact qu’il fusionnerait.'],
        ['Appuyez sur <kbd>y</kbd>.', 'Rien n’est fusionné ici avant votre <kbd>y</kbd>.']],
        end: 'C’est fusionné. La branche est toujours là, et <kbd>J</kbd> en garde la trace.' }],
    keys: { click: 'clic', 'its conversation': 'sa conversation', write: 'écrire', send: 'envoyer', 'stop writing': 'arrêter d’écrire', back: 'retour', choose: 'choisir', next: 'suivant', result: 'résultat', close: 'fermer', 'the work': 'le travail', merge: 'fusionner', yes: 'oui' },
    all: 'Vous avez vu la boucle : parler, répondre, refuser, relire, fusionner.',
  };

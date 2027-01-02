// The film of a change that is read and commented, for guides/read-and-merge. See README.md.
//
//   node docs/films/diff.mjs film --volee <binary> --take <folder> [--words]
//   node docs/films/diff.mjs draw --take <folder> --out docs/public/films --language en --site
import { banded } from "./banded.mjs";

const ASKED = "Add discount codes to the cart";
const REPORT = "A code now takes its percent off the total: discount.js holds the codes, cart.js uses them, the page shows the code. npm test passes: 2 tests.";

const LINE = "Round this to a whole cent: 10% of 199 is 19.9", HIDE = "Only show this line when there is a code", MORE = ", with what it takes off";
const press = (key, times, every) => Array.from({ length: times }, () => [{ key }, { hold: every }]).flat();
const FILES = ["test/cart.test.js", "src/discount.js", "src/cart.js", "src/page.js"];

/** The steps are those of story.mjs. What comes before `start` prepares the film and is not in it; `still` keeps the
    screen of that moment for a picture of the page (stills/diff.mjs). */
const SCENE = [
  { key: "Space" }, { hold: 0.8 }, { key: "a" }, { hold: 0.8 }, { key: "w" }, { hold: 1 },
  { write: ASKED }, { hold: 0.7 }, { key: "Tab" }, { hold: 0.5 }, { key: "Right" }, { hold: 1 }, { key: "Enter" },
  { agent: ["started"] }, { cut: "esc back to volee" }, { key: "Escape" }, { cut: "━ ▣ " },
  { agent: ["works"] }, ...FILES.map((path) => ({ agent: ["edits", "first", path] })),
  { agent: ["tested"] }, { agent: ["commits", ASKED] }, { agent: ["done", REPORT] }, { agent: ["rests", REPORT] }, { cut: "1 to review" },
  // Its session ends before the review, for the reason story.mjs gives.
  { agent: ["leaves"] }, { hold: 2.5 }, { key: "R" }, { cut: "Its work is finished" }, { hold: 2 },

  { start: true }, { step: 1 }, { hold: 1.4 }, { key: "d" }, { hold: 3.4 },
  { step: 2 }, { hold: 0.5 }, { key: "Tab" }, { hold: 1.8 }, { key: "]" }, { hold: 1.5 }, { key: "]" }, { hold: 1.7 },
  { step: 3 }, { hold: 0.5 }, { key: "Space" }, { cut: "1 of 4 files read" }, { look: { at: "1 of 4 files read", dx: -1, dy: 0, w: 33, h: 1 } }, { hold: 2.6 }, { look: null }, { still: "window" },
  { step: 4 }, { hold: 0.4 }, { key: "Tab" }, { hold: 1.2 }, ...press("j", 6, 0.3), { hold: 0.6 }, { key: "c" }, { hold: 1.3 },
  { write: LINE, says: "first" }, { hold: 1.7 }, { key: "Enter" }, { cut: "✎      7 +" }, { still: "remark" }, { look: { at: "✎      7 +", dx: 0, dy: 0, w: 78, h: 1 } }, { hold: 2.6 }, { look: null },
  { step: 5 }, { hold: 0.4 }, { key: "Tab" }, { hold: 1.4 }, { key: "c" }, { hold: 1 }, { write: HIDE, says: "second" }, { hold: 1.4 }, { key: "Enter" }, { cut: "2 remarks to send" }, { hold: 1.8 },
  { step: 6 }, { hold: 0.4 }, { key: "c" }, { hold: 1.6 }, { write: MORE, says: "more" }, { hold: 1.5 }, { key: "Enter" }, { hold: 1.8 },
  { step: 7 }, { hold: 0.4 }, { key: "d" }, { hold: 3.6 }, { key: "Enter" }, { cut: "1 Send both" }, { hold: 5 },
  { step: 8 }, { key: "Enter" }, { agent: ["resumed"], out: true }, { cut: ["1 at work", "left this list"] }, { hold: 1 },
];

/** The band, in each language. The sentences say what the screen of that step shows, and no more. */
const BANDS = {
  en: {
    played: "the agent is played",
    says: { first: "your remark", second: "your remark", more: "more words" },
    steps: [
      ["Open the change", "From To review, on the finished work. Files on the left, one file beside them."],
      ["Go through it", "tab goes to the next file, ] to the next change."],
      ["Mark a file as read", "volee counts the files you read. The mark falls if the agent changes the file."],
      ["Comment on a line", "j goes down to the line. The remark is a draft: its sign stays on the line."],
      ["Comment on another file", "As many remarks as you want. Nothing reaches the agent yet."],
      ["Change a remark", "c on the same line opens it again. To remove it, erase it all, then ↵."],
      ["End the review", "volee offers to send your remarks, and shows them word for word first."],
      ["They are sent", "One request with both remarks. The agent goes back to work."],
    ],
  },
  fr: {
    played: "l’agent est joué",
    signs: { Space: "espace" },
    says: { first: "votre remarque", second: "votre remarque", more: "la suite" },
    steps: [
      ["Ouvrez le changement", "Depuis To review, sur le travail fini. Les fichiers à gauche, l’un d’eux à côté."],
      ["Parcourez-le", "tab passe au fichier suivant, ] au changement suivant."],
      ["Marquez un fichier comme lu", "volee compte les fichiers lus. La marque tombe si l’agent change le fichier."],
      ["Commentez une ligne", "j descend jusqu’à la ligne. La remarque est un brouillon : son signe reste là."],
      ["Commentez un autre fichier", "Autant de remarques que vous voulez. Rien n’arrive encore à l’agent."],
      ["Modifiez une remarque", "c sur la même ligne la rouvre. Pour la retirer, effacez tout, puis ↵."],
      ["Finissez la relecture", "volee propose d’envoyer vos remarques, et vous les montre mot pour mot avant."],
      ["Elles sont parties", "Une seule demande, avec les deux remarques. L’agent se remet au travail."],
    ],
  },
};

// The still is the remark on its line.
await banded({ name: "diff", script: "diff.py", scene: SCENE, bands: BANDS, poster: 4 });

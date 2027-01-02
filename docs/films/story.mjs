// The story film of the README: one work from its launch to its merge, in one take. See README.md.
//
//   node docs/films/story.mjs film --volee <binary> --take <folder> [--words]
//   node docs/films/story.mjs draw --take <folder> --out <folder> [--language en|fr] [--width 1708]
//   node docs/films/story.mjs draw --take <folder> --out docs/public/films --language en --site
//
// `film` plays the story once in the real program and keeps every screen with its time (the take). `draw` makes a
// film from a take: the screens as the program drew them, and above them a band that says the step, in one
// language. One take gives the film in English and the one in French. The agent is played (story.py): no model is
// called, and the band says nothing that the screen does not show.
import { banded } from "./banded.mjs";

const ASKED = "Say when the cart is empty", REMARK = "Offer a way back to the shop here";
const FIRST_REPORT = "The page of the cart now says when it is empty. isEmpty is in cart.js, the page uses it, and a test covers it. npm test passes: 2 tests.";
const SECOND_REPORT = "1. Done: the empty cart now offers a way back to the shop. npm test passes: 2 tests.";
const LEFT_OUT = "esc back to volee";
const CARD = { at: "━ ▣ ", dx: -2, dy: -1, w: 48, h: 10 };

/** What the person does (`key`, `write`) and what the played agent does (`agent`), in order. `cut` waits for words
    and takes the wait out of the film; `step` changes the band; `look` lights a place, found by words of the screen. */
const STORY = [
  { step: 1 }, { hold: 1.2 },
  { key: "Space" }, { hold: 0.8 }, { key: "a" }, { hold: 0.8 }, { key: "w" }, { hold: 1 },
  { write: ASKED, says: "sentence" }, { hold: 0.7 }, { key: "Tab" }, { hold: 0.5 }, { key: "Right" },
  { look: { at: "WILL RUN", dx: -1, dy: 0, w: 200, h: 4 } }, { hold: 3 }, { key: "Enter" }, { look: null },
  { agent: ["started"], out: true }, { cut: "esc back to volee" },
  // volee opens the conversation of the agent it started. A played agent has none: the film leaves it at once.
  { step: 2 }, { key: "Escape" }, { cut: "━ ▣ " },
  { agent: ["works"] }, { look: CARD }, { hold: 1.6 },
  { agent: ["reads", "src/cart.js"] }, { hold: 1 },
  { agent: ["edits", "first", "src/cart.js"] }, { hold: 1.3 },
  { agent: ["edits", "first", "src/page.js"] }, { hold: 1.3 },
  { agent: ["edits", "first", "test/cart.test.js"] }, { hold: 1.3 },
  { step: 3 }, { agent: ["asks", "npm test"] }, { cut: "1 waits for you" }, { hold: 2.2 },
  { key: "M" }, { look: null }, { hold: 3.2 }, { key: "1" }, { hold: 0.9 }, { key: "Enter" },
  { agent: ["answered"], out: true }, { cut: "has your answer" }, { hold: 1.6 },
  { agent: ["ran", "npm test"] }, { agent: ["commits", ASKED] }, { agent: ["done", FIRST_REPORT] },
  { agent: ["rests", FIRST_REPORT], out: true }, { cut: "1 to review" },
  // A session at rest is written to through a socket of Claude Code that a played agent does not have. So its
  // session ends here, volee says that it can be resumed, and resumes it with the remark, as it does for any
  // session that ended. It ends before the review is opened: a work whose session leaves while its window is
  // open leaves that window.
  { agent: ["leaves"], out: true, rest: 2.5 },
  { step: 4 }, { hold: 1 }, { key: "Escape" }, { look: CARD }, { hold: 2 },
  { key: "R" }, { look: null }, { hold: 4.5 },
  { step: 5 }, { key: "d" }, { hold: 3 }, { key: "Tab" }, { hold: 1.6 }, { key: "Tab" }, { hold: 1.8 },
  { step: 6 }, { key: "j" }, { hold: 0.25 }, { key: "j" }, { hold: 0.25 }, { key: "j" }, { hold: 0.25 }, { key: "j" }, { hold: 0.25 },
  { key: "j" }, { hold: 0.8 }, { key: "c" }, { hold: 1.2 }, { write: REMARK, says: "remark" }, { hold: 0.8 },
  { key: "Enter" }, { hold: 1.8 }, { key: "d" }, { hold: 2.6 }, { key: "Enter" }, { hold: 4 },
  { key: "Enter" }, { agent: ["resumed"], out: true }, { cut: ["1 at work", "left this list"] }, { hold: 2.4 },
  // The work left To review when the remark left, and its window closed with it.
  { step: 7 }, { key: "Escape" }, { look: CARD }, { hold: 1.6 },
  { agent: ["edits", "second", "src/page.js"] }, { hold: 1.4 },
  { agent: ["commits", "Offer a way back to the shop"] },
  { agent: ["rests", SECOND_REPORT], out: true }, { cut: "1 to review" }, { hold: 1.8 },
  { key: "R" }, { look: null }, { hold: 2.6 }, { key: "m" }, { hold: 1.4 }, { key: "m" }, { hold: 2.8 },
  // The film ends on what volee says of the merge, with its evidence.
  { key: "y" }, { cut: "Merged mission/say-cart-empty into main" }, { hold: 1 },
];

/** The band, in each language: a title in a few words and one short sentence for each step. */
const BANDS = {
  en: {
    played: "the agent is played",
    says: { sentence: "your sentence", remark: "your remark" },
    steps: [
      ["Launch a work", "Say what you want in one sentence. volee shows the command it will run, then runs it."],
      ["The agent works", "It works in its own copy of your project. Its card says what it is doing."],
      ["It asks, you answer", "It wants to run a command. You read it in Messages and answer with one key."],
      ["Its work is finished", "To review says what you asked, what the agent says it did, and what volee checked."],
      ["Read the change", "The whole change, file by file, tests first."],
      ["Write a remark on a line", "It leaves as one fix request. You read it word for word before it goes."],
      ["It corrects, you merge", "The work comes back with the correction. Nothing merges without your yes."],
    ],
  },
  fr: {
    played: "l’agent est joué",
    signs: { Space: "espace" },
    says: { sentence: "votre phrase", remark: "votre remarque" },
    steps: [
      ["Lancez un travail", "Dites ce que vous voulez en une phrase. volee montre la commande, puis la lance."],
      ["L’agent travaille", "Il travaille à part, sans toucher à vos fichiers. Sa carte dit ce qu’il fait."],
      ["Il demande, vous répondez", "Il veut lancer une commande. Vous la lisez dans Messages et répondez d’une touche."],
      ["Son travail est fini", "To review dit ce que vous avez demandé, ce que l’agent dit avoir fait, ce que volee a vérifié."],
      ["Lisez le changement", "Tout le changement, fichier par fichier, en commençant par les tests."],
      ["Écrivez une remarque sur une ligne", "Elle part en une seule demande de correction, que vous relisez mot pour mot."],
      ["Il corrige, vous fusionnez", "Le travail revient corrigé. Rien n’est fusionné sans votre oui."],
    ],
  },
};

await banded({
  name: "story", script: "story.py", scene: STORY, bands: BANDS,
  // The conversation volee opens after a launch is empty for a played agent.
  leftOut: LEFT_OUT,
  // What To review says of a work.
  poster: 4,
});

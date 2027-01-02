// The pictures of the page "who is who" (guides/roles): real screens of volee, with numbered marks.
//
//   node docs/films/stills/who.mjs --volee <binary> [--out <folder>] [--words]
//
// One piece of work grows in one real volee, and a picture is taken at each step. The agents are played
// by `who.py`, as those of the birds are by `flock.py`: the daemon, the repository, the branches and the
// commits are real, no model is called. Every picture is the screen as volee drew it, or a part of it,
// cut on whole cells to what its marks speak of, so that its letters are about as large as those of the
// page. A cut has the whole screen beside it, `<name>-whole.webp`, which the page opens on a click. A mark is a number in a round, put by this script where the screen writes nothing:
// it says which words it is next to, and the script stops when the place holds a character or the words
// are not on the screen. `--words` prints each screen as text, with the place of each mark.
import { mkdirSync, realpathSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { cellsOf, draw, helper, openTerminal, page, THEMES, wordsOf } from "../screen.mjs";

const { values: options } = parseArgs({ options: { volee: { type: "string" }, out: { type: "string" }, words: { type: "boolean" }, story: { type: "string", default: "who" } } });
if (!options.volee) throw new Error("give the program to show: --volee <binary>");
const volee = realpathSync(options.volee);
const here = fileURLToPath(new URL(".", import.meta.url));
const out = options.out ?? join(here, "../../public", options.story);
const { chromium } = createRequire(join(here, "../../package.json"))("@playwright/test");

const THEME = "dark", COLUMNS = 130, ROWS = 38;
/** A whole screen is 1590 points wide: it is shown at half of that, or less. */
const CELL = { width: 12, height: 26 }, MARGIN = [13, 15];
/** The most a picture may weigh. */
const MOST = 150 * 1024;
const sleep = (seconds) => new Promise((done) => setTimeout(done, seconds * 1000));

/** The parts of the screen that the pictures show, in cells: left, top, width, height. */
const WHOLE = [0, 0, COLUMNS, ROWS];
/** The mission links and its agents, in the tree: the card of the mission, then each agent. */
/** The card of the agent search, and what it launched under it. */
const CARD = [28, 8, 51, 7];
const GROWN = [["▣ MISSION links", -5, 0], ["╭─ links ─", 30, 1], ["╭─ links-docs ─", 30, 1], ["╭─ links-fr ─", 30, 1]];

/**
 * What happens, in order. `ask` is asked of `who.py`, `key` is pressed, `see` waits for words, `hold`
 * waits so many seconds, `select` goes to the card of that name, `shot` takes a picture: its name, its
 * part of the screen, and its marks. A mark is `[words, right, down]`: so many cells from the first
 * letter of these words, to the left when `right` is negative. The number of a mark is its place in the
 * list. `alone`: the picture has no whole screen beside it.
 */
const STORY = [
  // What volee draws when there is no agent yet: who is above whom.
  { see: "no agent yet" }, { hold: 1 },
  { shot: "arranged", part: [21, 6, 70, 14], marks: [] },

  // The person starts a lead, and the lead opens the mission: the daemon is asked what `volee launch
  // worker` asks it, with the lead above. A new home is asked two things once: what volee does by itself
  // (Enter keeps "volee proposes"), and the language of the AI (Escape keeps the guess).
  { ask: ["lead", "lead-shop", "Look after the shop."] },
  { see: "good practice" }, { hold: 2 }, { key: "Enter" }, { see: "The language of the AI" }, { hold: 2 }, { key: "Escape" }, { hold: 1 },
  { ask: ["worker", "links", "Fix the dead links of the guide in docs/guide.md.", "lead-shop"] },
  { ask: ["works", "links"] },
  { ask: ["commits", "links", "fix: repair two dead links", "guide.md"] },
  { ask: ["uses", "links", "Edit", '{"file_path":"docs/guide.md"}'] },
  { see: "+1 −0 ↑1" }, { key: "g" }, { hold: 6 },
  { shot: "one", part: WHOLE, marks: [["◆ LEAD lead-shop", -5, 0], ["▣ MISSION links", -5, 0], ["▣ links", 8, 0], ["where    a terminal", 10, 2], ["q quit", 8, 0]] },
  { select: "links" }, { key: "+" }, { see: "a add an action" },
  // The played lead is not a program the daemon can see calling: this screen says "asked by you" on its
  // right, which a real lead would not get. The picture stops before it, and has no whole screen.
  { shot: "actions", part: [27, 1, 74, 7], alone: true, marks: [["links · Fix", 60, 0], ["mission/links", 38, 0], ["● 1  Fix", 60, 1]] },
  { key: "Escape" }, { hold: 1 },

  // A second project: one more agent of the same mission, in another repository. Nothing in common
  // with the first task: no advice.
  { ask: ["project", "shop-docs"] },
  { ask: ["worker", "links-docs", "Fix the dead links of the documentation.", "lead-shop", "links", "shop-docs"] },
  { ask: ["works", "links-docs"] }, { ask: ["commits", "links-docs", "fix: repair a link", "api.md"] },
  { see: "shop, shop-docs" }, { key: "g" }, { hold: 6 },
  { shot: "projects", part: [78, 10, 52, 23], marks: [["▣ MISSION links", -5, 0], ["shop, shop-docs", 16, 0], ["╭─ links ─", 30, 1], ["╭─ links-docs ─", 30, 1]] },

  // A third agent, and its task names a file that the first one names too.
  { ask: ["worker", "links-fr", "Fix the same links in the French guide, docs/fr/guide.md, and the list in docs/guide.md.", "lead-shop", "links"] },
  { ask: ["works", "links-fr"] },
  { see: "advice:" }, { key: "g" }, { hold: 6 },
  { shot: "two", part: [44, 1, 86, 8], marks: [["! answers", 11, 0], ["missions 1  workers 3", 24, 0]] },
  { shot: "before", part: [78, 9, 52, 25], marks: GROWN },
  { key: "!" }, { see: "y yes   n not now" },
  { shot: "advice", part: [27, 11, 76, 15], marks: [["About links", 13, 0], ["Seen:", 67, 0], ["Why:", 70, 1], ["y  yes:", 53, 0], ["a  always:", 66, 0], ["y yes   n not now", 46, 0]] },
  // The yes: the interface asks the daemon to give the mission a coordinator, then starts its session.
  // Here the two are asked as the interface asks them, for the session is a played one.
  { key: "Escape" }, { hold: 1 },
  { ask: ["asked", "mission.grow", '{"mission":"links","name":"links-coordinator","cwd":"$SHOP"}'] },
  { ask: ["coordinator"] }, { ask: ["works", "links-coordinator"] },
  { see: "▣ links-coordinator" }, { key: "g" }, { hold: 6 },
  { shot: "after", part: [78, 8, 52, 25], marks: GROWN },
  { select: "links-coordinator" }, { key: "+" }, { see: "a add an action" }, { hold: 2 },
  { shot: "branches", part: [27, 3, 103, 9], alone: true, marks: [["shop → main", -4, 0], ["shop-docs → main", -4, 0]] },
  { key: "Escape" }, { hold: 1 },

  // A mission that the person opens without the lead, and a session started by hand in a terminal.
  { ask: ["worker", "search", "Make the search of the shop faster.", "lead-shop"] },
  { ask: ["works", "search"] },
  { ask: ["worker", "refunds", "Let a refund be asked from the page of an order.", "lead-shop"] },
  { ask: ["works", "refunds"] },
  { ask: ["worker", "stock", "Count the stock once a night."] },
  { ask: ["works", "stock"] },
  { ask: ["commits", "search", "feat: index the names", "search.md"] },
  { ask: ["commits", "search", "test: time the search", "search.md"] },
  { ask: ["alone", "try-cache"] }, { ask: ["works", "try-cache"] },
  { see: "ON THEIR OWN" }, { see: "+2 −0 ↑2" }, { key: "g" }, { hold: 6 },
  { shot: "tree", part: [28, 2, 102, 34], marks: [["◆ LEAD lead-shop", -5, 0], ["▣ MISSION search", -5, 0], ["▣ MISSION refunds", -5, 0], ["▣ MISSION links", -5, 0], ["Without a lead", -2, 0], ["On their own ─", -3, 0]] },
  { shot: "rail", part: [0, 2, 30, 35], marks: [["◆ lead-shop", 13, 0], ["▣ search", 10, 0], ["try-cache", 11, 0], ["where    a terminal", 10, 2]] },

  // What an agent launched: commands in the background, a subagent, and a command that failed.
  { ask: ["runs", "search", "npm run dev"] }, { ask: ["runs", "search", "npm run lint"] }, { ask: ["runs", "search", "npm run build"] },
  { ask: ["runs", "search", "npm test"] }, { ask: ["launches", "search", "reads the index"] },
  { ask: ["breaks", "search", "npm test"] },
  { see: "failed" }, { key: "g" }, { select: "search", keys: ["Down", "Left"] }, { hold: 3 },
  { shot: "launched", part: CARD, marks: [["▣ MISSION search", 21, -1], ["failed", 7, 0]] },
  { key: "O" }, { see: "launched by search" }, { hold: 4 },
  { shot: "launched-window", part: [1, 1, 74, 13], marks: [["▸ npm test", 22, 0], ["npm run dev", 22, 0], ["Explore", 22, 0], ["$ npm test", 14, 0]] },
  { key: "Escape" }, { hold: 1 },

  // It asks for a permission: the card of an agent that waits for the person.
  { ask: ["asks", "search", "npm publish"] },
  { see: "◉ permission" }, { hold: 3 },
  { shot: "card", part: CARD, marks: [["▣ MISSION search", -5, 0], ["▣ MISSION search", 25, -1], ["▣ MISSION search", 28, -1], ["npm publish", 13, 0], ["+2 −0 ↑2", 10, 0], ["Explore", 42, 0]] },

  // A second lead: the tabs.
  { ask: ["lead", "lead-docs", "Look after the guide."] },
  { see: "2  lead-docs" }, { hold: 3 },
  { shot: "tabs", part: [28, 2, 98, 2], marks: [] },
];

/**
 * The screens of the guide "Work with a lead": the same invented world, and a mission that the lead opens
 * with its coordinator, a worker in each project. Its pictures go to `public/lead`.
 */
const TASKS = [["commits", "links-shop", "fix: repair two dead links", "guide.md"], ["commits", "links-docs", "fix: repair a link", "api.md"]];
const LEAD = [
  { ask: ["lead", "lead-shop", "Look after the shop."] },
  { see: "good practice" }, { hold: 2 }, { key: "Enter" }, { see: "The language of the AI" }, { hold: 2 }, { key: "Escape" }, { hold: 1 },
  { ask: ["project", "shop-docs"] },
  { ask: ["mission", "links", "Fix the dead links of the guides, in the shop and in its documentation.", "lead-shop"] }, { ask: ["works", "links"] },
  { ask: ["worker", "links-shop", "Fix the dead links of the guide of the shop.", "links", "links"] }, { ask: ["works", "links-shop"] },
  { ask: ["worker", "links-docs", "Fix the dead links of the documentation.", "links", "links", "shop-docs"] }, { ask: ["works", "links-docs"] },
  ...TASKS.map((ask) => ({ ask })),
  { hold: 6 }, { tree: true }, { see: "shop, shop-docs" }, { key: "g" }, { hold: 6 },
  { shot: "tree", part: [43, 1, 87, 31], marks: [["◆ LEAD lead-shop", -5, 0], ["▣ MISSION links", -5, 0], ["shop, shop-docs", 22, 1], ["╭─ links-shop ─", 30, 1], ["╭─ links-docs ─", 30, 1]] },
  // A worker asks for a permission: the person is asked, never the lead.
  { ask: ["asks", "links-docs", "npm publish"] },
  { see: "◉ permission" }, { hold: 3 },
  { shot: "permission", part: [0, 0, 130, 32], marks: [["╭─ links-docs ─", 30, 1], ["links-docs <1 m", 17, 0], ["◆ LEAD lead-shop", -5, 0]] },
  { key: "M" }, { see: "It wants to run this command" }, { hold: 1 },
  { shot: "permission-asked", part: [4, 2, 122, 22], marks: [["asks you a permission", 34, 0], ["$ npm publish", 18, 0], ["1 Allow, this time only", 28, 0]] },
  { key: "1" }, { hold: 1 }, { key: "Enter" }, { hold: 3 }, { key: "Escape" }, { hold: 1 },
  // A worker asks a question with the question tool: volee holds it.
  { ask: ["wonders", "links-shop", "The guide links to a page that no longer exists. What do I do with that link?", "Remove the link", "Point it to the new page"] },
  { see: "1 waits for you" }, { hold: 2 }, { key: "M" }, { see: "asks you a question" }, { hold: 1 },
  { shot: "question", part: [4, 2, 122, 18], marks: [["The guide links to", 0, -1], ["1 Remove the link", 22, 0]] },
  { key: "1" }, { hold: 1 }, { key: "Enter" }, { hold: 2 },
  { shot: "question-answered", part: [4, 2, 122, 13], marks: [["ANSWERED", 12, 0], ["Your answer:", 34, 0]] },
  { key: "Escape" }, { hold: 1 },
  // The work ends: each agent says what came of it.
  { ask: ["rests", "links-shop", "The two dead links of the guide are repaired."] }, { ask: ["rests", "links-docs", "The dead link of the documentation is repaired."] },
  { ask: ["rests", "links", "Both projects are done: two links in shop, one in shop-docs."] },
  { see: "1 to review" }, { hold: 3 }, { key: "R" }, { see: "FINISHED" }, { hold: 1 },
  { shot: "review", part: [4, 2, 122, 19], marks: [["links · mission · shop", 26, 0], ["1 Read the result", 22, 0]] },
  { key: "Enter" }, { hold: 4 },
  { shot: "review-changes", part: [0, 0, 130, 12], marks: [["1 file to read", 18, 0], ["A guide.md    +1", 22, 0]] },
  { key: "Escape" }, { hold: 1 }, { key: "Escape" }, { hold: 1 },
  // The lead asks whether to close, with the question tool.
  { ask: ["wonders", "lead-shop", "The mission links is finished. Close it?", "Close the mission", "Keep it open"] },
  { see: "1 waits for you" }, { hold: 2 }, { key: "M" }, { see: "asks you a question" }, { hold: 1 },
  { shot: "close", part: [4, 2, 122, 18], marks: [["The mission links is finished. Close it?", 42, 0], ["1 Close the mission", 24, 0]] },
];

/** Where the marks of a picture go, in cells of the whole screen. */
function placed(name, rows, marks) {
  const lines = rows.map((row) => row.map(({ letter }) => letter));
  return marks.map(([words, right, down], index) => {
    const y = lines.findIndex((line) => line.join("").includes(words));
    if (y < 0) throw new Error(`${name}: the screen does not write "${words}"`);
    // A letter is one cell here: the screens of volee hold no wide letter where a mark looks.
    const x = [...lines[y].join("").slice(0, lines[y].join("").indexOf(words))].length + right, at = y + down;
    for (const cell of [x, x + 1]) {
      const letter = lines[at]?.[cell];
      if (letter !== " ") throw new Error(`${name}: the mark ${index + 1} would hide "${letter}", ${right + cell - x} right and ${down} down of "${words}"`);
    }
    return { number: index + 1, x, y: at };
  });
}

const STYLE = `
  #screen { padding: ${MARGIN.map((one) => `${one}px`).join(" ")}; }
  b { position: absolute; box-sizing: border-box; width: 24px; height: 24px; margin: 1px 0; border-radius: 50%; background: #f9e2af; color: #11111b;
      font: 700 15px/24px Mono, Menlo, monospace; text-align: center; box-shadow: 0 0 0 2px ${THEMES[THEME].ground}; }`;

async function main() {
  const agents = await helper("stills/who.py", volee);
  let terminal, browser;
  const made = [];
  try {
    terminal = await openTerminal({ columns: COLUMNS, rows: ROWS, theme: THEME, command: agents.world.command, env: agents.world.env });
    browser = await chromium.launch();
    const screen = async () => cellsOf(await terminal.read(), COLUMNS);
    const see = async (words, patience = 60) => {
      for (const until = Date.now() + patience * 1000; Date.now() < until; await sleep(0.3)) if (wordsOf(await screen()).includes(words)) return;
      throw new Error(`the screen never wrote "${words}":\n${wordsOf(await screen())}`);
    };
    if (!options.words) mkdirSync(out, { recursive: true });
    const story = { who: STORY, lead: LEAD }[options.story];
    if (!story) throw new Error(`no story is named ${options.story}: who, or lead`);
    for (const step of story) {
      if (step.ask) await agents.ask(...step.ask.map((word) => word.replace("$SHOP", agents.world.shop)));
      else if (step.key) await terminal.press(step.key);
      else if (step.hold) await sleep(step.hold);
      else if (step.see) await see(step.see);
      else if (step.tree) { for (let times = 0; !wordsOf(await screen()).includes("╔═ ◆ LEAD") && times < 3; times++) { await terminal.press("v"); await sleep(1); } }
      else if (step.select) {
        // The arrows go from card to card, until the panel under the rail has the name.
        const keys = step.keys ?? ["Down"];
        for (let times = 0; !wordsOf(await screen()).includes(`╭─ ${step.select} ─`); times++) {
          if (times > 12) throw new Error(`no arrow reaches ${step.select}`);
          await terminal.press(keys[times % keys.length]); await sleep(0.5);
        }
      } else if (step.shot) {
        const rows = await screen(), [left, top, width, height] = step.part;
        // With `--words` a mark that does not fit is said, and the story goes on.
        let marks = [];
        try { marks = placed(step.shot, rows, step.marks); } catch (error) { if (!options.words) throw error; console.log(`!!! ${error.message}`); }
        if (options.words) {
          const ruler = Array.from({ length: COLUMNS }, (_, x) => (x % 10 ? (x % 5 ? " " : "·") : `${(x / 10) % 10}`)).join("");
          console.log(`--- ${step.shot}  part ${step.part}  marks ${marks.map(({ number, x, y }) => `${number}@${x},${y}`).join(" ")}\n   ${ruler}`);
          console.log(wordsOf(rows).split("\n").map((line, y) => `${`${y}`.padStart(2)} ${line}`).join("\n"));
          continue;
        }
        for (const { number, x, y } of marks) if (x < left || x + 1 >= left + width || y < top || y >= top + height) throw new Error(`${step.shot}: the mark ${number} is outside of the picture`);
        const cut = !step.alone && (left || top || width < COLUMNS || height < ROWS);
        for (const [name, [left, top, width, height]] of [[step.shot, step.part], ...(cut ? [[`${step.shot}-whole`, WHOLE]] : [])]) {
        const part = rows.slice(top, top + height).map((row) => row.slice(left, left + width));
        const size = { width: width * CELL.width + 2 * MARGIN[1], height: height * CELL.height + 2 * MARGIN[0] };
        const tab = await browser.newPage({ viewport: size });
        const rounds = marks.map(({ number, x, y }) => `<b style="left:${(x - left) * CELL.width}px;top:${(y - top) * CELL.height}px">${number}</b>`).join("");
        await tab.setContent(`${page(THEME, { ...size, cell: CELL, margin: MARGIN }, STYLE)}<div id="screen"><div id="cells">${draw(part, THEME, CELL)}${rounds}</div></div>`);
        await tab.evaluate(() => document.fonts.ready);
        const png = (await tab.screenshot()).toString("base64");
        const webp = Buffer.from(await tab.evaluate(async (data) => {
          const image = new Image(); image.src = `data:image/png;base64,${data}`; await image.decode();
          const canvas = Object.assign(document.createElement("canvas"), { width: image.width, height: image.height });
          canvas.getContext("2d").drawImage(image, 0, 0);
          return canvas.toDataURL("image/webp", 0.8).split(",")[1];
        }, png), "base64");
        await tab.close();
        if (webp.length > MOST) throw new Error(`${name}: ${webp.length} bytes, more than ${MOST}`);
        writeFileSync(join(out, `${name}.webp`), webp);
        made.push(`${name}.webp ${size.width}x${size.height} ${Math.round(webp.length / 1024)} kB`);
        }
      }
    }
  } finally {
    await browser?.close();
    await terminal?.close();
    await agents.close();
  }
  if (made.length) console.log(made.join("\n"));
}
await main();

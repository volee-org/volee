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

const { values: options } = parseArgs({ options: { volee: { type: "string" }, out: { type: "string" }, words: { type: "boolean" } } });
if (!options.volee) throw new Error("give the program to show: --volee <binary>");
const volee = realpathSync(options.volee);
const here = fileURLToPath(new URL(".", import.meta.url));
const out = options.out ?? join(here, "../../public/who");
const { chromium } = createRequire(join(here, "../../package.json"))("@playwright/test");

const THEME = "dark", COLUMNS = 130, ROWS = 38;
/** A whole screen is 1590 points wide: it is shown at half of that, or less. */
const CELL = { width: 12, height: 26 }, MARGIN = [13, 15];
/** The most a picture may weigh. */
const MOST = 150 * 1024;
const sleep = (seconds) => new Promise((done) => setTimeout(done, seconds * 1000));

/** The parts of the screen that the pictures show, in cells: left, top, width, height. */
const WHOLE = [0, 0, COLUMNS, ROWS];
/** The same place of the tree before and after: the line of the advice moves it one row down. */
const BEFORE = [78, 3, 51, 26], AFTER = [78, 2, 51, 26];
const GROWN = [["▣ MISSION links", -6, 0], ["╭─ links ─", 2, -1], ["╭─ links-fr ─", 2, -1]];
/** The card of the agent search, and what it launched under it. */
const CARD = [28, 10, 52, 9];

/**
 * What happens, in order. `ask` is asked of `who.py`, `key` is pressed, `see` waits for words, `hold`
 * waits so many seconds, `shot` takes a picture: its name, its part of the screen, and its marks. A mark
 * is `[words, right, down]`: so many cells from the first letter of these words, to the left when
 * `right` is negative. The number of a mark is its place in the list.
 */
const STORY = [
  // A new home is asked two things once: what volee does by itself (Enter keeps "volee proposes"), and
  // the language of the AI (Escape keeps the guess).
  { ask: ["worker", "links", "Fix the dead links of the guide in docs/guide.md."] },
  { see: "good practice" }, { hold: 2 }, { key: "Enter" }, { see: "The language of the AI" }, { hold: 2 }, { key: "Escape" }, { hold: 1 },
  { ask: ["works", "links"] },
  { ask: ["commits", "links", "fix: repair two dead links", "guide.md"] },
  { ask: ["uses", "links", "Edit", '{"file_path":"docs/guide.md"}'] },
  { see: "+1 −0 ↑1" }, { key: "g" }, { see: "M Messages" },
  { shot: "one", part: WHOLE, marks: [["▣ MISSION links", -6, 0], ["▣ links", 8, 0], ["where    a terminal", 10, 1], ["q quit", 8, 0]] },
  { key: "+" }, { see: "a add an action" },
  { shot: "actions", part: [27, 1, 74, 7], marks: [["links · Fix", 60, 0], ["mission/links", 38, 0], ["● 1  Fix", 60, 1]] },
  { key: "Escape" }, { hold: 1 },

  // A second agent joins the mission, and its task names a file that the first one names too.
  { ask: ["worker", "links-fr", "Fix the same links in the French guide, docs/fr/guide.md, and the list in docs/guide.md.", "", "links"] },
  { ask: ["works", "links-fr"] },
  { see: "advice:" }, { key: "g" }, { hold: 6 },
  { shot: "two", part: [56, 1, 74, 27], marks: [["! answers", 11, 0], ...GROWN] },
  { shot: "before", part: BEFORE, marks: GROWN },
  { key: "!" }, { see: "y yes   n not now" },
  { shot: "advice", part: [27, 11, 76, 16], marks: [["About links", 13, 0], ["Seen:", 67, 0], ["Why:", 67, 0], ["y  yes:", 53, 0], ["a  always:", 66, 0], ["y yes   n not now", 46, 0]] },
  // The yes: the interface asks the daemon to give the mission a coordinator, then starts its session.
  // Here the two are asked as the interface asks them, for the session is a played one.
  { key: "Escape" }, { hold: 1 },
  { ask: ["asked", "mission.grow", '{"mission":"links","name":"links-coordinator","cwd":"$SHOP"}'] },
  { ask: ["coordinator"] }, { ask: ["works", "links-coordinator"] },
  { see: "▣ links-coordinator" }, { key: "g" }, { hold: 6 },
  { shot: "after", part: AFTER, marks: GROWN },

  // A lead, a mission that it asked for, and a session started by hand in a terminal.
  { ask: ["lead", "lead-shop", "Look after the shop."] },
  { ask: ["worker", "search", "Make the search of the shop faster.", "lead-shop"] },
  { ask: ["works", "search"] },
  { ask: ["commits", "search", "feat: index the names", "search.md"] },
  { ask: ["commits", "search", "test: time the search", "search.md"] },
  { ask: ["alone", "try-cache"] }, { ask: ["works", "try-cache"] },
  { see: "ON THEIR OWN" }, { see: "+2 −0 ↑2" }, { key: "g" }, { hold: 6 },
  { shot: "lead", part: [27, 1, 103, 31], marks: [["◆ LEAD lead-shop", -5, 0], ["▣ MISSION search", 0, -1], ["Without a lead", 0, -1], ["On their own ─", -3, 0]] },
  { shot: "rail", part: [0, 2, 30, 35], marks: [["◆ lead-shop", 13, 0], ["▣ search", 10, 0], ["try-cache", 11, 0], ["where    a terminal", 10, 2]] },

  // What an agent launched: commands in the background, a subagent, and a command that failed.
  { ask: ["runs", "search", "npm run dev"] }, { ask: ["runs", "search", "npm run lint"] }, { ask: ["runs", "search", "npm run build"] },
  { ask: ["runs", "search", "npm test"] }, { ask: ["launches", "search", "reads the index"] },
  { ask: ["breaks", "search", "npm test"] },
  { see: "failed" }, { select: "search" }, { hold: 3 },
  { shot: "launched", part: CARD, marks: [["▷2", 0, -1], ["failed", 7, 0], ["Explore", 42, 0], ["Explore", 42, 1]] },
  { key: "O" }, { see: "launched by search" }, { hold: 4 },
  { shot: "launched-window", part: [1, 1, 74, 13], marks: [["▸ npm test", 22, 0], ["npm run dev", 22, 0], ["Explore", 22, 0], ["$ npm test", 14, 0]] },
  { key: "Escape" }, { hold: 1 },

  // It asks for a permission: the card of an agent that waits for the person.
  { ask: ["asks", "search", "npm publish"] },
  { see: "◉ permission" }, { hold: 3 },
  { shot: "card", part: CARD, marks: [["▣ MISSION search", 0, -1], ["▷2", 0, -1], ["◉ permission", 0, -1], ["npm publish", 13, 0], ["+2 −0 ↑2", 10, 0], ["Last did:", 28, 0], ["Explore", 42, 1]] },

  // A second lead: the tabs.
  { ask: ["lead", "lead-docs", "Look after the guide."] },
  { see: "2  lead-docs" }, { hold: 3 },
  { shot: "tabs", part: [27, 2, 88, 8], marks: [] },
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
    for (const step of STORY) {
      if (step.ask) await agents.ask(...step.ask.map((word) => word.replace("$SHOP", agents.world.shop)));
      else if (step.key) await terminal.press(step.key);
      else if (step.hold) await sleep(step.hold);
      else if (step.see) await see(step.see);
      else if (step.select) {
        // The arrows go from card to card: down, until the panel under the rail has the name.
        for (let times = 0; !wordsOf(await screen()).includes(`╭─ ${step.select} ─`); times++) {
          if (times > 12) throw new Error(`no arrow reaches ${step.select}`);
          await terminal.press("Down"); await sleep(0.5);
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
        const cut = left || top || width < COLUMNS || height < ROWS;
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

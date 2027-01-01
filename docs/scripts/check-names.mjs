// Every command, option, key, setting and variable the pages name exists in
// volee, and every one that exists for people is in the reference pages.
//
//   node scripts/check-names.mjs --volee <binary> [--source <checkout or git ref>]
//
// Commands and options come from the program itself (`--help`, all the way down).
// Everything else is read in the Rust sources, by default those of this checkout.
// VOLEE_BIN and VOLEE_SOURCE say the same as the two options.

import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";

import { pages, report, repository } from "./check-pages.mjs";
import { functions, keysOf, openSource, read, rustFiles, structs } from "./check-rust.mjs";
import { INTERNAL_VARIABLES, NO_KEYS, OTHER_VARIABLES, SCREENS, UNWRITTEN } from "./check-names-list.mjs";

const { values: options } = parseArgs({
  options: { volee: { type: "string" }, source: { type: "string" }, dump: { type: "boolean" } },
});
const binary = options.volee ?? process.env.VOLEE_BIN;
if (!binary || !existsSync(binary)) {
  console.error("names: give the program to compare with: --volee <binary>, or VOLEE_BIN.");
  process.exit(2);
}
const source = openSource(options.source ?? process.env.VOLEE_SOURCE ?? repository, repository);
const rust = (path) => read(join(source, "crates", path));

const problems = [];
const wrong = (page, at, what) => problems.push(`${page.name}:${at} ${what}`);
const missing = (page, what) => problems.push(`${page}: ${what}`);

// ---- What volee has ----

/** `{ "agents setup": { commands, options } }`, "" being volee itself. */
function commandsOf(program) {
  // Nothing of the person's: a home of its own, that goes at the end.
  const home = mkdtempSync(join(tmpdir(), "volee-help-"));
  const env = {
    HOME: home,
    PATH: "/usr/bin:/bin",
    VOLEE_CONFIG_DIR: join(home, "config"),
    VOLEE_STATE_DIR: join(home, "state"),
    COLUMNS: "200",
  };
  const found = new Map();
  const walk = (path) => {
    const help = execFileSync(resolve(program), [...path, "--help"], {
      env, cwd: home, encoding: "utf8", timeout: 10_000,
    });
    const part = (title) => help.split(new RegExp(`^${title}:$`, "m"))[1]?.split(/^\S/m)[0] ?? "";
    const commands = [...part("Commands").matchAll(/^ {2}([a-z][\w-]*)/gm)]
      .map((match) => match[1])
      .filter((name) => name !== "help");
    const flags = [...part("Options").matchAll(/^ {2,6}(-\w)?(?:, )?(--[\w-]+)?/gm)]
      .flatMap((match) => [match[1], match[2]])
      .filter(Boolean);
    const argued = /^Usage:.*[<[](?!COMMAND|OPTIONS)[A-Z]/m.test(help);
    found.set(path.join(" "), { commands, options: new Set(flags), argued });
    for (const command of commands) walk([...path, command]);
  };
  try {
    walk([]);
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
  return found;
}

/** The dotted names of a struct, down to its scalars. */
function namesOf(all, name, prefix = "") {
  const names = new Set();
  for (const field of all[name]) {
    if (field.skipped || field.type === "Ignored") continue;
    if (field.flat) {
      const inner = field.type.match(/(\w+)$/)[1];
      for (const one of namesOf(all, inner, prefix)) names.add(one);
      continue;
    }
    const own = `${prefix}${field.name}`;
    names.add(own);
    const map = field.type.match(/^BTreeMap<String, (\w+)>/);
    const list = field.type.match(/^Vec<(\w+)>/);
    const inner = map?.[1] ?? list?.[1] ?? (field.type === "Hooks" ? "HooksFile" : field.type);
    if (!all[inner] || inner === "QuietHours") continue;
    for (const one of namesOf(all, inner, `${own}.${map ? "<name>." : ""}`)) names.add(one);
  }
  return names;
}

const config = structs(rust("volee-config/src/lib.rs"));
const configKeys = namesOf(config, "Config");
// The settings chosen in volee have a few names of their own.
for (const match of rust("volee-config/src/settings.rs").text.matchAll(/\b(?:spec\(|key: )"([a-z_.]+)"/g)) {
  configKeys.add(match[1]);
}

const ruleTypes = ["editor", "settings", "types"].reduce(
  (all, name) => Object.assign(all, structs(rust(`volee-rules/src/${name}.rs`))), {},
);
const ruleKeys = namesOf(ruleTypes, "Settings");
const changeFields = namesOf(ruleTypes, "ChangeView");
const factFields = namesOf(ruleTypes, "FinishedFacts");
const ruleFunctions = rust("volee-rules/src/settings.rs").text
  .match(/FUNCTION_KEYS[^=]*= \[([^\]]*)\]/)[1].match(/\w+/g);
const helpers = new Set();
for (const match of rust("volee-rules/src/sandbox.rs").text.matchAll(/\b(volee|default)\.set\(\s*"(\w+)"/g)) {
  helpers.add(match[1] === "volee" ? `volee.${match[2]}` : `volee.default.${match[2]}`);
}

const variables = new Set();
for (const path of rustFiles(join(source, "crates"))) {
  if (/\/tests?\/|tests?\.rs$|build\.rs$/.test(path)) continue;
  for (const match of read(path).text.matchAll(/"(VOLEE_[A-Z_]+)["=]/g)) variables.add(match[1]);
}

/** `space a w` for every action of the menu, with its word. */
function menu() {
  const { text } = rust("volee-tui/src/leader.rs");
  const lists = {};
  for (const match of text.matchAll(/const (\w+): &\[Entry\] = &\[([\s\S]*?)\n\];/g)) {
    lists[match[1]] = [...match[2].matchAll(
      /\b(go|group)\(\s*'(.)',\s*"([^"]*)",\s*"[^"]*",\s*(\w+)/g,
    )].map(([, kind, key, word, to]) => ({ key, word, group: kind === "group" ? to : null }));
  }
  const found = new Map();
  const walk = (list, path) => {
    for (const { key, word, group } of lists[list]) {
      if (group) walk(group, `${path} ${key}`);
      else found.set(`${path} ${key}`, word);
    }
  };
  walk("ROOT", "space");
  return found;
}
const sequences = menu();

const readers = new Map();
/**
 * The keys of one function: `app.rs:press`; some of them: `app.rs:press[c o]`;
 * one that has a name: `act/mod.rs:BUILDS`; of a whole file: `gestures.rs`.
 */
function keysIn(place) {
  const [, path, name, only] = place.match(/^([^:[]+)(?::(\w+))?(?:\[(.*)\])?$/);
  if (only) {
    const these = keysIn(name ? `${path}:${name}` : path);
    for (const key of only.split(" ")) {
      if (!these.has(key)) throw new Error(`${place}: \`${key}\` is not read there any more: see check-names-list.mjs`);
    }
    return new Set(only.split(" "));
  }
  if (!readers.has(path)) {
    const file = rust(`volee-tui/src/${path}`);
    readers.set(path, { file, functions: functions(file) });
  }
  const { file, functions: all } = readers.get(path);
  if (!name) {
    const keys = [...file.text.matchAll(/Key::Char\('(.)'\)/g)].map((m) => (m[1] === " " ? "space" : m[1]));
    return new Set(/Key = Key::Enter/.test(file.text) ? [...keys, "enter"] : keys);
  }
  const constant = file.text.match(new RegExp(`const ${name}: char = '(.)'`));
  if (constant) return new Set([constant[1]]);
  const found = all.filter((one) => one.name === name);
  if (found.length === 0) throw new Error(`${place} is not in the code any more: see check-names-list.mjs`);
  // `if c == 'O'` names a key too, and so does `('h', _) =>`.
  const compared = found.flatMap((one) => [...one.body.matchAll(/\bc == '([!-~])'|\('([!-~])', (?:_|true)\) =>/g)].map((match) => match[1] ?? match[2]));
  return new Set(found.flatMap((one) => [...keysOf(one)]).concat(compared));
}

// ---- What the pages say ----

const all = pages();
const reference = (name) => {
  const found = all.find((one) => new RegExp(`^reference/${name}\\.mdx?$`).test(one.name));
  if (!found) missing(`reference/${name}`, "the page is not there");
  return found;
};

/** Every `volee …` a page writes, in code, with the words that follow. */
function* commandLines(page) {
  const cut = (text) => text.split(/\s(?:&&|\|\||\||;|#|>)\s|\s#/)[0];
  for (const { at, text, section } of page.spans) {
    if (/^volee(\s|$)/.test(text)) yield { at, section, text: cut(text) };
  }
  for (const { language, lines, section } of page.blocks) {
    if (!/^(sh|bash|shell|console|fish|zsh)$/.test(language)) continue;
    let joined = "";
    for (const { at, text } of lines) {
      joined += text.replace(/\\$/, " ");
      if (text.endsWith("\\")) continue;
      for (const match of joined.matchAll(/(?:^|&&|\||;|\$)\s*((?:[A-Z_]+=\S+ )*)(volee(?:\s.*)?)$/g)) {
        yield { at, section, text: cut(match[2]) };
      }
      joined = "";
    }
  }
}

/** The command a line runs, its options, and what is wrong in it. */
function parse(text, commands) {
  const bare = text.replace(/"[^"]*"|'[^']*'/g, '"…"').replace(/[[\]]/g, " ");
  // After `--`, the words are those of another command.
  const words = bare.split(/\s+--\s/)[0].split(/\s+/).filter(Boolean).slice(1);
  let paths = [""];
  const flags = [];
  let argued = false;
  for (const word of words) {
    if (/^-/.test(word)) {
      flags.push(...word.split("|").map((flag) => flag.split("=")[0].replace(/[.…,]+$/, "")));
      continue;
    }
    if (argued || flags.length > 0) continue;
    const next = word.split("|").map((name) => name.replace(/[.,:…]+$/, ""));
    const here = paths.length === 1 ? commands.get(paths[0]) : null;
    if (here && next.every((name) => here.commands.includes(name))) {
      paths = next.map((name) => (paths[0] ? `${paths[0]} ${name}` : name));
      continue;
    }
    // `volee link <session> lead`: what is asked for comes before the command.
    if (here?.commands.length > 0 && (here.argued || /^</.test(word))) continue;
    argued = true;
    if (here && here.commands.length > 0 && /^[a-z]/.test(word)) {
      return { error: `\`volee ${[paths[0], word].join(" ").trim()}\` is no command of volee` };
    }
  }
  const unknown = flags.find((flag) => !/^-h$|^--help$|^-{1,2}$/.test(flag)
    && !paths.some((path) => commands.get(path).options.has(flag)));
  if (unknown) return { error: `\`${unknown}\` is no option of \`volee ${paths[0]}\`` };
  return { paths, flags };
}

const commands = commandsOf(binary);
const commandPage = reference("commands");
const written = new Map();
for (const page of all) {
  for (const { at, text, section } of commandLines(page)) {
    const { error, paths, flags } = parse(text, commands);
    if (error) wrong(page, at, error);
    else if (page === commandPage) {
      for (const path of paths) {
        if (!written.has(path)) written.set(path, { flags: new Set(), sections: new Set() });
        for (const flag of flags) written.get(path).flags.add(flag);
        written.get(path).sections.add(section.join(" > "));
      }
    }
  }
}
if (commandPage) {
  for (const [path, { commands: inner, options: flags }] of commands) {
    if (path === "" || (inner.length > 0 && inner.some((one) => written.has(`${path} ${one}`)))) {
      if (!written.has(path)) continue;
    }
    if (UNWRITTEN[`volee ${path}`]) continue;
    if (!written.has(path)) {
      missing("reference/commands", `\`volee ${path}\` exists and is not written`);
      continue;
    }
    const { flags: named, sections } = written.get(path);
    for (const { text, section } of commandPage.spans) {
      if (/^-/.test(text) && sections.has(section.join(" > "))) {
        for (const flag of text.split(/[\s|=]/)) named.add(flag);
      }
    }
    for (const flag of flags) {
      if (/^-(h|V|-help|-version)$/.test(flag) || !flag.startsWith("--")) continue;
      if (!named.has(flag) && !UNWRITTEN[`volee ${path} ${flag}`]) {
        missing("reference/commands", `\`${flag}\` of \`volee ${path}\` exists and is not written`);
      }
    }
  }
}

/** The dotted names a Lua table sets. Functions are skipped whole. */
function* luaKeys(lines) {
  // Without a `return {`, the lines are what goes inside.
  const stack = lines.some(({ text }) => /\breturn\b/.test(text)) ? [] : [null];
  let inside = 0;
  let pending = null;
  for (const { at, text } of lines) {
    const bare = text.replace(/--.*$/, "").replace(/"[^"]*"/g, '""');
    for (const [word] of bare.matchAll(/[A-Za-z_]\w*|[{}=(),]/g)) {
      if (/^(function|if|do)$/.test(word)) inside += 1;
      else if (word === "end") inside -= 1;
      if (inside > 0) continue;
      if (/^\w+$/.test(word)) pending = word;
      else if (word === "=") {
        if (stack.length > 0 && pending) {
          yield { at, key: [...stack.slice(1), pending].filter(Boolean).join(".") };
        }
        stack.next = pending;
      } else if (word === "{") {
        stack.push(stack.next ?? null);
        stack.next = pending = null;
      } else if (word === "}") {
        stack.pop();
        stack.next = pending = null;
      } else if (word === ",") stack.next = pending = null;
    }
  }
}

const settingsPage = reference("settings");
const rulesPage = reference("rules");
const variablesPage = reference("environment");
const sections = new Set([...configKeys].map((key) => key.split(".")[0]));
// `practice` is a table whose keys are positions, names of practices, of projects and of missions.
const plain = (key) => key.replace(/^repos\.[^.]+$/, "repos").replace(/^repos\.[^.]+/, "repos.<name>").replace(/^practice\..+$/, "practice");
const settingsWritten = new Set();
const rulesWritten = new Set();

for (const page of all) {
  const rules = page === rulesPage;
  const known = (key) => (!rules && configKeys.has(plain(key))) || ruleKeys.has(key);
  const note = (key) => {
    (rules ? rulesWritten : page === settingsPage ? settingsWritten : new Set()).add(plain(key));
  };
  for (const { at, text } of page.spans) {
    if (/^volee\.(?!sock|db)\w+/.test(text)) {
      const helper = text.match(/^[\w.]+/)[0];
      if (!helpers.has(helper)) wrong(page, at, `\`${helper}\` is no helper of the rules`);
      if (rules) rulesWritten.add(helper);
    } else if (/^[a-z_]+(\.(<\w+>|[\w-]+))+$/.test(text) && !/\.(json|lua|md|html|sh|db|log|toml|rs|local|sock)$/.test(text)) {
      const first = text.split(".")[0];
      if (!sections.has(first) && !ruleKeys.has(first)) continue;
      if (known(text)) note(text);
      else wrong(page, at, `\`${text}\` is no setting of volee`);
    } else if (/^[a-z_]+$/.test(text) && (known(text) || rules)) note(text);
    for (const [name] of text.matchAll(/\bVOLEE_[A-Z_]+/g)) {
      if (!variables.has(name) && !OTHER_VARIABLES[name]) wrong(page, at, `\`${name}\` is no variable of volee`);
    }
  }
  for (const { at, cells, section } of page.rows) {
    const key = cells[0].match(/^`([a-z_]+)`/)?.[1];
    const under = section.at(-1)?.toLowerCase();
    const parts = rules ? new Set([...ruleKeys].map((one) => one.split(".")[0])) : sections;
    if (!(rules || page === settingsPage) || !key || !parts.has(under)) continue;
    for (const [, one] of cells[0].matchAll(/`([a-z_]+)`/g)) {
      const name = under === "repos" ? `repos.<name>.${one}` : `${under}.${one}`;
      if (known(name)) note(name);
      else if (!known(one)) wrong(page, at, `\`${one}\` is no setting under \`${under}\``);
    }
  }
  for (const { language, lines } of page.blocks) {
    if (language !== "lua") continue;
    for (const { at, key } of luaKeys(lines)) {
      if (known(key) || ruleFunctions.includes(key)) note(key);
      else wrong(page, at, `\`${key}\` is no setting of volee`);
    }
  }
}
const covered = (names, page, have) => {
  for (const name of names) {
    // A table is written when something in it is.
    // The four kinds of sound have the same settings: said of one is said of all.
    const kinds = /^sound\.(question|permission|opinion|finished)\./;
    const same = (one) => one.replace(kinds, "sound.<kind>.");
    const inside = [...have].some((one) => same(one) === same(name) || one.startsWith(`${name}.`));
    if (!inside && !UNWRITTEN[name]) missing(page, `\`${name}\` exists and is not written`);
  }
};
if (settingsPage) covered(configKeys, "reference/settings", settingsWritten);
if (rulesPage) {
  covered(ruleKeys, "reference/rules", rulesWritten);
  covered([...ruleFunctions, ...helpers], "reference/rules", new Set([...rulesWritten,
    ...rulesPage.spans.map(({ text }) => text.split("(")[0])]));
  const words = new Set(rulesPage.spans.flatMap(({ text }) => text.match(/\w+/g) ?? []));
  for (const field of [...changeFields, ...factFields]) {
    const name = field.split(".").at(-1);
    if (!words.has(name)) missing("reference/rules", `the field \`${name}\` exists and is not written`);
  }
}
if (variablesPage) {
  const words = variablesPage.lines.join("\n");
  for (const name of variables) {
    if (!INTERNAL_VARIABLES[name] && !new RegExp(`\\b${name}\\b`).test(words)) {
      missing("reference/environment", `\`${name}\` exists and is not written`);
    }
  }
}

// ---- Keys ----

const SIGNS = {
  "↵": "enter", "⏎": "enter", "␣": "space", "↑": "up", "↓": "down", "←": "left", "→": "right",
  "⇥": "tab", "⇧⇥": "shift+tab", "⌫": "backspace", escape: "esc", return: "enter",
};
const spelled = (key) => SIGNS[key] ?? key;
/** The keys a table cell or a piece of code writes: `ctrl+d`, `space a w`, `1` to `9`. */
function keysWritten(cell) {
  const keys = [];
  const range = /`(\d)`(?: to | ?[-–] ?)`(\d)`/g;
  for (const [, from, to] of cell.matchAll(range)) {
    for (let digit = Number(from); digit <= Number(to); digit++) keys.push(String(digit));
  }
  for (const [, text] of cell.replace(range, "").matchAll(/`([^`]+)`/g)) {
    if (/^[↑↓←→]{2,}$/.test(text)) keys.push(...[...text].map(spelled));
    else if (text === "hjkl") keys.push(..."hjkl");
    else if (/^(space|␣) ./.test(text)) keys.push(text.replace("␣", "space"));
    else if (/^page (up|down)$/.test(text)) keys.push(text);
    else keys.push(...text.split(" ").map(spelled));
  }
  return keys;
}
/** The key to look for in the code: `ctrl+d` is read there as `d`. */
const inCode = (key) => (/^shift\+tab$/.test(key) ? key : /^page (up|down)$/.test(key) ? key.replace(" ", "") : spelled(key.replace(/^(ctrl|alt|shift)\+(?=.)/, "")));

const keysPage = reference("keys");
const everyKey = new Set(rustFiles(join(source, "crates/volee-tui/src"))
  .filter((path) => !/tests?\.rs$|\/tests\//.test(path))
  .flatMap((path) => functions(read(path)).flatMap((one) => [...keysOf(one)]))
  .concat([...keysIn("gestures.rs")])
  // A key held in a named constant: `const KEY: char = 'U';`.
  .concat(rustFiles(join(source, "crates/volee-tui/src"))
    .filter((path) => !/tests?\.rs$|\/tests\//.test(path))
    .flatMap((path) => [...read(path).text.matchAll(/const [A-Z_]+: char = '([!-~])'/g)].map((match) => match[1]))));
if (options.dump) {
  for (const [title, { read: places }] of Object.entries(SCREENS)) {
    console.log(`${title}: ${[...new Set(places.flatMap((place) => [...keysIn(place)]))].join(" ")}`);
  }
}
if (keysPage) {
  const menuWritten = new Set();
  const byScreen = new Map();
  const unknown = new Set();
  for (const { at, cells, section, header } of keysPage.rows) {
    if (!/^(keys?|in \w+)$/i.test(header[0])) continue;
    const title = [...section].reverse().find((one) => SCREENS[one]) ?? section.at(-1) ?? "First of all";
    const screen = SCREENS[title];
    if (NO_KEYS.includes(title)) continue;
    if (!screen) {
      if (!unknown.has(title)) wrong(keysPage, at, `no screen is called "${title}" in check-names-list.mjs`);
      unknown.add(title);
      continue;
    }
    if (!byScreen.has(title)) byScreen.set(title, new Set());
    const have = new Set(screen.read.flatMap((place) => [...keysIn(place)]));
    for (const key of keysWritten(cells[0])) {
      if (key.startsWith("space ")) {
        if (sequences.has(key)) menuWritten.add(key);
        else wrong(keysPage, at, `\`${key}\` is not in the menu`);
      } else {
        byScreen.get(title).add(inCode(key));
        if (!have.has(inCode(key))) wrong(keysPage, at, `\`${key}\` does nothing in "${title}"`);
      }
    }
  }
  // What a sentence of the section says counts as written, `1` to `9` too.
  const said = keysPage.spans.map(({ text }, at) => {
    const next = keysPage.spans[at + 1];
    return next?.at === keysPage.spans[at].at && /^\d$/.test(text) && /^\d$/.test(next.text)
      ? { ...keysPage.spans[at], text: [..."123456789"].filter((digit) => digit >= text && digit <= next.text).join(" ") }
      : keysPage.spans[at];
  });
  for (const { text, section } of said) {
    for (const [title, keys] of byScreen) {
      if (section.includes(title)) for (const key of keysWritten(`\`${text}\``)) keys.add(inCode(key));
    }
  }
  for (const [title, screen] of Object.entries(SCREENS)) {
    if (!byScreen.has(title)) {
      missing("reference/keys", `the screen "${title}" has no table`);
      continue;
    }
    for (const key of new Set(screen.read.flatMap((place) => [...keysIn(place)]))) {
      if (!byScreen.get(title).has(key) && !screen.besides?.[key]) {
        missing("reference/keys", `\`${key}\` of "${title}" exists and is not written`);
      }
    }
  }
  for (const [sequence, word] of sequences) {
    if (!menuWritten.has(sequence)) missing("reference/keys", `\`${sequence}\` (${word}) exists and is not written`);
  }
}
for (const page of all) {
  for (const { at, text } of page.spans) {
    if (/^(space|␣)( \S){1,2}$/.test(text)) {
      const sequence = text.replace("␣", "space");
      const group = [...sequences.keys()].some((one) => one.startsWith(`${sequence} `));
      if (!group && !sequences.has(sequence)) wrong(page, at, `\`${text}\` is not in the menu`);
    } else if (page !== keysPage && (/^[A-Za-z?,./+\][]$/.test(text) || /^(ctrl|alt)\+\w$/.test(text))) {
      if (!everyKey.has(inCode(text))) wrong(page, at, `\`${text}\` is no key of volee`);
    }
  }
}

report("names", problems, `${commands.size - 1} commands, ${configKeys.size} settings, ${ruleKeys.size} rules, ${everyKey.size} keys, ${sequences.size} actions of the menu`);

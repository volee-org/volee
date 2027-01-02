// Reads names out of the Rust sources of volee, without building them.
//
// It is no Rust parser: it blanks out comments and strings, matches braces, and
// reads the few shapes these files use. What it cannot read, it refuses.

import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** The sources to compare with: a checkout, or a git ref unpacked in a folder that goes at exit. */
export function openSource(source, repository) {
  if (existsSync(join(source, "crates"))) return source;
  const folder = mkdtempSync(join(tmpdir(), "volee-source-"));
  process.on("exit", () => rmSync(folder, { recursive: true, force: true }));
  const archive = execFileSync("git", ["archive", source, "crates"], {
    cwd: repository,
    maxBuffer: 1 << 30,
  });
  execFileSync("tar", ["-x", "-C", folder], { input: archive });
  return folder;
}

export function rustFiles(folder) {
  return readdirSync(folder, { recursive: true })
    .map((name) => join(folder, name))
    .filter((path) => path.endsWith(".rs") && statSync(path).isFile())
    .sort();
}

/**
 * The text with comments, and the inside of strings, turned into spaces: the
 * offsets stay the same. Characters such as 'x' are kept, braces in them hidden.
 */
export function code(text) {
  const out = text.split("");
  const blank = (from, to) => {
    for (let at = from; at < to; at++) if (out[at] !== "\n") out[at] = " ";
  };
  let at = 0;
  while (at < text.length) {
    if (text.startsWith("//", at)) {
      const end = text.indexOf("\n", at);
      blank(at, end < 0 ? text.length : end);
      at = end < 0 ? text.length : end;
    } else if (text.startsWith("/*", at)) {
      const end = text.indexOf("*/", at) + 2;
      blank(at, end);
      at = end;
    } else if (/^b?r#*"/.test(text.slice(at, at + 8)) && !/\w/.test(text[at - 1] ?? " ")) {
      const open = text.slice(at).match(/^b?r(#*)"/);
      const end = text.indexOf(`"${open[1]}`, at + open[0].length);
      blank(at + open[0].length, end);
      at = end + 1 + open[1].length;
    } else if (text[at] === '"') {
      let end = at + 1;
      while (text[end] !== '"') end += text[end] === "\\" ? 2 : 1;
      blank(at + 1, end);
      at = end + 1;
    } else if (text[at] === "'") {
      const character = text.slice(at).match(/^'(\\u\{[^}]*\}|\\.|[^\\'])'/u);
      if (character && /[{}()"/]/.test(character[0])) blank(at + 1, at + character[0].length - 1);
      at += character ? character[0].length : 1;
    } else at += 1;
  }
  return out.join("");
}

/** The offset after the bracket that closes the one at `open`. */
function closing(blanked, open) {
  const pairs = { "{": "}", "(": ")", "[": "]" };
  let depth = 0;
  for (let at = open; at < blanked.length; at++) {
    if (blanked[at] === blanked[open]) depth += 1;
    else if (blanked[at] === pairs[blanked[open]] && --depth === 0) return at + 1;
  }
  throw new Error("a bracket is never closed");
}

/** A file without its tests. */
export function read(path) {
  const text = readFileSync(path, "utf8");
  const blanked = code(text);
  const tests = blanked.search(/#\[cfg\(test\)\]\s*mod \w+ \{/);
  return tests < 0
    ? { path, text, blanked }
    : { path, text: text.slice(0, tests), blanked: blanked.slice(0, tests) };
}

/** The functions of a file: name, and their body as written and blanked. */
export function functions(file) {
  const found = [];
  for (const match of file.blanked.matchAll(/\bfn (\w+)/g)) {
    const open = file.blanked.indexOf("{", match.index);
    const semicolon = file.blanked.indexOf(";", match.index);
    if (open < 0 || (semicolon >= 0 && semicolon < open)) continue;
    const end = closing(file.blanked, open);
    found.push({
      name: match[1],
      body: file.text.slice(open, end),
      blanked: file.blanked.slice(open, end),
    });
  }
  return found;
}

/** The fields of the structs of a file: `{ Name: [{ name, type, skipped, flat }] }`. */
export function structs(file) {
  const found = {};
  for (const match of file.blanked.matchAll(/\bstruct (\w+)[^{;(]*\{/g)) {
    const open = match.index + match[0].length - 1;
    const end = closing(file.blanked, open);
    const blanked = file.blanked.slice(open + 1, end - 1);
    const written = file.text.slice(open + 1, end - 1);
    const fields = [];
    const field = /((?:#\[[^\]]*\]\s*)*)(?:pub(?:\([^)]*\))? )?(\w+):\s*([^,<]+(?:<.*>)?)(?:,|\s*$)/g;
    for (const one of blanked.matchAll(field)) {
      const attributes = written.slice(one.index, one.index + one[1].length);
      const renamed = attributes.match(/rename = "([^"]*)"/);
      fields.push({
        name: renamed ? renamed[1] : one[2],
        type: one[3].trim(),
        skipped: /serde\(skip\)/.test(attributes),
        flat: /serde\(flatten\)/.test(attributes),
      });
    }
    found[match[1]] = fields;
  }
  return found;
}

const NAMED = {
  Enter: "enter", Esc: "esc", Tab: "tab", BackTab: "shift+tab", Backspace: "backspace",
  Delete: "delete", Up: "up", Down: "down", Left: "left", Right: "right", Home: "home",
  End: "end", PageUp: "pageup", PageDown: "pagedown",
};

/** The keys a piece of code names with `KeyCode`. */
export function keysOf(piece) {
  const keys = new Set();
  for (const match of piece.blanked.matchAll(/KeyCode::(\w+)(\()?/g)) {
    if (match[1] === "Char" && match[2]) {
      const open = match.index + match[0].length - 1;
      const inside = piece.body.slice(open + 1, closing(piece.blanked, open) - 1);
      const between = /'(\w)'\.\.='(\w)'/g;
      for (const range of inside.matchAll(between)) {
        for (let at = range[1].charCodeAt(0); at <= range[2].charCodeAt(0); at++) {
          keys.add(String.fromCharCode(at));
        }
      }
      for (const one of inside.replace(between, "").matchAll(/'(\\.|[^\\])'/gu)) {
        keys.add(one[1] === " " ? "space" : one[1].replace("\\", ""));
      }
    } else if (NAMED[match[1]]) keys.add(NAMED[match[1]]);
  }
  // `match c { 'n' | 'N' => … }`, and `Self::Messages => 'M'`.
  for (const match of piece.body.matchAll(/(?<!\w)'([^\\])'(?=\s*(?:\||=>|if ))|=> '([^\\])'/gu)) {
    const key = match[1] ?? match[2];
    keys.add(key === " " ? "space" : key);
  }
  return keys;
}

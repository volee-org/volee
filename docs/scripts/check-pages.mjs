// Reads the pages as they are written: their headings, code and tables.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join, relative } from "node:path";

export const docs = fileURLToPath(new URL("..", import.meta.url));
export const repository = fileURLToPath(new URL("../..", import.meta.url));
/** The pages; VOLEE_PAGES names another folder, to try a check on other pages. */
export const content = process.env.VOLEE_PAGES ?? join(docs, "src/content/docs");

/** Every page: its path in the content folder, and its lines. */
export function pages(folder = content) {
  if (!existsSync(folder)) return [];
  return readdirSync(folder, { recursive: true })
    .filter((name) => /\.mdx?$/.test(name))
    .sort()
    .map((name) => page(join(folder, name), name));
}

/**
 * One page: `spans` are the pieces of inline code, `blocks` the fenced ones,
 * `titles` its headings, `prose` its lines without the front matter and the code.
 * Each has the `section` it is in: the headings above it, the nearest last.
 */
export function page(path, name = relative(content, path)) {
  const lines = readFileSync(path, "utf8").split("\n");
  const spans = [];
  const blocks = [];
  const rows = [];
  const headings = [];
  const titles = [];
  const prose = [];
  let block = null;
  let front = lines[0] === "---";
  let header = null;
  // A piece of inline code may go on on the next line of its paragraph.
  let paragraph = [];
  const spansOf = () => {
    const text = paragraph.map((one) => one.text).join("\n");
    for (const span of text.matchAll(/(`+)([^`]|[^`][^]*?[^`])\1(?!`)/g)) {
      const { at, section } = paragraph[text.slice(0, span.index).split("\n").length - 1];
      spans.push({ at, text: span[2].replace(/\s+/g, " ").trim(), section });
    }
    paragraph = [];
  };
  lines.forEach((line, index) => {
    const at = index + 1;
    if (front) {
      if (at > 1 && line === "---") front = false;
      return;
    }
    const fence = line.match(/^\s*(`{3,}|~{3,})\s*(\w*)/);
    if (block) {
      if (fence && fence[1].startsWith(block.fence) && !fence[2]) block = null;
      else block.lines.push({ at, text: line });
      return;
    }
    if (fence) {
      spansOf();
      block = { fence: fence[1], language: fence[2], section: [...headings], lines: [], at };
      blocks.push(block);
      return;
    }
    prose.push({ at, text: line });
    const heading = line.match(/^(#{1,6})\s+(.*?)\s*(?:\{#.*\})?$/);
    if (heading) {
      spansOf();
      titles.push({ at, level: heading[1].length, text: heading[2] });
      headings.length = Math.max(0, heading[1].length - 2);
      headings.push(heading[2].replaceAll("`", ""));
    }
    const section = headings.filter(Boolean);
    const alone = /^\s*(\||$|[-*] |\d+\. )/.test(line);
    if (alone) spansOf();
    paragraph.push({ at, text: line, section });
    if (/^\s*(\||$)/.test(line)) spansOf();
    if (/^\s*\|/.test(line)) {
      const cells = line.trim().replace(/^\||\|$/g, "").split(/(?<!\\)\|/).map((cell) => cell.trim());
      if (!header) header = cells;
      else if (!/^:?-+:?$/.test(cells[0])) rows.push({ at, cells, header, section });
    } else header = null;
  });
  spansOf();
  return { path, name: name.replaceAll("\\", "/"), lines, spans, blocks, rows, titles, prose };
}

/** Prints what is wrong, and says how the check ends. */
export function report(title, problems, passed) {
  if (problems.length === 0) {
    console.log(`${title}: ${passed}`);
    return;
  }
  console.error(`${title}: ${problems.length} problem${problems.length > 1 ? "s" : ""}`);
  for (const problem of problems) console.error(`  ${problem}`);
  process.exitCode = 1;
}

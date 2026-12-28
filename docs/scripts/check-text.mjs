// The rules every text of the site keeps: no em dash, nothing of a person's
// computer, no personal data, no empty page and no page that waits.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { userInfo } from "node:os";
import { join } from "node:path";

import { page, pages, report, repository } from "./check-pages.mjs";
import { builtPages, readPage } from "./check-site.mjs";

const git = (...words) => execFileSync("git", words, { cwd: repository, encoding: "utf8" }).split("\n").filter(Boolean);

// The people of the repository, from its own history and from this computer:
// their names are not written here. Whole names only: a first name may be a word.
const people = new Set();
const machines = /^(root|runner|user|ubuntu|github|noreply|dependabot.*|actions.*)$/;
const known = (name, least) => {
  const one = name.trim().toLowerCase();
  if (one.length >= least && !machines.test(one)) people.add(one);
};
for (const line of git("log", "--format=%an%n%ae")) {
  if (line.includes("@")) known(line.split("@")[0].replace(/^\d+\+/, ""), 6);
  else if (/\s/.test(line)) known(line, 6);
}
known(userInfo().username, 3);
const letters = "\\p{L}\\p{N}";
const person = new RegExp(`(?<![${letters}])(${[...people].map((one) => one.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})(?![${letters}])`, "iu");

const RULES = [
  [/\u2014/, "an em dash (U+2014)"],
  // `/home/me` and `/Users/you` stand for the reader.
  [/(?:\/Users|\/home)\/(?!me\b|you\b|<|\.\.\.|…)[\w.-]+/, "a path of a person's computer"],
  [/[A-Z]:\\Users\\\w+/, "a path of a person's computer"],
  [/\/(?:private\/)?var\/folders\/\w+/, "a path of a person's computer"],
  [/[\w.+-]+@(?!example\.|users\.noreply)[\w-]+\.(?:com|org|net|io|fr|dev|app)\b/, "an e-mail address"],
  [/\b(?:gh[pousr]_\w{20,}|github_pat_\w{20,}|sk-[\w-]{20,}|xox[abp]-[\w-]{10,}|AKIA[0-9A-Z]{16})\b/, "a secret"],
];
const WAITS = /\b(coming soon|to be written|under construction|work in progress|lorem ipsum|todo:|tbd)\b|(?<!\p{L})(bientôt disponible|(?:page|section|traduction|contenu|suite) à venir|en construction)(?!\p{L})/iu;

const problems = [];
const look = (name, text) => {
  text.split("\n").forEach((line, index) => {
    for (const [rule, what] of RULES) {
      const found = line.match(rule);
      if (found) problems.push(`${name}:${index + 1} ${what}: "${found[0].slice(0, 60)}"`);
    }
  });
};

// What is written: the pages, the code of the site, the README.
const files = git("ls-files", "--cached", "--others", "--exclude-standard", "docs", "README.md")
  .filter((name) => !name.endsWith("package-lock.json"))
  .filter((name) => /\.(mdx?|astro|[cm]?[jt]s|css|json|html|svg|txt|yml|toml)$/.test(name));
for (const name of files) {
  try {
    look(name, readFileSync(join(repository, name), "utf8"));
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }
}
for (const one of [...pages(), page(join(repository, "README.md"), "README.md")]) {
  one.lines.forEach((line, index) => {
    const found = line.match(person);
    if (found) problems.push(`${one.name}:${index + 1} a person's name: "${found[0]}"`);
  });
}

// What is read: every page once built, whatever wrote it.
let count = 0;
for (const file of builtPages()) {
  const { onward, text, everything } = readPage(file);
  if (onward) continue;
  count += 1;
  look(file, everything);
  const words = text.split(" ").filter((word) => /[\p{L}\p{N}]/u.test(word)).length;
  if (words < 40 && file !== "404.html") problems.push(`${file}: an empty page (${words} words)`);
  // A decision or a roadmap may speak of the future; a page may not wait.
  if (!/^(adr|architecture|project)\//.test(file)) {
    const waits = everything.match(WAITS);
    if (waits) problems.push(`${file}: a page that waits: "${waits[0]}"`);
  }
}

report("text", problems, `${files.length} files and ${count} pages`);

// What no film may show. The names of this machine are read here, and written nowhere.
import { execFileSync } from "node:child_process";
import { hostname, userInfo } from "node:os";

const git = (key) => { try { return execFileSync("git", ["config", "--global", key], { encoding: "utf8" }).trim(); } catch { return ""; } };
const own = [userInfo().username, hostname().replace(/\..*/, ""), git("user.name"), git("user.email")].filter((word) => word.length > 2);
const literal = (word) => word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
// What volee itself says with one of those words, and that names nobody: the guided start warns that settings
// imposed by an organisation can turn hooks off.
const SAID_BY_VOLEE = [/Settings imposed by an organi[sz]ation/g];
const NEVER = [
  /[\w.+-]+@[\w-]+(\.[\w-]+)+/, /\/Users\/|\/private\/|\/var\/folders\//, /sk-ant-|oauth/i, /organi[sz]ation/i,
  ...own.map((word) => new RegExp(`(?<![\\p{L}\\d])${literal(word)}(?![\\p{L}\\d])`, "iu")),
];

/** Stops when the words of a screen say something private. `trial` is the folder that this very run made for its
    agents, under a name drawn at random: that value and no other one may be read. */
export function refuse(words, name, trial) {
  const lines = words.split("\n");
  // A word cut at the end of a line goes on in the next one: the frames between them are left out.
  const joined = lines.map((line) => line.replace(/^[\s│┃║|]+|[\s│┃║|]+$/g, "")).join("");
  const without = (text) => SAID_BY_VOLEE.reduce((left, said) => left.replace(said, "<volee>"), trial ? text.replaceAll(`${trial}/`, "<trial>/") : text);
  for (const word of NEVER) {
    if (word.test(without(lines.join("\n"))) || word.test(without(joined))) throw new Error(`${name}: the screen shows something private (${own.some((one) => word.source.includes(literal(one))) ? "a name of this machine" : word}). No film is made.`);
  }
}

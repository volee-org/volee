// What no film may show (films/guard.mjs). Nothing here needs a browser.
import { expect, test } from "@playwright/test";

import { refuse } from "../films/guard.mjs";

const TRIAL = "/private/tmp/vj-a1b2c3d4";
const says = (path) => `║  the checkout is as it was (git -C   ║\n║  ${path}   ║\n║  merge) failed with exit code 1)   ║`;
const shown = (words, trial) => () => refuse(words, "a film", trial);

test("a film shows the folder of its own trial, and no other one", () => {
  expect(shown(says(`${TRIAL}/shop-api`), TRIAL)).not.toThrow();
  expect(shown(says(`${TRIAL}/shop-api`)), "nobody said it is the trial").toThrow(/private/);
  for (const path of ["/private/tmp/vj-ffffffff/shop-api", `${TRIAL}0/shop-api`, "/private/etc/hosts", ["", "Users", "somebody", "notes"].join("/")]) {
    expect(shown(says(path), TRIAL), path).toThrow(/private/);
    expect(shown(`${says(`${TRIAL}/shop-api`)}\n${says(path)}`, TRIAL), `${path}, beside the trial`).toThrow(/private/);
  }
});

test("a film shows no address, no token and no folder cut between two lines", () => {
  for (const words of ["somebody@example.com", "sk-ant-xyz", "║ in /pri ║\n║ vate/etc ║", "The organization of"]) expect(shown(words, TRIAL), words).toThrow(/private/);
  expect(shown("Not merged, nothing changed: a conflict in README.md", TRIAL)).not.toThrow();
});

test("a film shows what volee itself says of an organisation, and no other sentence with the word", () => {
  expect(shown("┃  Settings imposed by an organisation can turn hooks  ┃\n┃  off.  ┃", TRIAL)).not.toThrow();
  expect(shown("┃  Settings imposed by an organisation can turn hooks  ┃\n┃  Organization: somebody  ┃", TRIAL)).toThrow(/private/);
});

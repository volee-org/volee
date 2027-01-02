"""A real volee and one agent that is played, for the film of a change that is read.

    python3 docs/films/diff.py path/to/volee

The same as `story.py`, with another change: files enough to go from one to the next, a file with two
changes far apart, and two things worth a remark. It is driven by `diff.mjs`.
"""
import os
import subprocess

import story

CART = (
    "import { lineTotal } from \"./price.js\";\n"
    "\n"
    "// The cart of one visitor: its lines and what they cost.\n"
    "export function total(cart) {\n"
    "  return cart.lines.reduce((sum, line) => sum + lineTotal(line), 0);\n"
    "}\n"
    "\n"
    "// Adds one thing, or counts one more of the same.\n"
    "export function add(cart, name, price) {\n"
    "  const line = cart.lines.find((one) => one.name === name);\n"
    "  if (line) line.count += 1;\n"
    "  else cart.lines.push({ name, price, count: 1 });\n"
    "}\n"
    "\n"
    "// Takes one thing out of the cart.\n"
    "export function remove(cart, name) {\n"
    "  cart.lines = cart.lines.filter((line) => line.name !== name);\n"
    "}\n"
    "\n"
    "// What is sent to the payment page.\n"
    "export function order(cart) {\n"
    "  return { lines: cart.lines, total: total(cart) };\n"
    "}\n")

CHANGE = {
    "src/discount.js": (
        "// The codes of the shop, and what each one takes off, in percent.\n"
        "const CODES = { WELCOME: 10, SPRING: 20 };\n"
        "\n"
        "// What a code takes off a sum, in cents.\n"
        "export function discount(sum, code) {\n"
        "  const percent = CODES[code] ?? 0;\n"
        "  return (sum * percent) / 100;\n"
        "}\n"),
    "src/cart.js": CART.replace(
        "import { lineTotal }", "import { discount } from \"./discount.js\";\nimport { lineTotal }").replace(
        "  return cart.lines.reduce((sum, line) => sum + lineTotal(line), 0);\n",
        "  const sum = cart.lines.reduce((all, line) => all + lineTotal(line), 0);\n"
        "  return sum - discount(sum, cart.code);\n").replace(
        "total: total(cart) }", "code: cart.code, total: total(cart) }"),
    "src/page.js": (
        "import { total } from \"./cart.js\";\n\n"
        "// The page of the cart, as text.\n"
        "export function cartPage(cart) {\n"
        "  const lines = cart.lines.map((line) => `${line.count} x ${line.name}`);\n"
        "  lines.push(`Code: ${cart.code}`);\n"
        "  return [...lines, `Total: ${total(cart) / 100}`].join(\"\\n\");\n"
        "}\n"),
    "test/cart.test.js": story.PROJECT["test/cart.test.js"] + (
        "\ntest(\"a code takes its percent off the total\", () => {\n"
        "  const lines = [{ price: 1000, count: 2 }];\n"
        "  assert.equal(total({ lines, code: \"WELCOME\" }), 1800);\n"
        "});\n"),
}


class Diff(story.Story):
    project, written = dict(story.PROJECT, **{"src/cart.js": CART}), {"first": CHANGE}

    def tested(self):
        """The report says that the tests pass: they are run, for real."""
        ran = subprocess.run(["npm", "test"], env=dict(self.bench.env, PATH=os.environ["PATH"]), cwd=self.agent.cwd, capture_output=True, text=True, check=False)
        if ran.returncode != 0 or "pass 2" not in ran.stdout:
            raise RuntimeError("the tests of the shop: " + ran.stdout[-2000:] + ran.stderr[-500:])


story.main(Diff)

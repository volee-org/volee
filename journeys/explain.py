"""The explanation of a change, asked from a shell: `volee review <agent> --explain`.

A real haiku worker, started in its own worktree (`claude -w`) of a throwaway
repository, commits one file. The journey then commits on that branch a small change
in two files that call each other. The person chose French as the language of the AI.

`--price` says what each of the three asks would cost and asks nothing. `--explain`
asks the review session (a session that only reads, ADR 0092), waits and prints the
explanation in French: what volee checked of it, the model that answered, what it
cost. Asked again for the same commit, nothing is asked: volee says so, and no second
session is counted. After one more commit the explanation is still printed, said to
be of the older commit, and still nothing is asked. `--explain --again --with-review`
asks for the last commit, with the review in the same session. A change above the
size limit is answered "too large", with nothing asked.

Then the same by keyboard, in the review window (`d`, then `a`), at 200x60 and 100x30.
On the change too large the pane says so and asks nothing. The journey then commits a
small change that touches three packages of the repository and adds one link between
two of them. `a` shows the explanation volee holds, said to be of the older commit; `a`
again shows the three things to ask, each with its time and its tokens, and nothing
leaves before `↵`. `↵` asks: the pane says for how long it is being written, `esc` goes
back to the diff and the writing goes on. Written, the pane has the text, the parts
touched drawn by volee (one row for each link, the new one dotted with the file that
declares it) and the flow when the session drew one; `↵` on a place opens that line in
the diff, `y` copies the drawings as Mermaid text into the run's own clipboard file.
From To review, `a` opens the window on the explanation. Each screen is kept with its
colours in `screens/` of the run.

Proved by what the command prints, by its JSON, by git (each place to look at is a
file of that commit) and by the count of sessions volee keeps in its own state. The
words of the model are never judged.

    python3 journeys/explain.py
"""
import json
import os
import time

import common as C
import journey as J

TASK = ("Create the file notes/{name} containing exactly one line: first. Then run "
        "`git add notes/{name}` and `git commit -m \"feat: add a note\"`. Do nothing else on "
        "your own initiative, whatever the result.")

MOST_KB = 250  # volee_proto::explain::MOST_DIFF_BYTES

CART = """export function lineTotal(line) {
  return line.unitPrice * line.quantity;
}

export function cartTotal(lines) {
  let total = 0;
  for (const line of lines) {
    total += lineTotal(line);
  }
  return Math.round(total);
}
"""

PAGE = """import { cartTotal } from "./cart.js";

export function cartPage(lines) {
  return "<p>Total: " + cartTotal(lines) + "</p>";
}
"""


def manifest(name, *needs):
    return json.dumps({"name": name, "dependencies": {need: "*" for need in needs}},
                      indent=2) + "\n"


# Four packages on the base branch: web needs api, api needs payments and db.
PACKAGES = {
    "packages/web/package.json": manifest("web", "api"),
    "packages/web/src/order_page.js": "export const page = \"order\";\n",
    "packages/api/package.json": manifest("api", "payments", "db"),
    "packages/api/src/refunds.js": "export function refund(order) {\n  return null;\n}\n",
    "packages/payments/package.json": manifest("payments"),
    "packages/payments/src/gateway.js": "export function pay(order) {\n  return true;\n}\n",
    "packages/db/package.json": manifest("db"),
    "packages/db/src/orders.js": "export const orders = [];\n",
}

# The change read by keyboard: three packages touched, and payments now needs db.
REFUNDS = {
    "packages/api/src/refunds.js": (
        "import { refundPayment } from \"payments/src/gateway.js\";\n\n"
        "export function refund(order) {\n"
        "  if (order.refunded) {\n    return null;\n  }\n"
        "  return refundPayment(order);\n}\n"),
    "packages/payments/package.json": manifest("payments", "db"),
    "packages/payments/src/gateway.js": (
        "import { recordRefund } from \"db/src/refunds.js\";\n\n"
        "export function pay(order) {\n  return true;\n}\n\n"
        "export function refundPayment(order) {\n"
        "  return recordRefund(order.id, order.total);\n}\n"),
    "packages/db/src/refunds.js": (
        "const refunds = [];\n\n"
        "export function recordRefund(order, amount) {\n"
        "  refunds.push({ order, amount });\n  return refunds.length;\n}\n"),
}


def run(j):
    repo = j.scratch_repository("shop")
    name = j.prefix + ".txt"
    worker = j.prefix + "-w"
    branch = "worktree-" + worker
    tree_dir = os.path.join(repo, ".claude", "worktrees", worker)

    def git(*args, cwd=None):
        return j.run(["git", "-C", cwd or repo, *args], env=j.env)

    def commit(subject, files, cwd):
        for path, text in files.items():
            full = os.path.join(cwd, path)
            os.makedirs(os.path.dirname(full), exist_ok=True)
            J.write_text(full, text)
        git("add", "-A", cwd=cwd)
        done = git("commit", "-q", "-m", subject, cwd=cwd)
        j.require("the journey commits: " + subject, done.returncode == 0, done.stderr)

    commit("start", {"src/cart.js": "export function cartTotal(lines) {\n  return 0;\n}\n"},
           repo)
    commit("chore: the packages of the shop", PACKAGES, repo)

    J.write_claude_json(j.claude_config, [j.workdir, os.path.realpath(repo)])
    j.config()
    j.require("the journey's daemon starts", j.start_daemon())
    chosen = j.volee("language", "français")
    j.require("the person chooses French as the language of the AI",
              chosen.returncode == 0, chosen.stdout + chosen.stderr)
    j.sandbox = type("Place", (), {"path": repo})()
    try:
        agent = j.agent("w", TASK.format(name=name), mode="acceptEdits",
                        extra=["-w", worker, "--allowedTools", "Bash"])
    finally:
        j.sandbox = None

    def commits():
        return git("log", "--format=%s", "main.." + branch).stdout.splitlines()

    j.require("the worker commits on its own branch", j.wait(commits, 150, 1), commits())
    j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
    commit("feat: the total of a cart, and its page",
           {"src/cart.js": CART, "src/page.js": PAGE}, tree_dir)

    def tip():
        return git("rev-parse", branch).stdout.strip()

    def review(*args):
        return j.run([j.binary, "review", agent.name, *args], timeout=400)

    def view():
        done = review("--price", "--json")
        try:
            return json.loads(done.stdout)
        except json.JSONDecodeError:
            j.say("volee review --price --json said: " + (done.stdout + done.stderr)[:400])
            return {}

    def sessions():
        """How many sessions volee counted for its estimate: one per explanation asked."""
        file = os.path.join(j.state_dir, "explanations", "figures.json")
        try:
            with open(file, encoding="utf-8") as kept:
                return len(json.load(kept))
        except (OSError, ValueError):
            return 0

    # ---- the price, before anything is asked ---------------------------------------
    price = review("--price")
    j.check("--price says the three asks in French, the time and the tokens, and no sum of money",
            price.returncode == 0
            and all(text in price.stdout for text in (
                "L'explication et la relecture, en une passe", "L'explication seule",
                "La relecture seule", "jetons lus", "environ", "Elle sera écrite en français"))
            and "USD" not in price.stdout, (price.stdout + price.stderr)[:900])
    seen = view()
    j.check("--price asked nothing: no explanation, no session counted",
            seen.get("state") == "nothing" and not seen.get("explanation") and sessions() == 0,
            {key: seen.get(key) for key in ("state", "of", "message")})
    j.check("the data names the three estimates and the person's setting",
            len(seen.get("estimates", [])) == 3 and seen.get("when") == "on_a_key",
            (seen.get("estimates"), seen.get("when")))

    # ---- asked: written, checked, and what it cost ----------------------------------
    first_tip = tip()
    asked = review("--explain")
    text = asked.stdout
    j.say("volee review --explain printed:\n" + text)
    j.require("--explain prints the explanation of this commit, said to be an opinion",
              asked.returncode == 0
              and "explication de l'IA · un avis · du commit " + first_tip[:7] in text,
              (text + asked.stderr)[:900])
    j.check("it says the model that answered, the seconds and the tokens, money as an equivalent",
            "réponse de " in text and "haiku" in text and "jetons lus" in text
            and "pas une facture" in text, text[:500])
    came_back = "écrite en français" in text
    j.check("it is written in French, or volee says in which language it came back",
            came_back or "revenue en" in text or "came back" in text, text[:500])
    j.check("the titles around it are volee's own French",
            "CE QUI CHANGE" in text and "POURQUOI" in text, text[:900])
    seen = view()
    written = seen.get("explanation") or {}
    j.check("the data says written, current, of this commit",
            seen.get("state") == "written" and seen.get("current") is True
            and seen.get("of") == first_tip, {k: seen.get(k) for k in ("state", "current", "of")})
    places = written.get("places", [])
    there = [git("cat-file", "-e", "{}:{}".format(first_tip, place["file"])).returncode == 0
             for place in places]
    j.check("each place to look at is a file of that commit ({} places, {} dropped)".format(
        len(places), written.get("places_dropped")), places and all(there), places)
    flow = written.get("flow")
    if flow:
        found = sum(1 for step in flow["steps"] if step.get("found"))
        j.check("the flow counts its links found as the steps say ({} of {})".format(
            found, len(flow["steps"])), flow.get("found") == found
            and "{} lien".format(found) in text, flow.get("found"))
    else:
        j.say("no flow was drawn for this change: nothing to count")
    models = [use.get("model", "") for use in written.get("cost", {}).get("models", [])]
    j.check("only the small model answered", models and all("haiku" in m for m in models),
            models)
    j.check("one session was counted", sessions() == 1, sessions())

    # ---- asked twice for one commit: nothing is asked -------------------------------
    again = review("--explain")
    j.check("asked again for the same commit, it is printed and nothing is spent",
            "déjà écrite pour ce commit" in again.stdout and "rien n'a été dépensé" in again.stdout
            and "du commit " + first_tip[:7] in again.stdout and sessions() == 1,
            (again.stdout[:400], sessions()))

    # ---- one more commit: it is of the older one ------------------------------------
    commit("fix: a comment", {"src/page.js": PAGE + "// the page of the cart\n"}, tree_dir)
    older = review("--explain")
    j.check("after one more commit it is said to be of the older commit, and nothing is asked",
            "du commit {}, pas du dernier".format(first_tip[:7]) in older.stdout
            and sessions() == 1, (older.stdout[:300], sessions()))
    seen = view()
    j.check("the data says so: of the older commit, not current",
            seen.get("of") == first_tip and seen.get("current") is False
            and seen.get("tip") == tip(), {k: seen.get(k) for k in ("of", "current", "tip")})

    # ---- asked for the last commit, with the review in the same session -------------
    both = review("--explain", "--again", "--with-review")
    seen = view()
    written = seen.get("explanation") or {}
    j.check("--again --with-review asks for the last commit: one more session, and only one",
            both.returncode == 0 and seen.get("of") == tip() and seen.get("current") is True
            and sessions() == 2, ({k: seen.get(k) for k in ("state", "of", "current", "message")},
                                  sessions(), both.stderr[:300]))
    j.check("it says that the review came in the same pass",
            written.get("with_review") is True
            and "écrite avec la relecture, en une passe" in both.stdout, both.stdout[:400])

    # ---- above the size limit: nothing is asked -------------------------------------
    large = "".join("export const value{} = {};\n".format(n, n) for n in range(12000))
    commit("feat: a large table", {"src/table.js": large}, tree_dir)
    size = len(git("diff", "main..." + branch).stdout.encode())
    j.require("the journey's change is above the limit", size > MOST_KB * 1024, size)
    too_large = review("--explain", "--again")
    j.check("a change above {} KB is answered too large, and nothing is asked".format(MOST_KB),
            "trop grand pour être expliqué" in too_large.stdout
            and "{} Ko".format(MOST_KB) in too_large.stdout and sessions() == 2,
            (too_large.stdout[:400], sessions()))
    price = review("--price")
    j.check("--price says so too, and gives no estimate",
            "trop grand pour être expliqué" in price.stdout and "environ" not in price.stdout,
            price.stdout[:400])

    # ---- the same by keyboard, in the review window: d, then a ----------------------
    def keep(pane, name):
        """Keeps a screen with its colours in the run's own folder."""
        seen = j.tmux("capture-pane", "-e", "-p", "-t", pane.window).stdout
        J.write_text(os.path.join(j.workdir, "screens", name + ".ansi"), seen)

    def size(pane, cols, rows):
        j.tmux("resize-window", "-t", pane.window, "-x", str(cols), "-y", str(rows))
        time.sleep(0.8)

    ui = j.interface(cols=200, rows=60)
    j.require("the interface shows the finished agent", ui.sees(agent.name, timeout=30))
    j.require("the finished agent is selected", C.find(ui, agent.name), ui.screen())
    ui.keys("d")
    j.require("d opens the review window, which names the key of the explanation",
              ui.sees("Review", "a the explanation", timeout=30), ui.screen())
    ui.keys("a")
    j.check("a on a change too large says so in French, and nothing is asked",
            ui.sees("Explanation", "trop grand pour être expliqué", "{} Ko".format(MOST_KB),
                    timeout=20) and sessions() == 2, (ui.screen(), sessions()))
    keep(ui, "too-large-200x60")
    size(ui, 100, 30)
    j.check("and at 100x30", ui.sees("trop grand pour être expliqué", timeout=10), ui.screen())
    keep(ui, "too-large-100x30")
    size(ui, 200, 60)
    ui.keys("Escape")
    j.check("esc goes back to the diff",
            ui.sees("a the explanation", timeout=10) and ui.lacks("trop grand", timeout=10),
            ui.screen())
    ui.keys("q")

    # A change small enough: three packages touched, one link added between two of them.
    os.remove(os.path.join(tree_dir, "src", "table.js"))
    commit("feat: refund an order through the gateway", REFUNDS, tree_dir)
    last = tip()
    ui.keys("d")
    j.require("the window opens on the new tip",
              ui.sees("Review", "a the explanation", "refunds.js", timeout=30), ui.screen())
    ui.keys("a")
    j.check("a shows the explanation volee holds, said to be of the older commit",
            ui.sees("explication de l'IA · un avis", "pas du dernier", timeout=20), ui.screen())
    ui.keys("a")
    asks = ("DEMANDER À LA SESSION DE RELECTURE", "rien ne part avant",
            "L'explication et la relecture, en une passe", "L'explication seule",
            "environ", "jetons lus")
    j.check("a again: the three things to ask, each with its time and its tokens, in French",
            ui.sees(*asks, timeout=10), ui.screen())
    j.check("nothing left: no session was counted", sessions() == 2, sessions())
    keep(ui, "asks-200x60")
    size(ui, 100, 30)
    j.check("the three asks at 100x30", ui.sees(*asks, timeout=10), ui.screen())
    keep(ui, "asks-100x30")
    size(ui, 200, 60)
    ui.keys("Escape")
    j.check("esc leaves the asks, and the explanation is still there",
            ui.lacks("rien ne part avant", timeout=10) and ui.sees("pas du dernier"),
            ui.screen())
    ui.keys("a", "2")
    j.check("2 chooses the explanation alone", ui.sees("▸ 2 L'explication seule", timeout=10),
            ui.screen())
    ui.keys("Enter")
    j.require("↵ asks: the pane says for how long it is being written, and how to stop it",
              ui.sees("d'écriture depuis", "ctrl+x stop it", timeout=30), ui.screen())
    j.check("what volee still holds is said to be of the older commit, not what is written",
            ui.sees("pas du dernier", timeout=5), ui.screen())
    keep(ui, "writing-200x60")
    size(ui, 100, 30)
    if ui.sees("d'écriture depuis", timeout=3):
        keep(ui, "writing-100x30")
    size(ui, 200, 60)
    ui.keys("Escape")
    j.check("esc goes back to the diff while it is written",
            ui.sees("a the explanation", timeout=10)
            and ui.lacks("d'écriture", timeout=10), ui.screen())

    def written_for_the_tip():
        seen = view()
        return seen if seen.get("state") == "written" and seen.get("current") is True else None

    j.require("it goes on: the explanation of the last commit gets written",
              j.wait(written_for_the_tip, 300, 3), view().get("state"))
    seen = view()
    written = seen.get("explanation") or {}
    j.check("one more session was counted, and only one", sessions() == 3, sessions())
    ui.keys("a")
    j.require("a shows it: volee's own titles in French, of the last commit",
              ui.sees("explication de l'IA · un avis", "CE QUI CHANGE", "du commit " + last[:7],
                      timeout=30) and ui.lacks("pas du dernier", timeout=5), ui.screen())
    drawn = ("LES PARTIES TOUCHÉES", "┈┈ nouveau lien ┈", "ajouté dans",
             "payments/package.json", "── dépend de ─", "┏━ api", "┏━ payments", "┏━ db")
    j.check("beside the text, the parts drawn by volee: one row for each link, the new one "
            "dotted with the file that declares it", ui.sees(*drawn, timeout=20), ui.screen())
    flow = written.get("flow")
    if flow:
        j.check("and the flow the session drew, said to be an opinion, its links counted",
                ui.sees("dessin de l'IA · un avis", "trouvé", timeout=10), ui.screen())
    else:
        j.say("the session drew no flow for this change: its screen is not checked")
    keep(ui, "written-200x60")
    places = written.get("places") or []
    if places:
        first = places[0]
        ui.keys("Enter")
        j.check("↵ on the first place opens its file in the diff ({}:{})".format(
                    first.get("file"), first.get("line")),
                ui.lacks("CE QUI CHANGE", timeout=10)
                and ui.sees(os.path.basename(first.get("file", "")), "a the explanation",
                            timeout=10), ui.screen())
        ui.keys("a")
        j.require("a shows the explanation again", ui.sees("CE QUI CHANGE", timeout=20),
                  ui.screen())
    ui.keys("l", "y")

    def copied():
        try:
            with open(j.copied, encoding="utf-8") as kept:
                return kept.read()
        except OSError:
            return ""

    j.check("y copies the drawings as Mermaid text, the new link dotted",
            j.wait(lambda: "flowchart" in copied() and "payments -.-> db" in copied(), 10),
            copied()[:400])
    ui.keys("a")
    j.check("a again shows the three asks over it, and nothing is spent before ↵",
            ui.sees(*asks, timeout=10) and sessions() == 3, (ui.screen(), sessions()))
    ui.keys("Escape")

    # One at a time at 100x30: the text, the parts, the flow.
    size(ui, 100, 30)
    ui.keys("h", "h")
    j.check("at 100x30 the text is alone, and a line names what h and l show",
            ui.sees("CE QUI CHANGE", "h l", "Les parties touchées", timeout=10), ui.screen())
    keep(ui, "written-text-100x30")
    ui.keys("l")
    j.check("l shows the parts, the same rows",
            ui.sees("LES PARTIES TOUCHÉES", "┈┈ nouveau lien ┈", "ajouté dans",
                    "packages/payments/package.json", timeout=10), ui.screen())
    keep(ui, "written-parts-100x30")
    if flow:
        ui.keys("l")
        j.check("l again shows the flow", ui.sees("dessin de l'IA · un avis", timeout=10),
                ui.screen())
        keep(ui, "written-flow-100x30")
    size(ui, 200, 60)
    ui.keys("Escape")
    j.check("esc goes back to the diff", ui.sees("a the explanation", timeout=10), ui.screen())
    ui.keys("q")

    # From To review, a opens the window on the explanation.
    ui.keys("R")
    j.require("R opens To review, with the work", ui.sees("To review", agent.name, timeout=20),
              ui.screen())
    ui.keys("a")
    j.check("a there opens the review window on the explanation",
            ui.sees("Explanation", "explication de l'IA · un avis", "CE QUI CHANGE",
                    timeout=30), ui.screen())
    ui.keys("Escape", "q")


if __name__ == "__main__":
    J.main("explain", run, description=__doc__)

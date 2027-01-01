#!/usr/bin/env python3
"""Reads the JSON output of each session of the trial and prints one row per cell.

Usage: check.py [--json]. Reads TRIAL_DIR as run_cell.sh writes it. Checks what volee would check: every file
and line the explanation cites, and every step of the flow, against the repository at the tip of the branch.
"""
import glob, json, os, re, subprocess, sys, tempfile

REPOS = os.environ.get("TRIAL_DIR") or os.path.join(os.environ.get("TMPDIR") or tempfile.gettempdir(), "volee-review-trial")
OUT = os.path.join(REPOS, "out")

PLANTED = {
    "small": [("quantity", r"totals\.ts", r"quantity|quantité|menge")],
    "medium": [("refunded", r"gateway\.ts", r"refunded|rembours.*(déjà|precedent|précédent|cumul|multiple|plusieurs)|already refunded"),
               ("window", r"policy\.ts", r"millisec|\bms\b|jours|days|86.?400")],
    "large": [("refunded", r"gateway\.ts", r"refunded|rembours.*(déjà|précédent|cumul|plusieurs)"),
              ("window", r"refunds/policy\.ts", r"millisec|\bms\b|jours|days|86.?400"),
              ("sql", r"coupons_repo\.ts", r"sql|inject|concat"),
              ("offset", r"shipments_repo\.ts", r"offset|premi[eè]re page|first page"),
              ("round", r"coupons/service\.ts", r"arrond|round|entier|integer|fraction")],
}
WORDS = set("what why look_first not_in_it parts no_flow file files touched not_touched depends_on new_link added_in link_added added removed changed renamed not_found".split())
FR = set("le la les un une des du de et est sont dans pour par sur qui que au aux ce cette ces ne pas plus avec son sa ses être été a à où".split())
DE = set("der die das eine und sind im in für von auf mit nicht den dem des wird werden zu auch nur wenn dass kann".split())
EN = set("the a an of and is are in for by on which that to this these not with its be been was were from it as at".split())


def tip(size):
    return subprocess.run(["git", "-C", f"{REPOS}/shop-{size}", "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()


def at(size, path):
    r = subprocess.run(["git", "-C", f"{REPOS}/shop-{size}", "show", f"{tip(size)}:{path}"], capture_output=True, text=True)
    return r.stdout.split("\n") if r.returncode == 0 else None


def language(text):
    words = re.findall(r"[a-zàâçéèêëîïôûùüœ']+", re.sub(r"`[^`]*`", " ", text.lower()))
    words = re.findall(r"[a-zàâçéèêëîïôûùüœäöß']+", re.sub(r"`[^`]*`", " ", text.lower()))
    score = {"fr": sum(w in FR for w in words), "en": sum(w in EN for w in words), "de": sum(w in DE for w in words)}
    best = max(score, key=score.get)
    return best if score[best] > 0 and list(score.values()).count(score[best]) == 1 else "?"


def explanation(text):
    blocks = re.findall(r"```json\s*(.*?)```", text, re.S)
    raw = blocks[-1] if blocks else (text[text.find("{"): text.rfind("}") + 1] if "{" in text else "")
    try:
        return json.loads(raw), bool(blocks) and text.rstrip().endswith("```")
    except Exception:
        return None, False


def where(lines, line, name):
    """exact: the name is on that line. near: within three lines. file: elsewhere in the file. none: not in the file."""
    if lines is None:
        return "no file"
    has = lambda i: 1 <= i <= len(lines) and re.search(r"(?<![\w$])" + re.escape(name) + r"(?![\w$])", lines[i - 1]) is not None
    if not isinstance(line, int) or not name:
        return "none"
    if has(line):
        return "exact"
    if any(has(i) for i in range(line - 3, line + 4)):
        return "near"
    if any(has(i) for i in range(1, len(lines) + 1)):
        return "file"
    return "none"


def cell(path):
    size, mode, run = os.path.basename(path)[:-5].split("-")[:3]
    d = json.load(open(path))
    u = {"in": 0, "cache_read": 0, "cache_write": 0, "out": 0, "thinking": 0}
    for m in (d.get("modelUsage") or {}).values():
        u["in"] += m.get("inputTokens", 0)
        u["cache_read"] += m.get("cacheReadInputTokens", 0)
        u["cache_write"] += m.get("cacheCreationInputTokens", 0)
        u["out"] += m.get("outputTokens", 0)
        u["thinking"] += m.get("thinkingTokens", 0)
    text = d.get("result") or ""
    row = dict(size=size, mode=mode, run=run, error=bool(d.get("is_error")), seconds=round(d.get("duration_ms", 0) / 1000),
               cost=round(d.get("total_cost_usd") or 0, 4), models=",".join((d.get("modelUsage") or {}).keys()), **u, chars=len(text))
    if mode in ("review", "both", "bothw", "bothw2"):
        review = text.split("## Explanation")[0]
        found = []
        for key, file, what in PLANTED[size]:
            hit = any(re.search(file, para) and re.search(what, para, re.I) for para in re.split(r"\n\s*\n|\n(?=\S+:\d+)", review))
            found.append(key if hit else "-" + key)
        row["planted"] = " ".join(found)
        row["found"] = sum(1 for f in found if not f.startswith("-"))
        row["findings"] = len(set(re.findall(r"[\w./-]+\.(?:ts|sql|json):\d+", review)))
        row["review_language"] = language(review)
    if mode in ("explain", "explainh", "explains", "both", "bothw", "bothw2"):
        e, clean = explanation(text)
        row["parses"] = e is not None
        row["clean"] = clean
        if e is not None:
            w = e.pop("words", None)
            if w is not None:
                row["words"] = w
                row["words_ok"] = isinstance(w, dict) and set(w) == WORDS and all(isinstance(v, str) and 0 < len(v) <= 28 for v in w.values())
                row["longest_word"] = max((len(str(v)) for v in w.values()), default=0) if isinstance(w, dict) else None
            row["keys_ok"] = set(e.keys()) == {"what", "why", "look_first", "not_in_it", "flow"}
            places = e.get("look_first") or []
            ok = 0
            for p in places:
                lines = at(size, str(p.get("file")))
                ok += lines is not None and isinstance(p.get("line"), int) and 1 <= p["line"] <= len(lines)
            row["places"] = f"{ok}/{len(places)}"
            flow = e.get("flow")
            steps = (flow or {}).get("steps") or []
            tally = {"exact": 0, "near": 0, "file": 0, "none": 0, "no file": 0}
            for s in steps:
                tally[where(at(size, str(s.get("file"))), s.get("line"), str(s.get("name") or ""))] += 1
            row["flow"] = "none" if not flow else f"{len(steps)} steps"
            row["steps"] = tally if flow else None
            prose = [str(e.get("what", "")), str(e.get("why", "")), str(e.get("not_in_it", ""))] + [str(p.get("says", "")) for p in places]
            short = ([str(flow.get("title", ""))] + [str(s.get("verb", "")) for s in steps]) if flow else []
            row["languages"] = "".join(sorted(set(language(t) for t in prose if t)))
            row["sentence_languages"] = [language(t) for t in prose if t]
            row["not_french"] = sum(1 for t in prose if t and language(t) != "fr")
            row["sentences"] = sum(1 for t in prose if t)
            row["short_words"] = short
    return row


if __name__ == "__main__":
    rows = [cell(p) for p in sorted(glob.glob(os.path.join(OUT, "*.json"))) if os.path.getsize(p) > 0]
    if "--json" in sys.argv:
        print(json.dumps(rows, indent=1, ensure_ascii=False))
        sys.exit()
    for r in rows:
        print(r)

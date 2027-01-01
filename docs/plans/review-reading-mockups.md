# Reading and ending a review: the mock-ups

Pictures for the person to judge before anything is coded. They answer what was asked on
2027-01-01, after a first day with the review window (`d`) and To review (`R`) of 0.33.0:
syntax colours (A), an explanation of the change inside the review window (B), when it is
written and in which language (C, D), ending a review where it is read (E), and a To
review that says what each work is (F).

How they are made: the generator of the 0.33.0 mock-ups (`mock.py`, a grid of characters
at true size, written as text and as SVG, turned into PNG by `rsvg-convert`), copied into
`.lead/review-reading/` with the screens of this document in `screens.py` beside it. That
folder is not in git. Every screen is drawn in two sizes, 200x60 and 100x30. Where a
screen is not changed it is drawn as 0.33.0 draws it, from the snapshots of
`crates/volee-tui/src/review/snapshots`, `messages/snapshots` and `settings/snapshots`.
All data is invented. The text grids below hold the same characters as the pictures,
without their colours.

The base is 0.33.0 as shipped: the review window has a tree and a diff, and no column
for "the work" yet. Nothing here brings that column back.

## The language rule (D)

What volee has written for the person is in the person's language: the explanation, the
summary, and the words a model puts in a diagram. Names of the code are never translated.
volee itself stays English: headings, labels, keys, and the few fixed words of the
diagram it draws itself (which holds names, figures and signs, and a legend). Screens 06,
07 and 09 show it with French text. The other screens are in English only because the
invented person of those screens writes English; nothing in them differs otherwise.

How the language is known, the first that answers (screens 11 and 12): the language
chosen in the settings; what the person writes to their lead (their own typed messages,
several of them, never a pasted text, a message of an agent or code; one sentence in
another language changes nothing); the `language` setting of Claude Code; else it is not
known, volee writes in English and says so with the key that chooses.

## The keys proposed

Checked against `docs/src/guide/shortcuts.md`, against `review_pressed` in
`crates/volee-tui/src/review/mod.rs` (bound today: `esc` `q` `?` `tab` `⇧tab` `]` `[`
`t` `T` `u` `D` `c` `C` `s` `space` `↵` the arrows `j` `k` `h` `l` page up and down `g`
`G` home end), against the keys ADR 0086 and the plan keep for the review window (`e`
`E` `p` `B` `D` `w` `r` `i`), and against the keys of To review in
`crates/volee-tui/src/messages/answer.rs`.

| Where | Key | What it does | Second choice, and why not first |
| --- | --- | --- | --- |
| Review | `d` | End the review: the three choices. "d" for done; the key that opened the window ends it | `v` (verdict): bound nowhere in the window, but a weaker word. Against `d`: it means "the changes" in every other window, and `D` beside it is the diff tool |
| Review | `x` | The explanation (explain): shows it, or what can be asked when nothing is written | `o` (overview): but `o` opens a conversation or a work everywhere else. `g`, the key of the plan for the diagram, is "first line" today and is not free |
| Review, explanation | `a` | Ask: the explanation alone, the review alone, or both. Once written, ask again | none: `a` already means "ask again" in the approved diagram of 2026-12-29 |
| Review | `r` | Kept for the AI review: it opens the same three lines with "the review alone" chosen | |
| Review | `i` | Kept for "the work": the whole summary at 100 columns, and the whole request | |
| Review | `w` | Kept for "the whole change" when the window shows what changed since | |
| Explanation | `h` `l` | The text, the parts touched, the flow | |
| Explanation | `j` `k`, `↵` | A place to look at, a part, a step; go to that line in the diff | |
| Explanation | `y` | Copy the diagram as Mermaid text (as approved) | |
| Explanation | `ctrl+x` | Stop the writing | |
| Explanation, end window | `1` to `3`, `↵`, `esc` | Choose, do it, not yet: as the window "Send remarks" of 0.33.0 | |
| To review | `↵` | Read the change: the review window, as `d` (today `↵` and `d` already do) | |
| To review | `m` `f` `i` `o` | Merge, ask for a fix, write, its conversation: as today | |
| To review | `l` | Keep for later (today the choice 4) | `z`: `h` and `l` turn the parts of a question with several parts in Messages, which a finished work never has |
| To review | `x` | Seen: put it away (today the choice 5). `x` is "it does not wait for me" today, which is what this does to a finished work | |
| To review | `v` | The whole request, as the person wrote it | `a` (asked): but `a` is one of the old answer letters of Messages |
| Settings | `←` `→`, `↵` | Change the value, choose in a list: as the other lines | |

The digits `1` to `5` of To review go away with the five long choices.

## What the person has to choose

Each with the recommendation first. The pictures draw the recommendation.

1. **The key that ends the review.** `d` (done), recommended: one key under the finger to
   open the review and to end it. Or `v` (verdict), bound to nothing else.
2. **What a new install starts from, in the guided start** (screen 14). The cursor on
   "only on a key", recommended: pressing `↵` without reading spends nothing. Or the
   cursor on "ahead of time, when several parts are touched", which is what helps most
   and spends quota.
3. **When every file is read** (screen 16). One line that offers to end, recommended:
   nothing opens by itself. Or the three choices open by themselves after the last
   `space`.
4. *(Settled on 2027-01-01, see the revision: the fixed words follow the person's language,
   given by the session.)* **The words of the diagram volee draws itself** (screen 06, the parts touched). Names,
   figures and signs only, with an English legend, recommended: it is exact, and volee
   itself stays English. Or its few fixed words translated too, which means a table of
   translations kept in volee for every language.

## Not decided by these pictures

- The figures of a price (tokens, seconds, model) are invented. How volee estimates them
  before asking is for the piece that codes it.
- "start with" is the reading order volee already has (tests, then interfaces and data,
  then code). When an explanation was written, its first place to look at could be said
  there too, labelled an opinion: not drawn.
- The syntax colours are an intent. The real ones come from the grammars, by another
  worker.

## The revision of 2027-01-01, after the person's answers

The person approved the pictures as drawn, and answered three of the four choices below:
the key that ends the review is `d`; when every file is read, one line offers and nothing
opens by itself; a new install starts with the cursor on "only on a key". The screens 01
to 23 stay as they were approved. Three corrections came with the answers, drawn as the
screens 24 to 28 at the end of this document. Where a screen of 01 to 23 and a screen of
24 to 28 differ, the later one holds.

### What follows the person's language, and what stays English

1. **Inside the explanation**, the titles (what changes, why, look at first, what is not
   in it, the parts touched, no flow) and the fixed words of the legend of the parts
   touched (touched, not touched, depends on, new link, added in, files, the four signs,
   not found) follow the person's language, as the text under them does: an English title
   over a French text reads badly. This replaces the fourth choice below. The session
   gives these few words in the same answer as the explanation. volee checks that each is
   there and short, and falls back to English for the ones that are not. With no session
   (the parts touched alone, nothing asked), they are English. Screens 24 and 25.
2. **The summaries ASKED and DONE**, in To review and at the top of the review window, are
   in the person's language. The person's own words are quoted as they wrote them, never
   translated, and the screen says "your words". A request somebody else wrote (a
   coordinator, in English) is summed up in the person's language, the screen says who
   wrote it and in what language, and `v` shows it as it was written. Screens 26, 27, 28.
3. **The rest stays English**: the frame, the last line, the keys, the status lines
   ("AI explanation · an opinion", "7 of 8 links found"), the labels ASKED, DONE and TO
   KNOW, and everything under TO KNOW, which volee checked itself.

### The language of the AI is asked, then kept (decided by the person on 2027-01-01)

The person decided: the guided start asks first in which language they want to speak with
the AI, with a simple field; everything the AI writes to them is in that language until
they change it; and the choice is found again in the Settings. This replaces the order in
four rungs of screens 11 and 12: the choice is the rule, and the rungs are only the guess
before a choice.

- **Screen 29**: the first step of the guided start. One free text field, filled with the
  best guess so that `↵` is enough, and the screen says where the guess comes from. It
  says what the language covers (what the lead and the agents answer, ask and report, the
  explanations, the diagrams, the summaries) and what it does not (volee's own screens,
  which stay English; what goes into a repository; the names of the code).
- **Screen 30**: the line of the Settings once chosen. One setting, the value as the
  person wrote it, applied to what is written afterwards: an agent already at work keeps
  the language it was launched with, and an explanation already written stays as it is
  and says its language.
- **Screen 31**: the same line on an install that exists and never answered. volee does
  not open the setup again: the value is a guess (what the person types to their lead,
  then Claude Code's `language` setting, then English), shown as a guess with where it
  comes from, and said once. A choice always wins.
- **A limit that is said** (screens 30 and 32). The review session reads the person's own
  Claude Code instructions, and the trial showed that they win: asked for German, a
  session whose instructions ask for French wrote its sentences in French
  (`review-reading-trial.md`). volee never hides those files from a session. It compares
  the language that came back with the one asked, and says it on the explanation; the
  line of the Settings says in a few words that these instructions can win.

### The second revision of 2027-01-01: the person's and the lead's later answers

Where this part and an earlier one differ, this one holds.

1. **The letters are decided** (the person, 2027-01-01), in place of "proposed" above: `a`
   the explanation, `v` the whole request, `z` later, `x` seen, `d` ends the review, one
   meaning in both windows. Of the old clashes of 0.33.0: `c` the context is removed on a
   finished work in To review (asked, done and `v` say it); `u` stays as it is (side by
   side in the review window, undo in To review).
2. **Everything inside the explanation is in the person's language** (the person, on
   picture 24: "everything in French inside the explanation"). Not only the titles and the
   legend, which point 3 above left in English: also the lines volee writes there and the
   hints of keys inside the pane, and the states before and while it is written. Names of
   the code, paths, commit ids and figures stay as they are; the frame of the window and
   the footer bar stay English. Screens 33 and 34.
3. **These fixed sentences are volee's own**, not the session's: they say what volee
   thinks of what the session wrote ("an opinion", "7 of 8 links found", "not found"), so
   the session they judge does not write them. They come from one small table in volee,
   in English and in French, with a function per sentence that takes its numbers. The
   free text of the Settings is matched to a table by the usual names of a language
   ("français", "fr", "French", "fr-FR"), case and accents ignored. A language with no
   table gets the texts of the session in that language, volee's own sentences in
   English, and one line that says so. It is the one place where volee's own words are
   not English.
4. **The guess has two sources, not three** (the lead): Claude Code's `language` setting,
   then English. "What the person types to their lead" is dropped: volee cannot tell a
   paste from typed words, and a fragile guess is worse than none.
5. **An install that exists is asked once** (the lead), in place of "said once": the same
   single field as screen 29, filled with the guess, when the person first opens the
   interface after the update. Enter keeps it as their choice; `esc` keeps the guess and
   the field is not shown again; the Settings always have the line, which then says "a
   guess: you skipped the question" or "you were not asked yet". Nothing else of the
   setup is opened again, and the field never comes on top of a question that waits: one
   thing at a time. Its picture, and screen 31 with these words, are drawn next.
6. **The cost is said in the order the person cares about** (the lead): the seconds to
   wait, then the tokens, which are their quota; money is an equivalent, never a bill.
7. **A flow is one path** (the lead): on a change of several parts the screen says "one
   path, of N parts touched" and lists the other paths the session named, not drawn.
- **The subject of a work** (its one-line name, "Refund from the order page") is written
  by the AI, so it is in the person's language wherever it is shown: the list of To
  review, its detail, the title of the review window. Screens 26, 27 and 28 were drawn
  again under the same numbers for this one change.

### One letter, one meaning, in To review and in the review window

The two windows open from one another, so a letter means one thing in both. The first
proposal broke it three times: the whole request was `v` there and `i` here while `i`
writes there; `x` was the explanation here and "seen" there; `l` was "later" there and
"right" here. The letters again, with that rule:

| Key | In To review (`R`) | In the review window (`d`) | |
| --- | --- | --- | --- |
| `↵` | Read the change: opens the review window | Opens what is under the cursor: a folded file, a file of the tree, a place of the explanation | same: open |
| `d` | Read the change: opens the review window | Ends the review: the three choices | the person's choice: the key of the review opens it, then ends it |
| `a` | The explanation of this work: the review window, opened on it | The explanation. Inside it, `a` asks, or asks again | new, same |
| `r` | Ask for the AI review | The same: the three lines to ask, "the review alone" chosen | same |
| `v` | The whole request | The whole request; at 100 columns, with the whole summary | new, same |
| `m` | Merge | not bound: the merge is the second choice of `d` | one window |
| `f` | Ask for a fix | not bound: remarks leave by `s` or by `d` | one window |
| `i` | Write to the agent | not bound | one window |
| `o` | Its conversation | not bound | one window |
| `x` | Seen: put it away | not bound | one window |
| `z` | Keep for later | not bound | new, one window |
| `w` | not bound | The whole change, when the window shows what changed since an approval | one window |
| `s` `C` `t` `T` `D` `space` `tab` `]` `[` `g` `G` | not bound | As in 0.33.0: send the remarks, a remark on the whole change, the tree, the plain tree, your diff tool, read, the next file, the next and previous change, the first and last line | one window |
| `j` `k`, the arrows | The next work, the one before | One line, one file of the tree, one place of the explanation | same: move |
| `h` `l` | not bound on a finished work | Fold and unfold in the tree; the text, the parts, the flow in the explanation | same: left and right |
| `y` | Copy, in the whole request | Copy, in the explanation (the diagram as Mermaid text) | same: copy |
| `1` to `3` | gone, with the five long choices | Choose, in the window of `d` and in the lines to ask | one window |
| `?`, `esc`, `q` | The keys, back to the tree | The keys, close | same |
| `c` | The context: its last messages | A remark on this line | **old clash of 0.33.0** |
| `u` | Undo | Side by side, or one column | **old clash of 0.33.0** |

The letter of the explanation. `a`, recommended: it is the first letter of "ask", it was
already "ask again" in the diagram approved on 2026-12-29, and one letter then shows the
explanation and asks for it. Against it: `a` is still one of the three letters of before
0.30 (`y` `a` `t`) that choose an answer to a permission in Messages. They are never
offered on a finished work, and `y` (copy) is in the same case. Second choice: `b`, bound
nowhere in the two windows, but it says nothing.

The old clashes found, with an advice for each:

- **`c`, a remark here and the context there: fix now, at no cost.** In To review the
  context of a finished work is the last messages of its agent, which ASKED, DONE and `v`
  now say better, and `o` opens the conversation itself. So `c` is no longer offered on a
  finished work, and means "a remark" wherever a change is read. It keeps its meaning in
  Messages, on a question, which is another window.
- **`u`, side by side here and undo there: fix now.** 0.33.0 is one day old, and every
  day makes the move cost more. Undo keeps `u`: it is the same in Messages, and the
  review window will want it for a mark or a draft taken away by mistake. Side by side
  goes to `b` (both sides), bound nowhere in the two windows. If this is not wanted,
  leaving it costs little: the two never show on the same screen. The screens 24 to 28
  still draw `u` as 0.33.0 has it, until this is decided.
- **`w` and `i` both write to an agent today**, `w` on an open work and `i` in Messages
  and To review, and `w` becomes "the whole change" in the review window. Leave: an open
  work is a third window, and this document only settles the two that open from one
  another. It is worth one line in the plan of the keys.

On the approved screens 13 and 15 to 19, and 23, only the letters of the last line change:
`x explain` becomes `a explain`, and `i` becomes `v`. They are not drawn again.

## 01. A. Syntax colours, one column, dark theme (Classic)

The review window exactly as 0.33.0 draws it (one line of header, the tree, the diff in one column), with the code in colour: keywords, strings, numbers, types, calls and operators each take one of the eleven colours of the theme, nothing else. The grounds of added and removed lines are the ones 0.33.0 already has (the green and the red of the theme at 16 % over the background, 42 % under the words that changed), and the code colours are drawn over them. No new key. The text grid below cannot show colours: open the picture.

`01-syntax-dark-large.png` (200x60)

<!-- grid:01-syntax-dark-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ════════════════════════════════════════════════════════════════════════════════════════════════ esc close ══╗
║ 12 files to read · 2 folded                                                                                                                                                                          ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ M packages/payments/src/gateway.ts   +16 −4                                                                               file 10 of 12 · change 2 of 5 ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -38,6 +38,19 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/api/tests/orders/              │  38  38     async capture(orderId: string, amount: Money): Promise<Capture> {                                                                           ║
║    ○ M order_page.test.ts           +12 −2 │  39  39       const order = await this.orders.find(orderId);                                                                                            ║
║  ▾ packages/api/tests/refunds/             │  40     −     return this.client.capture(order.paymentId, amount);                                                                                      ║
║    ○ A create_refund.test.ts           +84 │      40 +     const capture = await this.client.capture(order.paymentId, amount);                                                                       ║
║                                            │      41 +     await this.ledger.record("capture", order.id, amount);                                                                                    ║
║ INTERFACES AND DATA · 2                    │      42 +     return capture;                                                                                                                           ║
║  ▾ packages/api/                           │  41  43     }                                                                                                                                           ║
║    ○ M openapi.yaml                    +46 │  42  44                                                                                                                                                 ║
║  ▾ packages/db/migrations/                 │      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {                                                       ║
║    ○ A 0042_refunds.sql                +31 │      46 +     const order = await this.orders.find(orderId);                                                                                            ║
║                                            │      47 +     if (amount.cents > order.captured.cents) {                                                                                                ║
║ CODE · 7                                   │      48 +       throw new RefundTooLarge(order.id, amount);                                                                                             ║
║  ▾ packages/api/src/orders/                │      49 +     }                                                                                                                                         ║
║    ○ D legacy_refund.ts                −57 │      50 +     const refund = await this.client.refund(order.paymentId, amount);                                                                         ║
║    ○ M order.ts                     +18 −6 │▌     51 +     await this.ledger.record("refund", order.id, amount);                                                                                     ║
║  ▾ packages/api/src/refunds/               │      52 +     return refund;                                                                                                                            ║
║    ○ A policy.ts                       +41 │      53 +   }                                                                                                                                           ║
║    ○ A service.ts                      +96 │      54 +                                                                                                                                               ║
║  ▾ packages/api/src/                       │  43  55     async void(orderId: string): Promise<void> {                                                                                                ║
║    ○ M routes.ts                    +14 −1 │ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/payments/src/                  │  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                                                                                ║
║▌   ○ M gateway.ts                   +16 −4 │  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                                                                           ║
║    ○ R client.ts → stripe_client.ts  +3 −3 │      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                                                                                ║
║                                            │  73  85         try {                                                                                                                                   ║
║ CONFIGURATION · 1                          │  74  86           return await call();                                                                                                                  ║
║  ▾ packages/payments/                      │  75  87         } catch (error) {                                                                                                                       ║
║    ○ M package.json                  +2 −1 │  76     −         if (!isTransient(error)) throw error;                                                                                                 ║
║                                            │      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;                                                                 ║
║ FOLDED · 2 · lock, generated               │      89 +         await sleep(backoff(attempt));                                                                                                        ║
║    ▸ M bun.lock                    +38 −12 │  77  90         }                                                                                                                                       ║
║    ▸ M packages/api/src/generate… +212 −40 │  78  91       }                                                                                                                                         ║
║                                            │  79     −     throw new Error("unreachable");                                                                                                           ║
║                                            │  80  92     }                                                                                                                                           ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab next file   ] [ next, previous change   space read   c remark   t tree   u side by side   T plain tree   ? keys   esc close
```
<!-- /grid:01-syntax-dark-large -->

`01-syntax-dark-small.png` (100x30)

<!-- grid:01-syntax-dark-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ refunds-api · +363 −74 ══════════════════════════════════════════════════ esc close ══╗
║ 12 files to read · 2 folded                                                               t tree ║
║ ‹ routes.ts   M gateway.ts +16 −4   stripe_client.ts ›                      file 10/12 · chg 2/5 ║
║  41  43     }                                                                                    ║
║  42  44                                                                                          ║
║      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {║
║      46 +     const order = await this.orders.find(orderId);                                     ║
║      47 +     if (amount.cents > order.captured.cents) {                                         ║
║      48 +       throw new RefundTooLarge(order.id, amount);                                      ║
║      49 +     }                                                                                  ║
║      50 +     const refund = await this.client.refund(order.paymentId, amount);                  ║
║▌     51 +     await this.ledger.record("refund", order.id, amount);                              ║
║      52 +     return refund;                                                                     ║
║      53 +   }                                                                                    ║
║      54 +                                                                                        ║
║  43  55     async void(orderId: string): Promise<void> {                                         ║
║ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                 ║
║  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                         ║
║  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                    ║
║      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                         ║
║  73  85         try {                                                                            ║
║  74  86           return await call();                                                           ║
║  75  87         } catch (error) {                                                                ║
║  76     −         if (!isTransient(error)) throw error;                                          ║
║      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;          ║
║      89 +         await sleep(backoff(attempt));                                                 ║
║  77  90         }                                                                                ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab file   ] [ change   space read   c remark   t tree   ? keys   esc close
```
<!-- /grid:01-syntax-dark-small -->

## 02. A. Syntax colours, side by side, dark theme

The same on `u`, old and new side by side. At 100 columns side by side is refused as today ("too narrow for two columns"), so the small picture is the one column with that sentence in the last line. No new key.

`02-syntax-dark-side-by-side-large.png` (200x60)

<!-- grid:02-syntax-dark-side-by-side-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ════════════════════════════════════════════════════════════════════════════════════════════════ esc close ══╗
║ 12 files to read · 2 folded                                                                                                                                                                          ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ M packages/payments/src/gateway.ts   +16 −4                                      file 10 of 12 · change 2 of 5      before, at main │ after, at 4f1c2ab ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -38,6 +38,19 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/api/tests/orders/              │  38     async capture(orderId: string, amount: Money): Promise<Capture> {  │  38     async capture(orderId: string, amount: Money): Promise<Capture> {  ║
║    ○ M order_page.test.ts           +12 −2 │  39       const order = await this.orders.find(orderId);                   │  39       const order = await this.orders.find(orderId);                   ║
║  ▾ packages/api/tests/refunds/             │  40 −     return this.client.capture(order.paymentId, amount);             │  40 +     const capture = await this.client.capture(order.paymentId, …     ║
║    ○ A create_refund.test.ts           +84 │                                                                            │  41 +     await this.ledger.record("capture", order.id, amount);           ║
║                                            │                                                                            │  42 +     return capture;                                                  ║
║ INTERFACES AND DATA · 2                    │  41     }                                                                  │  43     }                                                                  ║
║  ▾ packages/api/                           │  42                                                                        │  44                                                                        ║
║    ○ M openapi.yaml                    +46 │                                                                            │  45 +   async refund(orderId: string, amount: Money, reason: …             ║
║  ▾ packages/db/migrations/                 │                                                                            │  46 +     const order = await this.orders.find(orderId);                   ║
║    ○ A 0042_refunds.sql                +31 │                                                                            │  47 +     if (amount.cents > order.captured.cents) {                       ║
║                                            │                                                                            │  48 +       throw new RefundTooLarge(order.id, amount);                    ║
║ CODE · 7                                   │                                                                            │  49 +     }                                                                ║
║  ▾ packages/api/src/orders/                │                                                                            │  50 +     const refund = await this.client.refund(order.paymentId, amount);║
║    ○ D legacy_refund.ts                −57 │▌                                                                           │  51 +     await this.ledger.record("refund", order.id, amount);            ║
║    ○ M order.ts                     +18 −6 │                                                                            │  52 +     return refund;                                                   ║
║  ▾ packages/api/src/refunds/               │                                                                            │  53 +   }                                                                  ║
║    ○ A policy.ts                       +41 │                                                                            │  54 +                                                                      ║
║    ○ A service.ts                      +96 │  43     async void(orderId: string): Promise<void> {                       │  55     async void(orderId: string): Promise<void> {                       ║
║  ▾ packages/api/src/                       │ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                                                                        ║
║    ○ M routes.ts                    +14 −1 │  71     private async retry<T>(call: () => Promise<T>): Promise<T> {       │  83     private async retry<T>(call: () => Promise<T>): Promise<T> {       ║
║  ▾ packages/payments/src/                  │  72 −     for (let attempt = 0; attempt < 3; attempt++) {                  │  84 +     for (let attempt = 0; attempt < this.retries; attempt++) {       ║
║▌   ○ M gateway.ts                   +16 −4 │  73         try {                                                          │  85         try {                                                          ║
║    ○ R client.ts → stripe_client.ts  +3 −3 │  74           return await call();                                         │  86           return await call();                                         ║
║                                            │  75         } catch (error) {                                              │  87         } catch (error) {                                              ║
║ CONFIGURATION · 1                          │  76 −         if (!isTransient(error)) throw error;                        │  88 +         if (!isTransient(error) || attempt === this.retries - 1) …   ║
║  ▾ packages/payments/                      │                                                                            │  89 +         await sleep(backoff(attempt));                               ║
║    ○ M package.json                  +2 −1 │  77         }                                                              │  90         }                                                              ║
║                                            │  78       }                                                                │  91       }                                                                ║
║ FOLDED · 2 · lock, generated               │  79 −     throw new Error("unreachable");                                  │                                                                            ║
║    ▸ M bun.lock                    +38 −12 │  80     }                                                                  │  92     }                                                                  ║
║    ▸ M packages/api/src/generate… +212 −40 │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab next file   ] [ next, previous change   space read   c remark   t tree   u one column   T plain tree   ? keys   esc close
```
<!-- /grid:02-syntax-dark-side-by-side-large -->

`02-syntax-dark-side-by-side-small.png` (100x30)

<!-- grid:02-syntax-dark-side-by-side-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ refunds-api · +363 −74 ══════════════════════════════════════════════════ esc close ══╗
║ 12 files to read · 2 folded                                                               t tree ║
║ ‹ routes.ts   M gateway.ts +16 −4   stripe_client.ts ›                      file 10/12 · chg 2/5 ║
║  41  43     }                                                                                    ║
║  42  44                                                                                          ║
║      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {║
║      46 +     const order = await this.orders.find(orderId);                                     ║
║      47 +     if (amount.cents > order.captured.cents) {                                         ║
║      48 +       throw new RefundTooLarge(order.id, amount);                                      ║
║      49 +     }                                                                                  ║
║      50 +     const refund = await this.client.refund(order.paymentId, amount);                  ║
║▌     51 +     await this.ledger.record("refund", order.id, amount);                              ║
║      52 +     return refund;                                                                     ║
║      53 +   }                                                                                    ║
║      54 +                                                                                        ║
║  43  55     async void(orderId: string): Promise<void> {                                         ║
║ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                 ║
║  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                         ║
║  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                    ║
║      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                         ║
║  73  85         try {                                                                            ║
║  74  86           return await call();                                                           ║
║  75  87         } catch (error) {                                                                ║
║  76     −         if (!isTransient(error)) throw error;                                          ║
║      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;          ║
║      89 +         await sleep(backoff(attempt));                                                 ║
║  77  90         }                                                                                ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    too narrow for two columns: it needs 120 of them, and there are 100
```
<!-- /grid:02-syntax-dark-side-by-side-small -->

## 03. A. Syntax colours, one column, light theme (Catppuccin Latte)

The same in a light theme, Catppuccin Latte, one of the eleven palettes volee ships. What to judge: the green of a string on the green ground of an added line, and the yellow of a type, are the weakest pairs of this palette. They stay readable in the picture; the worker who writes the real colours should measure them.

`03-syntax-light-large.png` (200x60)

<!-- grid:03-syntax-light-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ════════════════════════════════════════════════════════════════════════════════════════════════ esc close ══╗
║ 12 files to read · 2 folded                                                                                                                                                                          ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ M packages/payments/src/gateway.ts   +16 −4                                                                               file 10 of 12 · change 2 of 5 ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -38,6 +38,19 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/api/tests/orders/              │  38  38     async capture(orderId: string, amount: Money): Promise<Capture> {                                                                           ║
║    ○ M order_page.test.ts           +12 −2 │  39  39       const order = await this.orders.find(orderId);                                                                                            ║
║  ▾ packages/api/tests/refunds/             │  40     −     return this.client.capture(order.paymentId, amount);                                                                                      ║
║    ○ A create_refund.test.ts           +84 │      40 +     const capture = await this.client.capture(order.paymentId, amount);                                                                       ║
║                                            │      41 +     await this.ledger.record("capture", order.id, amount);                                                                                    ║
║ INTERFACES AND DATA · 2                    │      42 +     return capture;                                                                                                                           ║
║  ▾ packages/api/                           │  41  43     }                                                                                                                                           ║
║    ○ M openapi.yaml                    +46 │  42  44                                                                                                                                                 ║
║  ▾ packages/db/migrations/                 │      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {                                                       ║
║    ○ A 0042_refunds.sql                +31 │      46 +     const order = await this.orders.find(orderId);                                                                                            ║
║                                            │      47 +     if (amount.cents > order.captured.cents) {                                                                                                ║
║ CODE · 7                                   │      48 +       throw new RefundTooLarge(order.id, amount);                                                                                             ║
║  ▾ packages/api/src/orders/                │      49 +     }                                                                                                                                         ║
║    ○ D legacy_refund.ts                −57 │      50 +     const refund = await this.client.refund(order.paymentId, amount);                                                                         ║
║    ○ M order.ts                     +18 −6 │▌     51 +     await this.ledger.record("refund", order.id, amount);                                                                                     ║
║  ▾ packages/api/src/refunds/               │      52 +     return refund;                                                                                                                            ║
║    ○ A policy.ts                       +41 │      53 +   }                                                                                                                                           ║
║    ○ A service.ts                      +96 │      54 +                                                                                                                                               ║
║  ▾ packages/api/src/                       │  43  55     async void(orderId: string): Promise<void> {                                                                                                ║
║    ○ M routes.ts                    +14 −1 │ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/payments/src/                  │  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                                                                                ║
║▌   ○ M gateway.ts                   +16 −4 │  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                                                                           ║
║    ○ R client.ts → stripe_client.ts  +3 −3 │      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                                                                                ║
║                                            │  73  85         try {                                                                                                                                   ║
║ CONFIGURATION · 1                          │  74  86           return await call();                                                                                                                  ║
║  ▾ packages/payments/                      │  75  87         } catch (error) {                                                                                                                       ║
║    ○ M package.json                  +2 −1 │  76     −         if (!isTransient(error)) throw error;                                                                                                 ║
║                                            │      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;                                                                 ║
║ FOLDED · 2 · lock, generated               │      89 +         await sleep(backoff(attempt));                                                                                                        ║
║    ▸ M bun.lock                    +38 −12 │  77  90         }                                                                                                                                       ║
║    ▸ M packages/api/src/generate… +212 −40 │  78  91       }                                                                                                                                         ║
║                                            │  79     −     throw new Error("unreachable");                                                                                                           ║
║                                            │  80  92     }                                                                                                                                           ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab next file   ] [ next, previous change   space read   c remark   t tree   u side by side   T plain tree   ? keys   esc close
```
<!-- /grid:03-syntax-light-large -->

`03-syntax-light-small.png` (100x30)

<!-- grid:03-syntax-light-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ refunds-api · +363 −74 ══════════════════════════════════════════════════ esc close ══╗
║ 12 files to read · 2 folded                                                               t tree ║
║ ‹ routes.ts   M gateway.ts +16 −4   stripe_client.ts ›                      file 10/12 · chg 2/5 ║
║  41  43     }                                                                                    ║
║  42  44                                                                                          ║
║      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {║
║      46 +     const order = await this.orders.find(orderId);                                     ║
║      47 +     if (amount.cents > order.captured.cents) {                                         ║
║      48 +       throw new RefundTooLarge(order.id, amount);                                      ║
║      49 +     }                                                                                  ║
║      50 +     const refund = await this.client.refund(order.paymentId, amount);                  ║
║▌     51 +     await this.ledger.record("refund", order.id, amount);                              ║
║      52 +     return refund;                                                                     ║
║      53 +   }                                                                                    ║
║      54 +                                                                                        ║
║  43  55     async void(orderId: string): Promise<void> {                                         ║
║ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                 ║
║  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                         ║
║  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                    ║
║      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                         ║
║  73  85         try {                                                                            ║
║  74  86           return await call();                                                           ║
║  75  87         } catch (error) {                                                                ║
║  76     −         if (!isTransient(error)) throw error;                                          ║
║      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;          ║
║      89 +         await sleep(backoff(attempt));                                                 ║
║  77  90         }                                                                                ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab file   ] [ change   space read   c remark   t tree   ? keys   esc close
```
<!-- /grid:03-syntax-light-small -->

## 04. A. Syntax colours, side by side, light theme

Light theme, side by side on `u`.

`04-syntax-light-side-by-side-large.png` (200x60)

<!-- grid:04-syntax-light-side-by-side-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ════════════════════════════════════════════════════════════════════════════════════════════════ esc close ══╗
║ 12 files to read · 2 folded                                                                                                                                                                          ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ M packages/payments/src/gateway.ts   +16 −4                                      file 10 of 12 · change 2 of 5      before, at main │ after, at 4f1c2ab ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -38,6 +38,19 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/api/tests/orders/              │  38     async capture(orderId: string, amount: Money): Promise<Capture> {  │  38     async capture(orderId: string, amount: Money): Promise<Capture> {  ║
║    ○ M order_page.test.ts           +12 −2 │  39       const order = await this.orders.find(orderId);                   │  39       const order = await this.orders.find(orderId);                   ║
║  ▾ packages/api/tests/refunds/             │  40 −     return this.client.capture(order.paymentId, amount);             │  40 +     const capture = await this.client.capture(order.paymentId, …     ║
║    ○ A create_refund.test.ts           +84 │                                                                            │  41 +     await this.ledger.record("capture", order.id, amount);           ║
║                                            │                                                                            │  42 +     return capture;                                                  ║
║ INTERFACES AND DATA · 2                    │  41     }                                                                  │  43     }                                                                  ║
║  ▾ packages/api/                           │  42                                                                        │  44                                                                        ║
║    ○ M openapi.yaml                    +46 │                                                                            │  45 +   async refund(orderId: string, amount: Money, reason: …             ║
║  ▾ packages/db/migrations/                 │                                                                            │  46 +     const order = await this.orders.find(orderId);                   ║
║    ○ A 0042_refunds.sql                +31 │                                                                            │  47 +     if (amount.cents > order.captured.cents) {                       ║
║                                            │                                                                            │  48 +       throw new RefundTooLarge(order.id, amount);                    ║
║ CODE · 7                                   │                                                                            │  49 +     }                                                                ║
║  ▾ packages/api/src/orders/                │                                                                            │  50 +     const refund = await this.client.refund(order.paymentId, amount);║
║    ○ D legacy_refund.ts                −57 │▌                                                                           │  51 +     await this.ledger.record("refund", order.id, amount);            ║
║    ○ M order.ts                     +18 −6 │                                                                            │  52 +     return refund;                                                   ║
║  ▾ packages/api/src/refunds/               │                                                                            │  53 +   }                                                                  ║
║    ○ A policy.ts                       +41 │                                                                            │  54 +                                                                      ║
║    ○ A service.ts                      +96 │  43     async void(orderId: string): Promise<void> {                       │  55     async void(orderId: string): Promise<void> {                       ║
║  ▾ packages/api/src/                       │ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                                                                        ║
║    ○ M routes.ts                    +14 −1 │  71     private async retry<T>(call: () => Promise<T>): Promise<T> {       │  83     private async retry<T>(call: () => Promise<T>): Promise<T> {       ║
║  ▾ packages/payments/src/                  │  72 −     for (let attempt = 0; attempt < 3; attempt++) {                  │  84 +     for (let attempt = 0; attempt < this.retries; attempt++) {       ║
║▌   ○ M gateway.ts                   +16 −4 │  73         try {                                                          │  85         try {                                                          ║
║    ○ R client.ts → stripe_client.ts  +3 −3 │  74           return await call();                                         │  86           return await call();                                         ║
║                                            │  75         } catch (error) {                                              │  87         } catch (error) {                                              ║
║ CONFIGURATION · 1                          │  76 −         if (!isTransient(error)) throw error;                        │  88 +         if (!isTransient(error) || attempt === this.retries - 1) …   ║
║  ▾ packages/payments/                      │                                                                            │  89 +         await sleep(backoff(attempt));                               ║
║    ○ M package.json                  +2 −1 │  77         }                                                              │  90         }                                                              ║
║                                            │  78       }                                                                │  91       }                                                                ║
║ FOLDED · 2 · lock, generated               │  79 −     throw new Error("unreachable");                                  │                                                                            ║
║    ▸ M bun.lock                    +38 −12 │  80     }                                                                  │  92     }                                                                  ║
║    ▸ M packages/api/src/generate… +212 −40 │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab next file   ] [ next, previous change   space read   c remark   t tree   u one column   T plain tree   ? keys   esc close
```
<!-- /grid:04-syntax-light-side-by-side-large -->

`04-syntax-light-side-by-side-small.png` (100x30)

<!-- grid:04-syntax-light-side-by-side-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ refunds-api · +363 −74 ══════════════════════════════════════════════════ esc close ══╗
║ 12 files to read · 2 folded                                                               t tree ║
║ ‹ routes.ts   M gateway.ts +16 −4   stripe_client.ts ›                      file 10/12 · chg 2/5 ║
║  41  43     }                                                                                    ║
║  42  44                                                                                          ║
║      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {║
║      46 +     const order = await this.orders.find(orderId);                                     ║
║      47 +     if (amount.cents > order.captured.cents) {                                         ║
║      48 +       throw new RefundTooLarge(order.id, amount);                                      ║
║      49 +     }                                                                                  ║
║      50 +     const refund = await this.client.refund(order.paymentId, amount);                  ║
║▌     51 +     await this.ledger.record("refund", order.id, amount);                              ║
║      52 +     return refund;                                                                     ║
║      53 +   }                                                                                    ║
║      54 +                                                                                        ║
║  43  55     async void(orderId: string): Promise<void> {                                         ║
║ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                 ║
║  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                         ║
║  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                    ║
║      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                         ║
║  73  85         try {                                                                            ║
║  74  86           return await call();                                                           ║
║  75  87         } catch (error) {                                                                ║
║  76     −         if (!isTransient(error)) throw error;                                          ║
║      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;          ║
║      89 +         await sleep(backoff(attempt));                                                 ║
║  77  90         }                                                                                ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    too narrow for two columns: it needs 120 of them, and there are 100
```
<!-- /grid:04-syntax-light-side-by-side-small -->

## 05. A. A file in a language volee does not know: plain, and it says why

A file in a language volee does not know (an invented `.rules` file): it stays plain, in the colour of the text, with the grounds and the signs of a diff, and the first line of the file says why in one word and its reason: `plain: language not known`. The same place would say `plain: file too large` or `plain: colouring was slow`. No new key.

`05-syntax-unknown-language-large.png` (200x60)

<!-- grid:05-syntax-unknown-language-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ════════════════════════════════════════════════════════════════════════════════════════════════ esc close ══╗
║ 12 files to read · 2 folded                                                                                                                                                                          ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ A packages/payments/refund_limits.rules   +14   plain: language not known                                                 file 12 of 12 · change 1 of 1 ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -0,0 +1,14 @@                                                                                                                                        ║
║  ▾ packages/api/tests/orders/              │       1 + # what a refund may not exceed, read by RefundPolicy                                                                                          ║
║    ○ M order_page.test.ts           +12 −2 │       2 + limit full_refund                                                                                                                             ║
║  ▾ packages/api/tests/refunds/             │       3 +   when order.age_days <= 30                                                                                                                   ║
║    ○ A create_refund.test.ts           +84 │▌      4 +   allow amount <= order.captured - order.refunded                                                                                             ║
║                                            │       5 +                                                                                                                                               ║
║ INTERFACES AND DATA · 2                    │       6 + limit late_refund                                                                                                                             ║
║  ▾ packages/api/                           │       7 +   when order.age_days > 30                                                                                                                    ║
║    ○ M openapi.yaml                    +46 │       8 +   allow amount <= 5000 cents                                                                                                                  ║
║  ▾ packages/db/migrations/                 │       9 +   needs approval from support                                                                                                                 ║
║    ○ A 0042_refunds.sql                +31 │      10 +                                                                                                                                               ║
║                                            │      11 + limit gift_card                                                                                                                               ║
║ CODE · 7                                   │      12 +   when order.paid_with gift_card                                                                                                              ║
║  ▾ packages/api/src/orders/                │      13 +   deny "refunded by hand, see the runbook"                                                                                                    ║
║    ○ D legacy_refund.ts                −57 │      14 + end                                                                                                                                           ║
║    ○ M order.ts                     +18 −6 │                                                                                                                                                         ║
║  ▾ packages/api/src/refunds/               │                                                                                                                                                         ║
║    ○ A policy.ts                       +41 │                                                                                                                                                         ║
║    ○ A service.ts                      +96 │                                                                                                                                                         ║
║  ▾ packages/api/src/                       │                                                                                                                                                         ║
║    ○ M routes.ts                    +14 −1 │                                                                                                                                                         ║
║  ▾ packages/payments/src/                  │                                                                                                                                                         ║
║    ○ M gateway.ts                   +16 −4 │                                                                                                                                                         ║
║    ○ R client.ts → stripe_client.ts  +3 −3 │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║ CONFIGURATION · 1                          │                                                                                                                                                         ║
║  ▾ packages/payments/                      │                                                                                                                                                         ║
║▌   ○ A refund_limits.rules             +14 │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║ FOLDED · 2 · lock, generated               │                                                                                                                                                         ║
║    ▸ M bun.lock                    +38 −12 │                                                                                                                                                         ║
║    ▸ M packages/api/src/generate… +212 −40 │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab next file   ] [ next, previous change   space read   c remark   t tree   u side by side   T plain tree   ? keys   esc close
```
<!-- /grid:05-syntax-unknown-language-large -->

`05-syntax-unknown-language-small.png` (100x30)

<!-- grid:05-syntax-unknown-language-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ refunds-api · +363 −74 ══════════════════════════════════════════════════ esc close ══╗
║ 12 files to read · 2 folded                                                               t tree ║
║ ‹    A refund_limits.rules +14    ›   plain: language not known             file 12/12 · chg 1/1 ║
║ @@ -0,0 +1,14 @@                                                                                 ║
║       1 + # what a refund may not exceed, read by RefundPolicy                                   ║
║       2 + limit full_refund                                                                      ║
║       3 +   when order.age_days <= 30                                                            ║
║▌      4 +   allow amount <= order.captured - order.refunded                                      ║
║       5 +                                                                                        ║
║       6 + limit late_refund                                                                      ║
║       7 +   when order.age_days > 30                                                             ║
║       8 +   allow amount <= 5000 cents                                                           ║
║       9 +   needs approval from support                                                          ║
║      10 +                                                                                        ║
║      11 + limit gift_card                                                                        ║
║      12 +   when order.paid_with gift_card                                                       ║
║      13 +   deny "refunded by hand, see the runbook"                                             ║
║      14 + end                                                                                    ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab file   ] [ change   space read   c remark   t tree   ? keys   esc close
```
<!-- /grid:05-syntax-unknown-language-small -->

## 06. B and D. The explanation of a large change, in French, with both diagrams

New, on `x` (explain). The explanation takes the place of the tree and the diff, in the same frame, and `esc` goes back to the diff. Left: what changes, why, what to look at first (each place is a file and a line, `j` `k` choose one, `↵` goes to that line in the diff), and what is not in the change. Right: the two diagrams approved on 2026-12-29. The parts touched are drawn by volee from git and the manifests, with no model, and hold only names, figures and signs, so they need no translation. The flow is drawn by the AI: every link is looked for in the code, 7 of 8 are found, the one that is not is dotted, red and counted, and the whole is labelled an opinion. **The language rule is shown here**: everything the session wrote (the three paragraphs, the title of the flow, the words on its arrows) is in French, because the person writes to their lead in French; every name of the code (`RefundService.create`, `0042_refunds.sql`) is untouched, in a colour of its own; the headings, the labels and the keys are volee's own and stay English. The first lines say that it is an opinion, which commit it is about and why it is in French. Keys: `x` opens it, `h` `l` go from the text to the parts and to the flow, `y` copies a diagram as Mermaid text, `a` asks again. At 100 columns the text is one page and each diagram another, on `l`.

`06-explanation-large-change-large.png` (200x60)

<!-- grid:06-explanation-large-change-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ══ Explanation ═══════════════════════════════════════════════════════════════════════════════════════════════ esc back to the diff ══╗
║ AI explanation · an opinion · of 4f1c2ab, this result · the review session, 52 s  │                                                                                                                  ║
║ written in French: what you write to your lead · code names stay as they are      │  THE PARTS TOUCHED   drawn by volee from git and the package.json files · no model · exact                       ║
║                                                                                   │                                                                                                                  ║
║ WHAT CHANGES                                                                      │                              ┏━ api ━━━━━━━━━━━━━━━━━━━━━━┓          ┏━ payments ━━━━━━━━━━━━━━━━━┓              ║
║ Un client peut être remboursé depuis la page de commande. La route POST           │  ┌─ web ──────────┐          ┃ 8 files  +311 −66          ┃          ┃ 3 files  +21 −8            ┃              ║
║ /orders/:id/refunds appelle RefundService.create, qui demande à                   │  │ 0 files        │─────────▶┃ + src/refunds/             ┃─────────▶┃ → stripe_client.ts         ┃              ║
║ RefundPolicy.allows si le montant est permis, puis passe par                      │  └────────────────┘          ┃ − legacy_refund.ts         ┃          ┃ ~ package.json             ┃              ║
║ PaymentGateway.refund. Chaque remboursement est écrit dans la table refunds,      │                              ┃ ~ openapi.yaml             ┃          ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛              ║
║ créée par la migration 0042_refunds.sql. L'ancien chemin, legacy_refund.ts, est   │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                        ┊                             ║
║ supprimé.                                                                         │                                            │                                       ┊                             ║
║                                                                                   │                                            │                                       ┊  new link                   ║
║ WHY                                                                               │                                            ▼                                       ┊  payments → db              ║
║ La demande : rembourser sans passer par le support. Le remboursement passe par    │                              ┏━ db ━━━━━━━━━━━━━━━━━━━━━━━┓                        ┊                             ║
║ PaymentGateway plutôt que par un service à part, pour garder un seul endroit qui  │                              ┃ 1 file  +31                ┃◀┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┘                             ║
║ parle au prestataire de paiement : c'est la décision que l'agent a déclarée.      │                              ┃ + 0042_refunds.sql         ┃  added in payments/package.json                      ║
║ client.ts devient stripe_client.ts parce que le nom disait trop peu.              │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                                                      ║
║                                                                                   │                                                                                                                  ║
║ LOOK AT FIRST   ↵ on one: that line in the diff                                   │  ━━ touched   ── not touched   ─▶ depends on, declared   ┈▶ link this change adds                                ║
║ ▸ 1 packages/payments/src/gateway.ts:47                                           │  + − ~ → added, removed, changed, renamed   web is linked to what is touched, so it is shown                     ║
║     Le contrôle compare au montant capturé, pas à ce qui reste après d'autres     │                                                                                                                  ║
║     remboursements : deux remboursements entiers passeraient.                     │                                                                                                                  ║
║   2 packages/db/migrations/0042_refunds.sql:3                                     │  LE PARCOURS D'UN REMBOURSEMENT   AI drawing · an opinion                                                        ║
║     Nouvelle table : la clé étrangère vers orders et l'index sur order_id sont à  │  7 of 8 links found in the code at 4f1c2ab · 1 not found, drawn dotted                                           ║
║     vérifier avant tout.                                                          │  the names are those of the code · the words are the session's, in your language                                 ║
║   3 packages/api/src/refunds/policy.ts:12                                         │                                                                                                                  ║
║     La règle des 30 jours est écrite en dur, alors que la demande parlait d'un    │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║     réglage.                                                                      │  │ page de commande   │── envoie ──────────▶│ POST /orders/:id/refunds   │  ✓ routes.ts:88                       ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║ NOT IN IT                                                                         │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║ Les cartes cadeaux ne sont pas couvertes, l'agent le dit lui-même.                │  │ routes             │── appelle ─────────▶│ RefundService.create       │  ✓ refunds/service.ts:24              ║
║ notifyCustomer est cité dans le rapport mais n'existe pas dans le code.           │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ RefundService      │── demande à ───────▶│ RefundPolicy.allows        │  ✓ refunds/policy.ts:12               ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ RefundService      │── rembourse par ───▶│ PaymentGateway.refund      │  ✓ payments/src/gateway.ts:45         ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ PaymentGateway     │── appelle ─────────▶│ StripeClient.refund        │  ✓ payments/src/stripe_client.ts:61   ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ PaymentGateway     │── enregistre ──────▶│ ledger.record              │  ✓ payments/src/gateway.ts:51         ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ ledger             │── écrit dans ──────▶│ table refunds              │  ✓ migrations/0042_refunds.sql:3      ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ RefundService      │┈┈ prévient ┈┈┈┈┈┈┈┈▶│ notifyCustomer             │  ✗ not found refunds/service.ts:71    ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │  volee opened each file at 4f1c2ab and looked for the name on that line. A drawing whose links all exist         ║
║                                                                                   │  can still leave out the one that matters: it is an opinion, and it gates nothing.                               ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║ j k a place   ↵ go to it   l the diagrams   a ask again                           │  h the text   j k a part, a step   ↵ go to that line   y copy as Mermaid text                                    ║
║                                                                                   │                                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again   esc back to the diff
```
<!-- /grid:06-explanation-large-change-large -->

`06-explanation-large-change-small.png` (100x30)

<!-- grid:06-explanation-large-change-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page ══ Explanation ════════════════════ esc back to the diff ══╗
║ AI explanation · an opinion · of 4f1c2ab, this result · the review session, 52 s                 ║
║ written in French: what you write to your lead · code names stay as they are                     ║
║                                                                                                  ║
║ WHAT CHANGES                                                                                     ║
║ Un client peut être remboursé depuis la page de commande. La route POST /orders/:id/refunds      ║
║ appelle RefundService.create, qui demande à RefundPolicy.allows si le montant est permis, puis   ║
║ passe par PaymentGateway.refund. Chaque remboursement est écrit dans la table refunds, créée par ║
║ la migration 0042_refunds.sql. L'ancien chemin, legacy_refund.ts, est supprimé.                  ║
║                                                                                                  ║
║ WHY                                                                                              ║
║ La demande : rembourser sans passer par le support. Le remboursement passe par PaymentGateway    ║
║ plutôt que par un service à part, pour garder un seul endroit qui parle au prestataire de        ║
║ paiement : c'est la décision que l'agent a déclarée. client.ts devient stripe_client.ts parce    ║
║ que le nom disait trop peu.                                                                      ║
║                                                                                                  ║
║ LOOK AT FIRST   ↵ on one: that line in the diff                                                  ║
║ ▸ 1 packages/payments/src/gateway.ts:47                                                          ║
║     Le contrôle compare au montant capturé, pas à ce qui reste après d'autres remboursements :   ║
║     deux remboursements entiers passeraient.                                                     ║
║   2 packages/db/migrations/0042_refunds.sql:3                                                    ║
║     Nouvelle table : la clé étrangère vers orders et l'index sur order_id sont à vérifier avant  ║
║     tout.                                                                                        ║
║   3 packages/api/src/refunds/policy.ts:12                                                        ║
║     La règle des 30 jours est écrite en dur, alors que la demande parlait d'un réglage.          ║
║                                                                                                  ║
║  text 1 of 3 · l the parts touched · l again the flow, 7 of 8 links found                        ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again
```
<!-- /grid:06-explanation-large-change-small -->

## 07. B. The explanation of a small change: no diagram

A small change (three files in one part): the same three paragraphs, shorter, and no diagram. The right side says why in two sentences: one part touched, so the tree says as much, and the session drew no flow. A diagram is drawn only when the change needs one.

`07-explanation-small-change-large.png` (200x60)

<!-- grid:07-explanation-small-change-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Round the cart total once · cart-totals · +48 −9 ══ Explanation ══════════════════════════════════════════════════════════════════════════════════════════════════ esc back to the diff ══╗
║ AI explanation · an opinion · of 4f1c2ab, this result · the review session, 52 s  │                                                                                                                  ║
║ written in French: what you write to your lead · code names stay as they are      │  THE PARTS TOUCHED   drawn by volee from git and the package.json files · no model · exact                       ║
║                                                                                   │                                                                                                                  ║
║ WHAT CHANGES                                                                      │  One part touched, web: the tree says as much, and nothing is drawn.                                             ║
║ Le total du panier est arrondi une seule fois, à la fin, dans cartTotal. Avant,   │                                                                                                                  ║
║ chaque ligne était arrondie puis additionnée, ce qui donnait un centime d'écart   │                                                                                                                  ║
║ sur quelques paniers. formatMoney ne change pas.                                  │  NO FLOW   the session drew none                                                                                 ║
║                                                                                   │                                                                                                                  ║
║ WHY                                                                               │  The change is one call that moves inside one function: a drawing would say no more than                         ║
║ La demande : le total affiché ne correspondait pas toujours au montant payé.      │  the two places above. A diagram is drawn only when the change needs one.                                        ║
║ Arrondir à la fin est la règle du service de paiement, donc les deux chiffres     │                                                                                                                  ║
║ sont désormais calculés de la même façon.                                         │                                                                                                                  ║
║                                                                                   │  3 files · +48 −9 · 1 commit · ✓ tested on this result                                                           ║
║ LOOK AT FIRST   ↵ on one: that line in the diff                                   │                                                                                                                  ║
║ ▸ 1 packages/web/src/cart/totals.ts:18                                            │                                                                                                                  ║
║     Le seul endroit où le calcul change : roundCents est appelé après             │                                                                                                                  ║
║     l'addition, plus dans la boucle.                                              │                                                                                                                  ║
║   2 packages/web/tests/cart/totals.test.ts:40                                     │                                                                                                                  ║
║     Le nouveau test couvre trois lignes à 0,335 : c'est le cas qui échouait.      │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║ NOT IN IT                                                                         │                                                                                                                  ║
║ Les remises en pourcentage ne sont pas touchées ; elles arrondissent encore par   │                                                                                                                  ║
║ ligne.                                                                            │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║ j k a place   ↵ go to it   l the diagrams   a ask again                           │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again   esc back to the diff
```
<!-- /grid:07-explanation-small-change-large -->

`07-explanation-small-change-small.png` (100x30)

<!-- grid:07-explanation-small-change-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Round the cart total once ══ Explanation ═════════════════════ esc back to the diff ══╗
║ AI explanation · an opinion · of 4f1c2ab, this result · the review session, 52 s                 ║
║ written in French: what you write to your lead · code names stay as they are                     ║
║                                                                                                  ║
║ WHAT CHANGES                                                                                     ║
║ Le total du panier est arrondi une seule fois, à la fin, dans cartTotal. Avant, chaque ligne     ║
║ était arrondie puis additionnée, ce qui donnait un centime d'écart sur quelques paniers.         ║
║ formatMoney ne change pas.                                                                       ║
║                                                                                                  ║
║ WHY                                                                                              ║
║ La demande : le total affiché ne correspondait pas toujours au montant payé. Arrondir à la fin   ║
║ est la règle du service de paiement, donc les deux chiffres sont désormais calculés de la même   ║
║ façon.                                                                                           ║
║                                                                                                  ║
║ LOOK AT FIRST   ↵ on one: that line in the diff                                                  ║
║ ▸ 1 packages/web/src/cart/totals.ts:18                                                           ║
║     Le seul endroit où le calcul change : roundCents est appelé après l'addition, plus dans la   ║
║     boucle.                                                                                      ║
║   2 packages/web/tests/cart/totals.test.ts:40                                                    ║
║     Le nouveau test couvre trois lignes à 0,335 : c'est le cas qui échouait.                     ║
║                                                                                                  ║
║ NOT IN IT                                                                                        ║
║ Les remises en pourcentage ne sont pas touchées ; elles arrondissent encore par ligne.           ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║  text 1 of 1 · no diagram: one part touched                                                      ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again
```
<!-- /grid:07-explanation-small-change-small -->

## 08. B. Before it is asked: the three things to ask for, and the price

What `x` (or `a`) shows when nothing was written for this commit. Nothing was spent, and the screen says so with the setting that explains it. The person can ask for the explanation alone, the review alone, or both in one pass of the same read-only session: three lines, `1` to `3` choose, `↵` asks, and the price of each is said before (tokens read and written, the time, the model; the figures here are invented). The parts touched are already drawn on the right, because they cost nothing. `r`, the key 0.33.0 has for the AI review, opens this same window with the third line chosen. The last line says in which language it will be written and the key that changes it.

`08-explanation-not-asked-large.png` (200x60)

<!-- grid:08-explanation-not-asked-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ══ Explanation ═══════════════════════════════════════════════════════════════════════════════════════════════ esc back to the diff ══╗
║ No explanation of this change yet. Nothing was asked, nothing was spent.          │                                                                                                                  ║
║ Your setting: only on a key · , changes when it is written                        │  THE PARTS TOUCHED   drawn by volee from git and the package.json files · no model · exact                       ║
║                                                                                   │                                                                                                                  ║
║ ASK THE REVIEW SESSION   the price is said before, nothing leaves before ↵        │                              ┏━ api ━━━━━━━━━━━━━━━━━━━━━━┓          ┏━ payments ━━━━━━━━━━━━━━━━━┓              ║
║                                                                                   │  ┌─ web ──────────┐          ┃ 8 files  +311 −66          ┃          ┃ 3 files  +21 −8            ┃              ║
║ ▸ 1 The explanation and the review, in one pass                                   │  │ 0 files        │─────────▶┃ + src/refunds/             ┃─────────▶┃ → stripe_client.ts         ┃              ║
║     about 26,000 tokens read, 3,100 written · about 50 s                          │  └────────────────┘          ┃ − legacy_refund.ts         ┃          ┃ ~ package.json             ┃              ║
║                                                                                   │                              ┃ ~ openapi.yaml             ┃          ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛              ║
║   2 The explanation alone                                                         │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                        ┊                             ║
║     what changes, why, what to look at first, a flow if one helps · about         │                                            │                                       ┊                             ║
║     22,000 read, 1,400 written                                                    │                                            │                                       ┊  new link                   ║
║                                                                                   │                                            ▼                                       ┊  payments → db              ║
║   3 The review alone                                                              │                              ┏━ db ━━━━━━━━━━━━━━━━━━━━━━━┓                        ┊                             ║
║     findings at their lines, as r does today · about 24,000 read, 1,900           │                              ┃ 1 file  +31                ┃◀┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┘                             ║
║     written                                                                       │                              ┃ + 0042_refunds.sql         ┃  added in payments/package.json                      ║
║                                                                                   │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                                                      ║
║ One read-only session of Haiku 5.5, the one the AI review uses. It reads the      │                                                                                                                  ║
║ change at 4f1c2ab and writes nothing in the repository. What it writes is kept    │  ━━ touched   ── not touched   ─▶ depends on, declared   ┈▶ link this change adds                                ║
║ for this commit: opening it again costs nothing, and one more commit makes it     │  + − ~ → added, removed, changed, renamed   web is linked to what is touched, so it is shown                     ║
║ say “of 4f1c2ab”.                                                                 │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║ It will be written in French: what you write to your lead · , to choose           │  LE PARCOURS D'UN REMBOURSEMENT   AI drawing · an opinion                                                        ║
║                                                                                   │  not asked: it is drawn with the explanation, when the change has a flow worth one                               ║
║ ↵ ask for both   1-3 choose   esc back to the diff                                │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    ↵ ask   1-3 choose   esc back to the diff
```
<!-- /grid:08-explanation-not-asked-large -->

`08-explanation-not-asked-small.png` (100x30)

<!-- grid:08-explanation-not-asked-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page ══ Explanation ════════════════════ esc back to the diff ══╗
║ No explanation of this change yet. Nothing was asked, nothing was spent.                         ║
║ Your setting: only on a key · , changes when it is written                                       ║
║                                                                                                  ║
║ ASK THE REVIEW SESSION   the price is said before, nothing leaves before ↵                       ║
║                                                                                                  ║
║ ▸ 1 The explanation and the review, in one pass                                                  ║
║     about 26,000 tokens read, 3,100 written · about 50 s                                         ║
║                                                                                                  ║
║   2 The explanation alone                                                                        ║
║     what changes, why, what to look at first, a flow if one helps · about 22,000 read, 1,400     ║
║     written                                                                                      ║
║                                                                                                  ║
║   3 The review alone                                                                             ║
║     findings at their lines, as r does today · about 24,000 read, 1,900 written                  ║
║                                                                                                  ║
║ One read-only session of Haiku 5.5, the one the AI review uses. It reads the change at 4f1c2ab   ║
║ and writes nothing in the repository. What it writes is kept for this commit: opening it again   ║
║ costs nothing, and one more commit makes it say “of 4f1c2ab”.                                    ║
║                                                                                                  ║
║ It will be written in French: what you write to your lead · , to choose                          ║
║                                                                                                  ║
║ ↵ ask for both   1-3 choose   esc back to the diff                                               ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    ↵ ask   1-3 choose   esc back to the diff
```
<!-- /grid:08-explanation-not-asked-small -->

## 09. B. While it is being written

While the session writes: the first line says what is being written, for how long and by which model; the paragraphs appear as they come; the flow waits for its steps, then each is checked. `esc` goes back to the diff and the writing goes on; `ctrl+x` stops it.

`09-explanation-being-written-large.png` (200x60)

<!-- grid:09-explanation-being-written-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ══ Explanation ═══════════════════════════════════════════════════════════════════════════════════════════════ esc back to the diff ══╗
║ ⠹ the review session writes the explanation and the review · 21 s · Haiku 5.5     │                                                                                                                  ║
║ esc goes back to the diff: it goes on, and the review says when it is there       │  THE PARTS TOUCHED   drawn by volee from git and the package.json files · no model · exact                       ║
║                                                                                   │                                                                                                                  ║
║ WHAT CHANGES                                                                      │                              ┏━ api ━━━━━━━━━━━━━━━━━━━━━━┓          ┏━ payments ━━━━━━━━━━━━━━━━━┓              ║
║ Un client peut être remboursé depuis la page de commande. La route POST           │  ┌─ web ──────────┐          ┃ 8 files  +311 −66          ┃          ┃ 3 files  +21 −8            ┃              ║
║ /orders/:id/refunds appelle RefundService.create, qui demande à                   │  │ 0 files        │─────────▶┃ + src/refunds/             ┃─────────▶┃ → stripe_client.ts         ┃              ║
║ RefundPolicy.allows si le montant est permis, puis passe par                      │  └────────────────┘          ┃ − legacy_refund.ts         ┃          ┃ ~ package.json             ┃              ║
║ PaymentGateway.refund. Chaque remboursement est écrit dans la table refunds,      │                              ┃ ~ openapi.yaml             ┃          ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛              ║
║ créée par la migration 0042_refunds.sql. L'ancien chemin, legacy_refund.ts, est   │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                        ┊                             ║
║ supprimé.                                                                         │                                            │                                       ┊                             ║
║                                                                                   │                                            │                                       ┊  new link                   ║
║ WHY                                                                               │                                            ▼                                       ┊  payments → db              ║
║ La demande : rembourser sans passer par le support. Le remboursement passe par    │                              ┏━ db ━━━━━━━━━━━━━━━━━━━━━━━┓                        ┊                             ║
║ PaymentGateway plutôt que ▏                                                       │                              ┃ 1 file  +31                ┃◀┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┘                             ║
║                                                                                   │                              ┃ + 0042_refunds.sql         ┃  added in payments/package.json                      ║
║ LOOK AT FIRST                                                                     │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                                                      ║
║ not written yet                                                                   │                                                                                                                  ║
║                                                                                   │  ━━ touched   ── not touched   ─▶ depends on, declared   ┈▶ link this change adds                                ║
║                                                                                   │  + − ~ → added, removed, changed, renamed   web is linked to what is touched, so it is shown                     ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │  LE PARCOURS D'UN REMBOURSEMENT   AI drawing · an opinion                                                        ║
║                                                                                   │  ⠹ waits for the steps of the session, then volee looks for each one in the code at 4f1c2ab                      ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    esc back to the diff, it goes on   ctrl+x stop it
```
<!-- /grid:09-explanation-being-written-large -->

`09-explanation-being-written-small.png` (100x30)

<!-- grid:09-explanation-being-written-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page ══ Explanation ════════════════════ esc back to the diff ══╗
║ ⠹ the review session writes the explanation and the review · 21 s · Haiku 5.5                    ║
║ esc goes back to the diff: it goes on, and the review says when it is there                      ║
║                                                                                                  ║
║ WHAT CHANGES                                                                                     ║
║ Un client peut être remboursé depuis la page de commande. La route POST /orders/:id/refunds      ║
║ appelle RefundService.create, qui demande à RefundPolicy.allows si le montant est permis, puis   ║
║ passe par PaymentGateway.refund. Chaque remboursement est écrit dans la table refunds, créée par ║
║ la migration 0042_refunds.sql. L'ancien chemin, legacy_refund.ts, est supprimé.                  ║
║                                                                                                  ║
║ WHY                                                                                              ║
║ La demande : rembourser sans passer par le support. Le remboursement passe par                   ║
║ PaymentGateway plutôt que ▏                                                                      ║
║                                                                                                  ║
║ LOOK AT FIRST                                                                                    ║
║ not written yet                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    esc back to the diff, it goes on   ctrl+x stop it
```
<!-- /grid:09-explanation-being-written-small -->

## 10. C. Settings: when the explanation is written

The settings of volee as they are in 0.33.0, with one new line beside "automatic review" in WHO DECIDES: "explanation of a change", with three values. "several parts ahead": written when a work finishes, if it touches several parts, on a key otherwise. "only on a key": never by itself. "always ahead": for every work. `←` `→` change it, as for the other lines. The right side says what each value does and, in yellow, that ahead of time spends quota without asking each time. An existing install starts at "only on a key" and the screen says so.

`10-settings-explanation-when-large.png` (200x60)

<!-- grid:10-settings-explanation-when-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
 ◇ behind this window: the tree, as it was






                                 ╔═ settings of volee ════════════════════════════════════════════════════════════════════════════════════════════════════════════════╗
                                 ║                                                                    │                                                               ║
                                 ║  WHO DECIDES ────────────────────────────────────────────────────  │ explanation of a change                                       ║
                                 ║    the lead answers for me     off                        default  │                                                               ║
                                 ║    automatic review            off                        default  │ When does the review session write what a change does, why,   ║
                                 ║  ▸ explanation of a change   ‹ only on a key ›            default  │ and what to look at first?                                    ║
                                 ║    language volee writes in    French what you write to your lead  │                                                               ║
                                 ║    reports                     wake                       default  │   several parts ahead                                         ║
                                 ║                                                                    │     Written when a work finishes, if it touches several       ║
                                 ║  TELLING YOU ────────────────────────────────────────────────────  │     parts. On a key otherwise.                                ║
                                 ║    sounds                      on                         default  │                                                               ║
                                 ║      volume                    70%   ▮▮▮▮▮▮▮▯▯▯           default  │ ▸ only on a key                                               ║
                                 ║      a question                Glass                      default  │     Nothing is written until you press a in the review        ║
                                 ║      a permission              none                       default  │     window. Spends nothing by itself.                         ║
                                 ║      an opinion                none                       default  │                                                               ║
                                 ║      work to review            none                       default  │   always ahead                                                ║
                                 ║    system notification         when unseen                default  │     Written when every work finishes, whatever its size.      ║
                                 ║    remind me after             30 min                     default  │                                                               ║
                                 ║    quiet hours                 none                       default  │ Ahead of time spends quota without asking each time: about    ║
                                 ║                                                                    │ the price of one AI review for each work that finishes. This  ║
                                 ║  HOW IT LOOKS ───────────────────────────────────────────────────  │ install started at “only on a key”: volee spends nothing it   ║
                                 ║    theme                       auto                       default  │ was not asked.                                                ║
                                 ║    animations                  on                         default  │                                                               ║
                                 ║    birds at rest               after 5 min                default  │ Set here for everything; a project or a mission can differ.   ║
                                 ║    plumage                     swallow                    default  │ In the review window, x shows the explanation and a asks for  ║
                                 ║                                                                    │ it, whatever is chosen here.                                  ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║  ↑↓ line   ← → change it   ↵ choose in a list   r back to the default   esc close                                                  ║
                                 ╚════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝















 SETTINGS    esc close
```
<!-- /grid:10-settings-explanation-when-large -->

`10-settings-explanation-when-small.png` (100x30)

<!-- grid:10-settings-explanation-when-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
 ╔═ settings of volee ════════════════════════════════════════════════════════════════════════════╗
 ║                                                                                                ║
 ║  WHO DECIDES ────────────────────────────────────────────────────────────────────────────────  ║
 ║    the lead answers for me     off                                                    default  ║
 ║    automatic review            off                                                    default  ║
 ║  ▸ explanation of a change   ‹ only on a key ›                                        default  ║
 ║    language volee writes in    French                             what you write to your lead  ║
 ║    reports                     wake                                                   default  ║
 ║  TELLING YOU ────────────────────────────────────────────────────────────────────────────────  ║
 ║    sounds                      on                                                     default  ║
 ║      volume                    70%   ▮▮▮▮▮▮▮▯▯▯                                       default  ║
 ║───────────────────────────────────────────────────────────────────────────────────── ▾ 12 more ║
 ║  explanation of a change                                                                       ║
 ║  When does the review session write what a change does, why, and what to look at first?        ║
 ║    several parts ahead                                                                         ║
 ║      Written when a work finishes, if it touches several parts. On a key otherwise.            ║
 ║  ▸ only on a key                                                                               ║
 ║      Nothing is written until you press a in the review window. Spends nothing by itself.      ║
 ║    always ahead                                                                                ║
 ║      Written when every work finishes, whatever its size.                                      ║
 ║  Ahead of time spends quota without asking each time: about the price of one AI review for     ║
 ║  each work that finishes. This install started at “only on a key”: volee spends nothing it     ║
 ║  was not asked.                                                                                ║
 ║                                                                                                ║
 ║                                                                                                ║
 ║                                                                                                ║
 ║  ↑↓ line   ← → change it   ↵ choose in a list   r back to the default   esc close              ║
 ╚════════════════════════════════════════════════════════════════════════════════════════════════╝
 SETTINGS    esc close
```
<!-- /grid:10-settings-explanation-when-small -->

## 11. C. Settings: the language volee writes in, and how it is known

The second new line: "language volee writes in". Its value is the language, and where the other lines say "default" it says how the language is known. The right side gives the rule (what volee writes for the person is in their language, names of the code are never translated, volee itself stays English) and the order, the first that answers: the language chosen here; what the person writes to their lead (their own typed messages, several of them, never a pasted text, a message of an agent or code; one sentence in another language changes nothing); the `language` setting of Claude Code; else not known. `↵` opens the list of languages.

`11-settings-language-large.png` (200x60)

<!-- grid:11-settings-language-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
 ◇ behind this window: the tree, as it was






                                 ╔═ settings of volee ════════════════════════════════════════════════════════════════════════════════════════════════════════════════╗
                                 ║                                                                    │                                                               ║
                                 ║  WHO DECIDES ────────────────────────────────────────────────────  │ language volee writes in                                      ║
                                 ║    the lead answers for me     off                        default  │                                                               ║
                                 ║    automatic review            off                        default  │ The explanation of a change, the summary of a work and the    ║
                                 ║    explanation of a change     only on a key              default  │ words in a drawing are written for you, in your language,     ║
                                 ║  ▸ language volee writes in  ‹ French what you write to your lead  │ whatever the language of the code, the commits or the         ║
                                 ║    reports                     wake                       default  │ instructions. Names of the code are never translated. volee   ║
                                 ║                                                                    │ itself stays in English.                                      ║
                                 ║  TELLING YOU ────────────────────────────────────────────────────  │                                                               ║
                                 ║    sounds                      on                         default  │ How it is known, the first that answers:                      ║
                                 ║      volume                    70%   ▮▮▮▮▮▮▮▯▯▯           default  │   1 the language chosen here   not set                        ║
                                 ║      a question                Glass                      default  │ ▸ 2 what you write to your lead   French, in your 14 last me  ║
                                 ║      a permission              none                       default  │   3 the language setting of Claude Code   not read: the line  ║
                                 ║      an opinion                none                       default  │   4 not known: English                                        ║
                                 ║      work to review            none                       default  │                                                               ║
                                 ║    system notification         when unseen                default  │ Only what you type counts: never a pasted text, a message of  ║
                                 ║    remind me after             30 min                     default  │ an agent or code. One sentence in another language changes    ║
                                 ║    quiet hours                 none                       default  │ nothing.                                                      ║
                                 ║                                                                    │                                                               ║
                                 ║  HOW IT LOOKS ───────────────────────────────────────────────────  │                                                               ║
                                 ║    theme                       auto                       default  │                                                               ║
                                 ║    animations                  on                         default  │                                                               ║
                                 ║    birds at rest               after 5 min                default  │                                                               ║
                                 ║    plumage                     swallow                    default  │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║  ↑↓ line   ← → change it   ↵ choose in a list   r back to the default   esc close                                                  ║
                                 ╚════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝















 SETTINGS    esc close
```
<!-- /grid:11-settings-language-large -->

`11-settings-language-small.png` (100x30)

<!-- grid:11-settings-language-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
 ╔═ settings of volee ════════════════════════════════════════════════════════════════════════════╗
 ║                                                                                                ║
 ║  WHO DECIDES ────────────────────────────────────────────────────────────────────────────────  ║
 ║    the lead answers for me     off                                                    default  ║
 ║    automatic review            off                                                    default  ║
 ║    explanation of a change     only on a key                                          default  ║
 ║  ▸ language volee writes in  ‹ French ›                           what you write to your lead  ║
 ║    reports                     wake                                                   default  ║
 ║  TELLING YOU ────────────────────────────────────────────────────────────────────────────────  ║
 ║    sounds                      on                                                     default  ║
 ║      volume                    70%   ▮▮▮▮▮▮▮▯▯▯                                       default  ║
 ║───────────────────────────────────────────────────────────────────────────────────── ▾ 12 more ║
 ║  language volee writes in                                                                      ║
 ║  The explanation of a change, the summary of a work and the words in a drawing are written     ║
 ║  for you, in your language, whatever the language of the code, the commits or the              ║
 ║  instructions. Names of the code are never translated. volee itself stays in English.          ║
 ║  How it is known, the first that answers:                                                      ║
 ║    1 the language chosen here   not set                                                        ║
 ║  ▸ 2 what you write to your lead   French, in your 14 last messages to lead                    ║
 ║    3 the language setting of Claude Code   not read: the line above answered                   ║
 ║    4 not known: English                                                                        ║
 ║  Only what you type counts: never a pasted text, a message of an agent or code. One sentence   ║
 ║  in another language changes nothing.                                                          ║
 ║                                                                                                ║
 ║                                                                                                ║
 ║                                                                                                ║
 ║  ↑↓ line   ← → change it   ↵ choose in a list   r back to the default   esc close              ║
 ╚════════════════════════════════════════════════════════════════════════════════════════════════╝
 SETTINGS    esc close
```
<!-- /grid:11-settings-language-small -->

## 12. C. Settings: the language is not known

The same line when nothing answers: volee writes in English, and says so in yellow, with the key that chooses. The same sentence is the second line of an explanation written in that state.

`12-settings-language-not-known-large.png` (200x60)

<!-- grid:12-settings-language-not-known-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
 ◇ behind this window: the tree, as it was






                                 ╔═ settings of volee ════════════════════════════════════════════════════════════════════════════════════════════════════════════════╗
                                 ║                                                                    │                                                               ║
                                 ║  WHO DECIDES ────────────────────────────────────────────────────  │ language volee writes in                                      ║
                                 ║    the lead answers for me     off                        default  │                                                               ║
                                 ║    automatic review            off                        default  │ The explanation of a change, the summary of a work and the    ║
                                 ║    explanation of a change     only on a key              default  │ words in a drawing are written for you, in your language,     ║
                                 ║  ▸ language volee writes in  ‹ English ›  not known · ↵ to choose  │ whatever the language of the code, the commits or the         ║
                                 ║    reports                     wake                       default  │ instructions. Names of the code are never translated. volee   ║
                                 ║                                                                    │ itself stays in English.                                      ║
                                 ║  TELLING YOU ────────────────────────────────────────────────────  │                                                               ║
                                 ║    sounds                      on                         default  │ How it is known, the first that answers:                      ║
                                 ║      volume                    70%   ▮▮▮▮▮▮▮▯▯▯           default  │   1 the language chosen here   not set                        ║
                                 ║      a question                Glass                      default  │   2 what you write to your lead   no message of yours to a l  ║
                                 ║      a permission              none                       default  │   3 the language setting of Claude Code   not set             ║
                                 ║      an opinion                none                       default  │ ▸ 4 not known: English                                        ║
                                 ║      work to review            none                       default  │                                                               ║
                                 ║    system notification         when unseen                default  │ volee does not know your language, so it writes in English,   ║
                                 ║    remind me after             30 min                     default  │ and says so wherever it writes for you. ↵ here chooses one.   ║
                                 ║    quiet hours                 none                       default  │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║  HOW IT LOOKS ───────────────────────────────────────────────────  │                                                               ║
                                 ║    theme                       auto                       default  │                                                               ║
                                 ║    animations                  on                         default  │                                                               ║
                                 ║    birds at rest               after 5 min                default  │                                                               ║
                                 ║    plumage                     swallow                    default  │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║  ↑↓ line   ← → change it   ↵ choose in a list   r back to the default   esc close                                                  ║
                                 ╚════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝















 SETTINGS    esc close
```
<!-- /grid:12-settings-language-not-known-large -->

`12-settings-language-not-known-small.png` (100x30)

<!-- grid:12-settings-language-not-known-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
 ╔═ settings of volee ════════════════════════════════════════════════════════════════════════════╗
 ║                                                                                                ║
 ║  WHO DECIDES ────────────────────────────────────────────────────────────────────────────────  ║
 ║    the lead answers for me     off                                                    default  ║
 ║    automatic review            off                                                    default  ║
 ║    explanation of a change     only on a key                                          default  ║
 ║  ▸ language volee writes in  ‹ English ›                              not known · ↵ to choose  ║
 ║    reports                     wake                                                   default  ║
 ║  TELLING YOU ────────────────────────────────────────────────────────────────────────────────  ║
 ║    sounds                      on                                                     default  ║
 ║      volume                    70%   ▮▮▮▮▮▮▮▯▯▯                                       default  ║
 ║───────────────────────────────────────────────────────────────────────────────────── ▾ 12 more ║
 ║  language volee writes in                                                                      ║
 ║  The explanation of a change, the summary of a work and the words in a drawing are written     ║
 ║  for you, in your language, whatever the language of the code, the commits or the              ║
 ║  instructions. Names of the code are never translated. volee itself stays in English.          ║
 ║  How it is known, the first that answers:                                                      ║
 ║    1 the language chosen here   not set                                                        ║
 ║    2 what you write to your lead   no message of yours to a lead yet                           ║
 ║    3 the language setting of Claude Code   not set                                             ║
 ║  ▸ 4 not known: English                                                                        ║
 ║  volee does not know your language, so it writes in English, and says so wherever it writes    ║
 ║  for you. ↵ here chooses one.                                                                  ║
 ║                                                                                                ║
 ║                                                                                                ║
 ║                                                                                                ║
 ║  ↑↓ line   ← → change it   ↵ choose in a list   r back to the default   esc close              ║
 ╚════════════════════════════════════════════════════════════════════════════════════════════════╝
 SETTINGS    esc close
```
<!-- /grid:12-settings-language-not-known-small -->

## 13. C. An existing install: the review window says once that the choice exists

An existing install, the first time the review window opens after the update: one line, once, over the header. It says that the explanation exists, that it is written only on a key until the person chooses otherwise, and that `,` opens that choice. It is not a question and it holds nothing.

`13-review-says-once-large.png` (200x60)

<!-- grid:13-review-says-once-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ═══════════════════════════════════════════════════════════════════ esc close ══╗
║ new volee can explain a change before you read it. It is written only on a key (a) until you choose otherwise: , opens that choice. Said once.                                                       ║
║ ASKED    “Let a customer be refunded from the order page, with the reason kept.”   you, 2 h ago                                                                               i the whole request    ║
║ DONE     refunds-api says: endpoint, policy and gateway written, migration 0042 added, the old refund path removed. Left open: gift cards.                                                           ║
║ TO KNOW  volee checked: ✓ tested on this result  bun test · 212 passed · at 4f1c2ab   ·   12 files · +363 −74 · 5 commits · 3 parts   ·   start with the tests, then gateway.ts                      ║
║ 0 of 12 files read ▱▱▱▱▱▱▱▱▱▱▱▱ · 2 folded                                                                                                                x the explanation   d end the review       ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ M packages/payments/src/gateway.ts   +16 −4                                                                               file 10 of 12 · change 2 of 5 ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -38,6 +38,19 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/api/tests/orders/              │  38  38     async capture(orderId: string, amount: Money): Promise<Capture> {                                                                           ║
║    ○ M order_page.test.ts           +12 −2 │  39  39       const order = await this.orders.find(orderId);                                                                                            ║
║  ▾ packages/api/tests/refunds/             │  40     −     return this.client.capture(order.paymentId, amount);                                                                                      ║
║    ○ A create_refund.test.ts           +84 │      40 +     const capture = await this.client.capture(order.paymentId, amount);                                                                       ║
║                                            │      41 +     await this.ledger.record("capture", order.id, amount);                                                                                    ║
║ INTERFACES AND DATA · 2                    │      42 +     return capture;                                                                                                                           ║
║  ▾ packages/api/                           │  41  43     }                                                                                                                                           ║
║    ○ M openapi.yaml                    +46 │  42  44                                                                                                                                                 ║
║  ▾ packages/db/migrations/                 │      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {                                                       ║
║    ○ A 0042_refunds.sql                +31 │      46 +     const order = await this.orders.find(orderId);                                                                                            ║
║                                            │      47 +     if (amount.cents > order.captured.cents) {                                                                                                ║
║ CODE · 7                                   │      48 +       throw new RefundTooLarge(order.id, amount);                                                                                             ║
║  ▾ packages/api/src/orders/                │      49 +     }                                                                                                                                         ║
║    ○ D legacy_refund.ts                −57 │      50 +     const refund = await this.client.refund(order.paymentId, amount);                                                                         ║
║    ○ M order.ts                     +18 −6 │▌     51 +     await this.ledger.record("refund", order.id, amount);                                                                                     ║
║  ▾ packages/api/src/refunds/               │      52 +     return refund;                                                                                                                            ║
║    ○ A policy.ts                       +41 │      53 +   }                                                                                                                                           ║
║    ○ A service.ts                      +96 │      54 +                                                                                                                                               ║
║  ▾ packages/api/src/                       │  43  55     async void(orderId: string): Promise<void> {                                                                                                ║
║    ○ M routes.ts                    +14 −1 │ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/payments/src/                  │  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                                                                                ║
║▌   ○ M gateway.ts                   +16 −4 │  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                                                                           ║
║    ○ R client.ts → stripe_client.ts  +3 −3 │      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                                                                                ║
║                                            │  73  85         try {                                                                                                                                   ║
║ CONFIGURATION · 1                          │  74  86           return await call();                                                                                                                  ║
║  ▾ packages/payments/                      │  75  87         } catch (error) {                                                                                                                       ║
║    ○ M package.json                  +2 −1 │  76     −         if (!isTransient(error)) throw error;                                                                                                 ║
║                                            │      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;                                                                 ║
║ FOLDED · 2 · lock, generated               │      89 +         await sleep(backoff(attempt));                                                                                                        ║
║    ▸ M bun.lock                    +38 −12 │  77  90         }                                                                                                                                       ║
║    ▸ M packages/api/src/generate… +212 −40 │  78  91       }                                                                                                                                         ║
║                                            │  79     −     throw new Error("unreachable");                                                                                                           ║
║                                            │  80  92     }                                                                                                                                           ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab next file   ] [ next, previous change   space read   c remark   t tree   u side by side   x explain   d end the review   ? keys   esc close
```
<!-- /grid:13-review-says-once-large -->

`13-review-says-once-small.png` (100x30)

<!-- grid:13-review-says-once-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ═════════════════════ esc close ══╗
║ new a change explained, only on a key (a) until you choose: , · said once                        ║
║ ✓ tested on this result · 12 files · refunds-api says: endpoint, policy, gateway…     i the work ║
║ 0 of 12 read ▱▱▱▱▱▱▱▱▱▱▱▱ · 2 folded                           x explain  d end  t tree          ║
║ ‹ routes.ts   M gateway.ts +16 −4   stripe_client.ts ›                      file 10/12 · chg 2/5 ║
║  41  43     }                                                                                    ║
║  42  44                                                                                          ║
║      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {║
║      46 +     const order = await this.orders.find(orderId);                                     ║
║      47 +     if (amount.cents > order.captured.cents) {                                         ║
║      48 +       throw new RefundTooLarge(order.id, amount);                                      ║
║      49 +     }                                                                                  ║
║      50 +     const refund = await this.client.refund(order.paymentId, amount);                  ║
║▌     51 +     await this.ledger.record("refund", order.id, amount);                              ║
║      52 +     return refund;                                                                     ║
║      53 +   }                                                                                    ║
║      54 +                                                                                        ║
║  43  55     async void(orderId: string): Promise<void> {                                         ║
║ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                 ║
║  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                         ║
║  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                    ║
║      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                         ║
║  73  85         try {                                                                            ║
║  74  86           return await call();                                                           ║
║  75  87         } catch (error) {                                                                ║
║  76     −         if (!isTransient(error)) throw error;                                          ║
║      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;          ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab file   ] [ change   space read   c remark   t tree   x explain   d end   ? keys
```
<!-- /grid:13-review-says-once-small -->

## 14. C. A new install: the guided start asks

A new install: one more step of the guided start, drawn like the "good practice" step of 0.32.0. Three choices, the price of each in a line, the cursor on "only on a key"; `esc` skips, and skipping means "only on a key".

`14-guided-start-explanation-large.png` (200x60)

<!-- grid:14-guided-start-explanation-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
 setup · nothing has been written
                                             ┏━ the explanation of a change · asked once ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
                                             ┃                                                                                                            ┃
                                             ┃  An explanation of each change before you read it: when does volee ask for one?                            ┃
                                             ┃                                                                                                            ┃
                                             ┃  ▸ only on a key                                                                                           ┃
                                             ┃      Nothing is written until you ask, with a in the review window.                                        ┃
                                             ┃      It spends nothing by itself.                                                                          ┃
                                             ┃                                                                                                            ┃
                                             ┃    ahead of time, when several parts are touched                                                           ┃
                                             ┃      Written when a work finishes and touches several parts; on a key otherwise.                           ┃
                                             ┃      About the price of one AI review for each such work.                                                  ┃
                                             ┃                                                                                                            ┃
                                             ┃    always ahead of time                                                                                    ┃
                                             ┃      Written when every work finishes.                                                                     ┃
                                             ┃      About the price of one AI review for each work.                                                       ┃
                                             ┃                                                                                                            ┃
                                             ┃  It is written by the read-only session of the AI review, in your language, and it is an opinion: it       ┃
                                             ┃  gates nothing. The parts touched are drawn by volee itself, from git, at no cost, whatever you choose.    ┃
                                             ┃                                                                                                            ┃
                                             ┃  You change it in the settings (,), for everything, a project or a mission.                                ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃  ↑↓ choose   ↵ keep   ← back   esc skip: only on a key                                                     ┃
                                             ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
 SETUP    4 of 6 · the explanation of a change                                                                                                                                    ↵ keep   esc skip
```
<!-- /grid:14-guided-start-explanation-large -->

`14-guided-start-explanation-small.png` (100x30)

<!-- grid:14-guided-start-explanation-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
 setup · nothing has been written
  ┏━ the explanation of a change · asked once ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
  ┃                                                                                              ┃
  ┃  An explanation of each change before you read it: when does volee ask for one?              ┃
  ┃                                                                                              ┃
  ┃  ▸ only on a key                                                                             ┃
  ┃      Nothing is written until you ask, with a in the review window.                          ┃
  ┃      It spends nothing by itself.                                                            ┃
  ┃                                                                                              ┃
  ┃    ahead of time, when several parts are touched                                             ┃
  ┃      Written when a work finishes and touches several parts; on a key otherwise.             ┃
  ┃      About the price of one AI review for each such work.                                    ┃
  ┃                                                                                              ┃
  ┃    always ahead of time                                                                      ┃
  ┃      Written when every work finishes.                                                       ┃
  ┃      About the price of one AI review for each work.                                         ┃
  ┃                                                                                              ┃
  ┃  It is written by the read-only session of the AI review, in your language, and it is an     ┃
  ┃  opinion: it gates nothing. The parts touched are drawn by volee itself, from git, at no     ┃
  ┃  cost, whatever you choose.                                                                  ┃
  ┃  You change it in the settings (,), for everything, a project or a mission.                  ┃
  ┃                                                                                              ┃
  ┃                                                                                              ┃
  ┃                                                                                              ┃
  ┃                                                                                              ┃
  ┃                                                                                              ┃
  ┃  ↑↓ choose   ↵ keep   ← back   esc skip: only on a key                                       ┃
  ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
 SETUP    4 of 6 · the explanation of a change                                ↵ keep   esc skip
```
<!-- /grid:14-guided-start-explanation-small -->

## 15. E. One key ends the review: three choices, the unread files said

`d` (done) in the review window ends the review. One window, three choices: nothing to report (the work leaves To review, and volee keeps that the person approved that commit); nothing to report, and merge (the same, then the confirmation of today); send my remarks (the window "Send remarks" of 0.33.0, unchanged). The files not read are counted and named in yellow, and the sentence says that it holds nothing. Drafts are said too: with drafts the cursor starts on the third line, without any on the first. `1` to `3` choose, `↵` does it, `esc` goes back to reading.

`15-end-three-choices-large.png` (200x60)

<!-- grid:15-end-three-choices-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ═══════════════════════════════════════════════════════════════════ esc close ══╗
║ ASKED    “Let a customer be refunded from the order page, with the reason kept.”   you, 2 h ago                                                                               i the whole request    ║
║ DONE     refunds-api says: endpoint, policy and gateway written, migration 0042 added, the old refund path removed. Left open: gift cards.                                                           ║
║ TO KNOW  volee checked: ✓ tested on this result  bun test · 212 passed · at 4f1c2ab   ·   12 files · +363 −74 · 5 commits · 3 parts   ·   start with the tests, then gateway.ts                      ║
║ 3 of 12 files read ▰▰▰▱▱▱▱▱▱▱▱▱ · 2 folded  ·  2 remarks to send                                                                                          x the explanation   d end the review       ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ M packages/payments/src/gateway.ts   +16 −4                                                                               file 10 of 12 · change 2 of 5 ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -38,6 +38,19 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/api/tests/orders/              │  38  38     async capture(orderId: string, amount: Money): Promise<Capture> {                                                                           ║
║    ✓ M order_page.test.ts           +12 −2 │  39  39       const order = await this.orders.find(orderId);                                                                                            ║
║  ▾ packages/api/tests/refunds/             │  40     −     return this.client.capture(order.paymentId, amount);                                                                                      ║
║    ✓ A create_refund.test.ts           +84 │      40 +     const capture = await this.client.capture(order.paymentId, amount);                                                                       ║
║                                            │      41 +     await this.ledger.record("capture", order.id, amount);                                                                                    ║
║ INTERFACES AND DATA · 2                    │      42 +     return capture;                                                                                                                           ║
║  ▾ packages/api/                          ╔═ End the review of refunds-api ══════════════════════════════════════════════════════════════════════════════╗                                           ║
║    ○ M openapi.yaml                    +46║                                                                                                              ║                                           ║
║  ▾ packages/db/migrations/                ║  You read 3 of 12 files. 9 are not read, and that holds nothing:                                             ║                                           ║
║    ✓ A 0042_refunds.sql                +31║  openapi.yaml, legacy_refund.ts, order.ts, policy.ts, service.ts, routes.ts, gateway.ts, stripe_client.ts,   ║                                           ║
║                                           ║  package.json                                                                                                ║                                           ║
║ CODE · 7                                  ║  2 remarks are drafts.                                                                                       ║                                           ║
║  ▾ packages/api/src/orders/               ║                                                                                                              ║                                           ║
║    ○ D legacy_refund.ts                −57║    1 Nothing to report                                                                                       ║                                           ║
║    ○ M order.ts                     +18 −6║      The work leaves To review. volee keeps that you approved 4f1c2ab, and brings the work back if the       ║                                           ║
║  ▾ packages/api/src/refunds/              ║      branch moves. Your 2 drafts are kept, not sent.                                                         ║                                           ║
║    ○ A policy.ts                       +41║                                                                                                              ║                                           ║
║    ○ A service.ts                      +96║    2 Nothing to report, and merge                                                                            ║                                           ║
║  ▾ packages/api/src/                      ║      The same, then the merge of mission/refunds into main is asked once more, as m asks today.              ║                                           ║
║    ○ M routes.ts                    +14 −1║                                                                                                              ║                                           ║
║  ▾ packages/payments/src/                 ║  ▸ 3 Send my 2 remarks                                                                                       ║                                           ║
║▌   ○ M gateway.ts                 ✎ +16 −4║      As one fix request, which you read word for word first. The work stays in To review until               ║                                           ║
║    ○ R client.ts → stripe_client.ts  +3 −3║      refunds-api answers.                                                                                    ║                                           ║
║                                           ║                                                                                                              ║                                           ║
║ CONFIGURATION · 1                         ║                                                                                                              ║                                           ║
║  ▾ packages/payments/                     ║                                                                                                              ║                                           ║
║    ○ M package.json                  +2 −1╚═ ↵ does what is chosen   1-3 choose   esc not yet ═══════════════════════════════════════════════════════════╝                                           ║
║                                            │      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;                                                                 ║
║ FOLDED · 2 · lock, generated               │      89 +         await sleep(backoff(attempt));                                                                                                        ║
║    ▸ M bun.lock                    +38 −12 │  77  90         }                                                                                                                                       ║
║    ▸ M packages/api/src/generate… +212 −40 │  78  91       }                                                                                                                                         ║
║                                            │  79     −     throw new Error("unreachable");                                                                                                           ║
║                                            │  80  92     }                                                                                                                                           ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    ↵ does what is chosen   1-3 choose   esc not yet
```
<!-- /grid:15-end-three-choices-large -->

`15-end-three-choices-small.png` (100x30)

<!-- grid:15-end-three-choices-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ═════════════════════ esc close ══╗
║ ✓ tested on this result · 12 files · refunds-api says: endpoint, policy, gateway…     i the work ║
║ 3 of 12 read ▰▰▰▱▱▱▱▱▱▱▱▱ · 2 folded  ·  ✎ 2                   x explain  d end  t tree          ║
║ ‹ routes.ts   M gateway.ts +16 −4   stripe_client.ts ›                      file 10/12 · chg 2/5 ║
║ ╔═ End the review of refunds-api ══════════════════════════════════════════════════════════════╗ ║
║ ║                                                                                              ║ ║
║✎║  You read 3 of 12 files. 9 are not read, and that holds nothing:                             ║{║
║ ║  openapi.yaml, legacy_refund.ts, order.ts, policy.ts, service.ts, routes.ts, gateway.ts,     ║ ║
║ ║  stripe_client.ts, package.json                                                              ║ ║
║ ║  2 remarks are drafts.                                                                       ║ ║
║ ║                                                                                              ║ ║
║ ║    1 Nothing to report                                                                       ║ ║
║▌║      The work leaves To review. volee keeps that you approved 4f1c2ab, and brings the        ║ ║
║ ║      work back if the branch moves. Your 2 drafts are kept, not sent.                        ║ ║
║ ║    2 Nothing to report, and merge                                                            ║ ║
║ ║      The same, then the merge of mission/refunds into main is asked once more, as m asks     ║ ║
║ ║      today.                                                                                  ║ ║
║ ║  ▸ 3 Send my 2 remarks                                                                       ║ ║
║ ║      As one fix request, which you read word for word first. The work stays in To review     ║ ║
║ ║      until refunds-api answers.                                                              ║ ║
║ ║                                                                                              ║ ║
║ ║                                                                                              ║ ║
║ ╚═ ↵ does what is chosen   1-3 choose   esc not yet ═══════════════════════════════════════════╝ ║
║  75  87         } catch (error) {                                                                ║
║  76     −         if (!isTransient(error)) throw error;                                          ║
║      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;          ║
║      89 +         await sleep(backoff(attempt));                                                 ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    ↵ does what is chosen   1-3 choose   esc not yet
```
<!-- /grid:15-end-three-choices-small -->

## 16. E. Every file is read: volee offers to end

When the last file is marked read, one green line over the header offers to end, with the key. It is a line, not a window: nothing opens by itself under the person's hands.

`16-end-offered-all-read-large.png` (200x60)

<!-- grid:16-end-offered-all-read-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ═══════════════════════════════════════════════════════════════════ esc close ══╗
║ ✓ Every file is read. d ends the review: nothing to report, nothing to report and merge, or your remarks.                                                                                            ║
║ ASKED    “Let a customer be refunded from the order page, with the reason kept.”   you, 2 h ago                                                                               i the whole request    ║
║ DONE     refunds-api says: endpoint, policy and gateway written, migration 0042 added, the old refund path removed. Left open: gift cards.                                                           ║
║ TO KNOW  volee checked: ✓ tested on this result  bun test · 212 passed · at 4f1c2ab   ·   12 files · +363 −74 · 5 commits · 3 parts   ·   start with the tests, then gateway.ts                      ║
║ 12 of 12 files read ▰▰▰▰▰▰▰▰▰▰▰▰ · 2 folded                                                                                                               x the explanation   d end the review       ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ M packages/payments/src/gateway.ts   +16 −4                                                                               file 10 of 12 · change 2 of 5 ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -38,6 +38,19 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/api/tests/orders/              │  38  38     async capture(orderId: string, amount: Money): Promise<Capture> {                                                                           ║
║    ✓ M order_page.test.ts           +12 −2 │  39  39       const order = await this.orders.find(orderId);                                                                                            ║
║  ▾ packages/api/tests/refunds/             │  40     −     return this.client.capture(order.paymentId, amount);                                                                                      ║
║    ✓ A create_refund.test.ts           +84 │      40 +     const capture = await this.client.capture(order.paymentId, amount);                                                                       ║
║                                            │      41 +     await this.ledger.record("capture", order.id, amount);                                                                                    ║
║ INTERFACES AND DATA · 2                    │      42 +     return capture;                                                                                                                           ║
║  ▾ packages/api/                           │  41  43     }                                                                                                                                           ║
║    ✓ M openapi.yaml                    +46 │  42  44                                                                                                                                                 ║
║  ▾ packages/db/migrations/                 │      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {                                                       ║
║    ✓ A 0042_refunds.sql                +31 │      46 +     const order = await this.orders.find(orderId);                                                                                            ║
║                                            │      47 +     if (amount.cents > order.captured.cents) {                                                                                                ║
║ CODE · 7                                   │      48 +       throw new RefundTooLarge(order.id, amount);                                                                                             ║
║  ▾ packages/api/src/orders/                │      49 +     }                                                                                                                                         ║
║    ✓ D legacy_refund.ts                −57 │      50 +     const refund = await this.client.refund(order.paymentId, amount);                                                                         ║
║    ✓ M order.ts                     +18 −6 │▌     51 +     await this.ledger.record("refund", order.id, amount);                                                                                     ║
║  ▾ packages/api/src/refunds/               │      52 +     return refund;                                                                                                                            ║
║    ✓ A policy.ts                       +41 │      53 +   }                                                                                                                                           ║
║    ✓ A service.ts                      +96 │      54 +                                                                                                                                               ║
║  ▾ packages/api/src/                       │  43  55     async void(orderId: string): Promise<void> {                                                                                                ║
║    ✓ M routes.ts                    +14 −1 │ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/payments/src/                  │  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                                                                                ║
║▌   ✓ M gateway.ts                   +16 −4 │  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                                                                           ║
║    ✓ R client.ts → stripe_client.ts  +3 −3 │      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                                                                                ║
║                                            │  73  85         try {                                                                                                                                   ║
║ CONFIGURATION · 1                          │  74  86           return await call();                                                                                                                  ║
║  ▾ packages/payments/                      │  75  87         } catch (error) {                                                                                                                       ║
║    ✓ M package.json                  +2 −1 │  76     −         if (!isTransient(error)) throw error;                                                                                                 ║
║                                            │      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;                                                                 ║
║ FOLDED · 2 · lock, generated               │      89 +         await sleep(backoff(attempt));                                                                                                        ║
║    ▸ M bun.lock                    +38 −12 │  77  90         }                                                                                                                                       ║
║    ▸ M packages/api/src/generate… +212 −40 │  78  91       }                                                                                                                                         ║
║                                            │  79     −     throw new Error("unreachable");                                                                                                           ║
║                                            │  80  92     }                                                                                                                                           ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab next file   ] [ next, previous change   space read   c remark   t tree   u side by side   x explain   d end the review   ? keys   esc close
```
<!-- /grid:16-end-offered-all-read-large -->

`16-end-offered-all-read-small.png` (100x30)

<!-- grid:16-end-offered-all-read-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ═════════════════════ esc close ══╗
║ ✓ Every file is read. d ends the review: nothing to report, merge, or remarks.                   ║
║ ✓ tested on this result · 12 files · refunds-api says: endpoint, policy, gateway…     i the work ║
║ 12 of 12 read ▰▰▰▰▰▰▰▰▰▰▰▰ · 2 folded                          x explain  d end  t tree          ║
║ ‹ routes.ts   M gateway.ts +16 −4   stripe_client.ts ›                      file 10/12 · chg 2/5 ║
║  41  43     }                                                                                    ║
║  42  44                                                                                          ║
║      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {║
║      46 +     const order = await this.orders.find(orderId);                                     ║
║      47 +     if (amount.cents > order.captured.cents) {                                         ║
║      48 +       throw new RefundTooLarge(order.id, amount);                                      ║
║      49 +     }                                                                                  ║
║      50 +     const refund = await this.client.refund(order.paymentId, amount);                  ║
║▌     51 +     await this.ledger.record("refund", order.id, amount);                              ║
║      52 +     return refund;                                                                     ║
║      53 +   }                                                                                    ║
║      54 +                                                                                        ║
║  43  55     async void(orderId: string): Promise<void> {                                         ║
║ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                 ║
║  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                         ║
║  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                    ║
║      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                         ║
║  73  85         try {                                                                            ║
║  74  86           return await call();                                                           ║
║  75  87         } catch (error) {                                                                ║
║  76     −         if (!isTransient(error)) throw error;                                          ║
║      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;          ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab file   ] [ change   space read   c remark   t tree   x explain   d end   ? keys
```
<!-- /grid:16-end-offered-all-read-small -->

## 17. E. Nothing to report and merge: the confirmation of today

The second choice leads to the confirmation `m` shows today, word for word (`Mode::Merge` in `crates/volee-tui/src/act/draw.rs`): how it merges, the tip, the risk, the proof of the check, "No branch is deleted", `y` merges, `esc` cancels. Nothing is added to it, and it is the same daemon call.

`17-end-merge-confirmation-large.png` (200x60)

<!-- grid:17-end-merge-confirmation-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ═══════════════════════════════════════════════════════════════════ esc close ══╗
║ ASKED    “Let a customer be refunded from the order page, with the reason kept.”   you, 2 h ago                                                                               i the whole request    ║
║ DONE     refunds-api says: endpoint, policy and gateway written, migration 0042 added, the old refund path removed. Left open: gift cards.                                                           ║
║ TO KNOW  volee checked: ✓ tested on this result  bun test · 212 passed · at 4f1c2ab   ·   12 files · +363 −74 · 5 commits · 3 parts   ·   start with the tests, then gateway.ts                      ║
║ 12 of 12 files read ▰▰▰▰▰▰▰▰▰▰▰▰ · 2 folded                                                                                                               x the explanation   d end the review       ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ M packages/payments/src/gateway.ts   +16 −4                                                                               file 10 of 12 · change 2 of 5 ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -38,6 +38,19 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/api/tests/orders/              │  38  38     async capture(orderId: string, amount: Money): Promise<Capture> {                                                                           ║
║    ✓ M order_page.test.ts           +12 −2 │  39  39       const order = await this.orders.find(orderId);                                                                                            ║
║  ▾ packages/api/tests/refunds/             │  40     −     return this.client.capture(order.paymentId, amount);                                                                                      ║
║    ✓ A create_refund.test.ts           +84 │      40 +     const capture = await this.client.capture(order.paymentId, amount);                                                                       ║
║                                            │      41 +     await this.ledger.record("capture", order.id, amount);                                                                                    ║
║ INTERFACES AND DATA · 2                    │      42 +     return capture;                                                                                                                           ║
║  ▾ packages/api/                           │  41  43     }                                                                                                                                           ║
║    ✓ M openapi.yaml                    +46 │  42  44                                                                                                                                                 ║
║  ▾ packages/db/migrations/                 │      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {                                                       ║
║    ✓ A 0042_refunds.sql                +31 │      46 +     const order = await this.orders.find(orderId);                                                                                            ║
║                                            │      47 +     if (amount.cents > order.captured.cents) {                                                                                                ║
║ CODE · 7                                   │      48 +       throw new RefundTooLarge(order.id, amount);                                                                                             ║
║  ▾ packages/api/src/orders/                │      49 +     }                                                                                                                                         ║
║    ✓ D legacy_refund.ts                −57 │      50 +     const refund = await this.client.refund(order.paymentId, amount);                                                                         ║
║    ✓ M order.ts                     +18 −6 │▌     51 +     ╔═ merge mission/refunds into main? (refunds-api) ═══════════════════════════╗                                                            ║
║  ▾ packages/api/src/refunds/               │      52 +     ║                                                                            ║                                                            ║
║    ✓ A policy.ts                       +41 │      53 +   } ║  a merge commit on this machine · tip 4f1c2ab · risk medium                ║                                                            ║
║    ✓ A service.ts                      +96 │      54 +     ║  tested on this result: bun test, 212 passed, at 4f1c2ab                   ║                                                            ║
║  ▾ packages/api/src/                       │  43  55     as║                                                                            ║                                                            ║
║    ✓ M routes.ts                    +14 −1 │ @@ -71,9 +83,1║  No branch is deleted. The journal records the result.                     ║                                                            ║
║  ▾ packages/payments/src/                  │  71  83     pr║                                                                            ║                                                            ║
║▌   ✓ M gateway.ts                   +16 −4 │  72     −     ║                                                                            ║                                                            ║
║    ✓ R client.ts → stripe_client.ts  +3 −3 │      84 +     ╚═ y merge   esc cancel ═════════════════════════════════════════════════════╝                                                            ║
║                                            │  73  85         try {                                                                                                                                   ║
║ CONFIGURATION · 1                          │  74  86           return await call();                                                                                                                  ║
║  ▾ packages/payments/                      │  75  87         } catch (error) {                                                                                                                       ║
║    ✓ M package.json                  +2 −1 │  76     −         if (!isTransient(error)) throw error;                                                                                                 ║
║                                            │      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;                                                                 ║
║ FOLDED · 2 · lock, generated               │      89 +         await sleep(backoff(attempt));                                                                                                        ║
║    ▸ M bun.lock                    +38 −12 │  77  90         }                                                                                                                                       ║
║    ▸ M packages/api/src/generate… +212 −40 │  78  91       }                                                                                                                                         ║
║                                            │  79     −     throw new Error("unreachable");                                                                                                           ║
║                                            │  80  92     }                                                                                                                                           ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 CONFIRM    y yes   esc no
```
<!-- /grid:17-end-merge-confirmation-large -->

`17-end-merge-confirmation-small.png` (100x30)

<!-- grid:17-end-merge-confirmation-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ═════════════════════ esc close ══╗
║ ✓ tested on this result · 12 files · refunds-api says: endpoint, policy, gateway…     i the work ║
║ 12 of 12 read ▰▰▰▰▰▰▰▰▰▰▰▰ · 2 folded                          x explain  d end  t tree          ║
║ ‹ routes.ts   M gateway.ts +16 −4   stripe_client.ts ›                      file 10/12 · chg 2/5 ║
║  41  43     }                                                                                    ║
║  42  44                                                                                          ║
║      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {║
║      46 +     const order = await this.orders.find(orderId);                                     ║
║      47 +     if (amount.cents > order.captured.cents) {                                         ║
║      48 +╔═ merge mission/refunds into main? (refunds-api) ═══════════════════════════╗          ║
║      49 +║                                                                            ║          ║
║      50 +║  a merge commit on this machine · tip 4f1c2ab · risk medium                ║          ║
║▌     51 +║  tested on this result: bun test, 212 passed, at 4f1c2ab                   ║          ║
║      52 +║                                                                            ║          ║
║      53 +║  No branch is deleted. The journal records the result.                     ║          ║
║      54 +║                                                                            ║          ║
║  43  55  ║                                                                            ║          ║
║ @@ -71,9 ╚═ y merge   esc cancel ═════════════════════════════════════════════════════╝          ║
║  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                         ║
║  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                    ║
║      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                         ║
║  73  85         try {                                                                            ║
║  74  86           return await call();                                                           ║
║  75  87         } catch (error) {                                                                ║
║  76     −         if (!isTransient(error)) throw error;                                          ║
║      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;          ║
║      89 +         await sleep(backoff(attempt));                                                 ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 CONFIRM    y yes   esc no
```
<!-- /grid:17-end-merge-confirmation-small -->

## 18. E. A work already approved

The review window of a work already approved (opened with `d` from the tree, since the work is no longer in To review): one green line says at which commit, by whom, when, and that the branch did not move. `d` there offers to merge it or to take the approval back.

`18-review-approved-large.png` (200x60)

<!-- grid:18-review-approved-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ═══════════════════════════════════════════════════════════════════ esc close ══╗
║ ✓ approved at 4f1c2ab by you, 12 min ago · not merged · the branch did not move since   d merge it, or take the approval back                                                                        ║
║ ASKED    “Let a customer be refunded from the order page, with the reason kept.”   you, 2 h ago                                                                               i the whole request    ║
║ DONE     refunds-api says: endpoint, policy and gateway written, migration 0042 added, the old refund path removed. Left open: gift cards.                                                           ║
║ TO KNOW  volee checked: ✓ tested on this result  bun test · 212 passed · at 4f1c2ab   ·   12 files · +363 −74 · 5 commits · 3 parts   ·   start with the tests, then gateway.ts                      ║
║ 12 of 12 files read ▰▰▰▰▰▰▰▰▰▰▰▰ · 2 folded                                                                                                               x the explanation   d end the review       ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ M packages/payments/src/gateway.ts   +16 −4                                                                               file 10 of 12 · change 2 of 5 ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -38,6 +38,19 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/api/tests/orders/              │  38  38     async capture(orderId: string, amount: Money): Promise<Capture> {                                                                           ║
║    ✓ M order_page.test.ts           +12 −2 │  39  39       const order = await this.orders.find(orderId);                                                                                            ║
║  ▾ packages/api/tests/refunds/             │  40     −     return this.client.capture(order.paymentId, amount);                                                                                      ║
║    ✓ A create_refund.test.ts           +84 │      40 +     const capture = await this.client.capture(order.paymentId, amount);                                                                       ║
║                                            │      41 +     await this.ledger.record("capture", order.id, amount);                                                                                    ║
║ INTERFACES AND DATA · 2                    │      42 +     return capture;                                                                                                                           ║
║  ▾ packages/api/                           │  41  43     }                                                                                                                                           ║
║    ✓ M openapi.yaml                    +46 │  42  44                                                                                                                                                 ║
║  ▾ packages/db/migrations/                 │      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {                                                       ║
║    ✓ A 0042_refunds.sql                +31 │      46 +     const order = await this.orders.find(orderId);                                                                                            ║
║                                            │      47 +     if (amount.cents > order.captured.cents) {                                                                                                ║
║ CODE · 7                                   │      48 +       throw new RefundTooLarge(order.id, amount);                                                                                             ║
║  ▾ packages/api/src/orders/                │      49 +     }                                                                                                                                         ║
║    ✓ D legacy_refund.ts                −57 │      50 +     const refund = await this.client.refund(order.paymentId, amount);                                                                         ║
║    ✓ M order.ts                     +18 −6 │▌     51 +     await this.ledger.record("refund", order.id, amount);                                                                                     ║
║  ▾ packages/api/src/refunds/               │      52 +     return refund;                                                                                                                            ║
║    ✓ A policy.ts                       +41 │      53 +   }                                                                                                                                           ║
║    ✓ A service.ts                      +96 │      54 +                                                                                                                                               ║
║  ▾ packages/api/src/                       │  43  55     async void(orderId: string): Promise<void> {                                                                                                ║
║    ✓ M routes.ts                    +14 −1 │ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/payments/src/                  │  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                                                                                ║
║▌   ✓ M gateway.ts                   +16 −4 │  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                                                                           ║
║    ✓ R client.ts → stripe_client.ts  +3 −3 │      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                                                                                ║
║                                            │  73  85         try {                                                                                                                                   ║
║ CONFIGURATION · 1                          │  74  86           return await call();                                                                                                                  ║
║  ▾ packages/payments/                      │  75  87         } catch (error) {                                                                                                                       ║
║    ✓ M package.json                  +2 −1 │  76     −         if (!isTransient(error)) throw error;                                                                                                 ║
║                                            │      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;                                                                 ║
║ FOLDED · 2 · lock, generated               │      89 +         await sleep(backoff(attempt));                                                                                                        ║
║    ▸ M bun.lock                    +38 −12 │  77  90         }                                                                                                                                       ║
║    ▸ M packages/api/src/generate… +212 −40 │  78  91       }                                                                                                                                         ║
║                                            │  79     −     throw new Error("unreachable");                                                                                                           ║
║                                            │  80  92     }                                                                                                                                           ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab next file   ] [ next, previous change   space read   c remark   t tree   u side by side   x explain   d end the review   ? keys   esc close
```
<!-- /grid:18-review-approved-large -->

`18-review-approved-small.png` (100x30)

<!-- grid:18-review-approved-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ═════════════════════ esc close ══╗
║ ✓ approved at 4f1c2ab by you, 12 min ago · not merged   d merge it, or take the approval back    ║
║ ✓ tested on this result · 12 files · refunds-api says: endpoint, policy, gateway…     i the work ║
║ 12 of 12 read ▰▰▰▰▰▰▰▰▰▰▰▰ · 2 folded                          x explain  d end  t tree          ║
║ ‹ routes.ts   M gateway.ts +16 −4   stripe_client.ts ›                      file 10/12 · chg 2/5 ║
║  41  43     }                                                                                    ║
║  42  44                                                                                          ║
║      45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {║
║      46 +     const order = await this.orders.find(orderId);                                     ║
║      47 +     if (amount.cents > order.captured.cents) {                                         ║
║      48 +       throw new RefundTooLarge(order.id, amount);                                      ║
║      49 +     }                                                                                  ║
║      50 +     const refund = await this.client.refund(order.paymentId, amount);                  ║
║▌     51 +     await this.ledger.record("refund", order.id, amount);                              ║
║      52 +     return refund;                                                                     ║
║      53 +   }                                                                                    ║
║      54 +                                                                                        ║
║  43  55     async void(orderId: string): Promise<void> {                                         ║
║ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                 ║
║  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                         ║
║  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                    ║
║      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                         ║
║  73  85         try {                                                                            ║
║  74  86           return await call();                                                           ║
║  75  87         } catch (error) {                                                                ║
║  76     −         if (!isTransient(error)) throw error;                                          ║
║      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;          ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab file   ] [ change   space read   c remark   t tree   x explain   d end   ? keys
```
<!-- /grid:18-review-approved-small -->

## 19. E. Back because the branch moved after the approval, in the review window

A work that came back because the branch moved after the approval. Two lines say it: the commit that was approved, where the branch is now, how much changed; and that the window shows what changed since (`w` gives the whole change, the key ADR 0086 keeps for it). The files that changed carry `≠` in the tree, the others stay read, and the proof of the check says "changed since the test". The approval is not carried over to the new commit.

`19-review-back-after-approval-large.png` (200x60)

<!-- grid:19-review-back-after-approval-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ═══════════════════════════════════════════════════════════════════ esc close ══╗
║ ↺ back: the branch moved after your approval you approved 4f1c2ab 3 h ago, it is at 8c3d9e1 · 1 commit · 2 files · +9 −3                                                                             ║
║ shown: what changed since your approval · w the whole change · the approval of 4f1c2ab stays in the Journal and covers nothing newer                                                                 ║
║ ASKED    “Let a customer be refunded from the order page, with the reason kept.”   you, 2 h ago                                                                               i the whole request    ║
║ DONE     refunds-api says: endpoint, policy and gateway written, migration 0042 added, the old refund path removed. Left open: gift cards.                                                           ║
║ TO KNOW  volee checked: ≠ changed since the test  bun test passed at 4f1c2ab · 2 files changed after it   ·   12 files · +363 −74 · 5 commits · 3 parts   ·   start with the tests, then gateway.ts  ║
║ 10 of 12 files read ▰▰▰▰▰▰▰▰▰▰▱▱ · 2 folded                                                                                                               x the explanation   d end the review       ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ M packages/payments/src/gateway.ts   +16 −4                                                                               file 10 of 12 · change 1 of 1 ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -45,9 +45,10 @@ export class PaymentGateway {   (since 4f1c2ab)                                                                                      ║
║  ▾ packages/api/tests/orders/              │  45  45     async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {                                                       ║
║    ✓ M order_page.test.ts           +12 −2 │  46  46       const order = await this.orders.find(orderId);                                                                                            ║
║  ▾ packages/api/tests/refunds/             │  47     −     if (amount.cents > order.captured.cents) {                                                                                                ║
║    ≠ A create_refund.test.ts           +84 │      47 +     const left = order.captured.cents - order.refunded.cents;                                                                                 ║
║                                            │▌     48 +     if (amount.cents > left) {                                                                                                                ║
║ INTERFACES AND DATA · 2                    │  48  49         throw new RefundTooLarge(order.id, amount);                                                                                             ║
║  ▾ packages/api/                           │  49  50       }                                                                                                                                         ║
║    ✓ M openapi.yaml                    +46 │  50  51       const refund = await this.client.refund(order.paymentId, amount);                                                                         ║
║  ▾ packages/db/migrations/                 │  51  52       await this.ledger.record("refund", order.id, amount);                                                                                     ║
║    ✓ A 0042_refunds.sql                +31 │  52  53       return refund;                                                                                                                            ║
║                                            │  53  54     }                                                                                                                                           ║
║ CODE · 7                                   │                                                                                                                                                         ║
║  ▾ packages/api/src/orders/                │                                                                                                                                                         ║
║    ✓ D legacy_refund.ts                −57 │                                                                                                                                                         ║
║    ✓ M order.ts                     +18 −6 │                                                                                                                                                         ║
║  ▾ packages/api/src/refunds/               │                                                                                                                                                         ║
║    ✓ A policy.ts                       +41 │                                                                                                                                                         ║
║    ✓ A service.ts                      +96 │                                                                                                                                                         ║
║  ▾ packages/api/src/                       │                                                                                                                                                         ║
║    ✓ M routes.ts                    +14 −1 │                                                                                                                                                         ║
║  ▾ packages/payments/src/                  │                                                                                                                                                         ║
║▌   ≠ M gateway.ts                   +16 −4 │                                                                                                                                                         ║
║    ✓ R client.ts → stripe_client.ts  +3 −3 │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║ CONFIGURATION · 1                          │                                                                                                                                                         ║
║  ▾ packages/payments/                      │                                                                                                                                                         ║
║    ✓ M package.json                  +2 −1 │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║ FOLDED · 2 · lock, generated               │                                                                                                                                                         ║
║    ▸ M bun.lock                    +38 −12 │                                                                                                                                                         ║
║    ▸ M packages/api/src/generate… +212 −40 │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab next file   ] [ next, previous change   space read   c remark   t tree   u side by side   x explain   d end the review   ? keys   esc close
```
<!-- /grid:19-review-back-after-approval-large -->

`19-review-back-after-approval-small.png` (100x30)

<!-- grid:19-review-back-after-approval-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ═════════════════════ esc close ══╗
║ ↺ back: the branch moved after your approval 4f1c2ab → 8c3d9e1 · 2 files                         ║
║ shown: what changed since your approval · w the whole change                                     ║
║ ≠ changed since the test · 12 files · refunds-api says: endpoint, policy, gateway…    i the work ║
║ 10 of 12 read ▰▰▰▰▰▰▰▰▰▰▱▱ · 2 folded                          x explain  d end  t tree          ║
║ ‹ routes.ts   M gateway.ts +16 −4   stripe_client.ts ›                      file 10/12 · chg 1/1 ║
║ @@ -45,9 +45,10 @@ export class PaymentGateway {   (since 4f1c2ab)                               ║
║  45  45     async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {║
║  46  46       const order = await this.orders.find(orderId);                                     ║
║  47     −     if (amount.cents > order.captured.cents) {                                         ║
║      47 +     const left = order.captured.cents - order.refunded.cents;                          ║
║▌     48 +     if (amount.cents > left) {                                                         ║
║  48  49         throw new RefundTooLarge(order.id, amount);                                      ║
║  49  50       }                                                                                  ║
║  50  51       const refund = await this.client.refund(order.paymentId, amount);                  ║
║  51  52       await this.ledger.record("refund", order.id, amount);                              ║
║  52  53       return refund;                                                                     ║
║  53  54     }                                                                                    ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab file   ] [ change   space read   c remark   t tree   x explain   d end   ? keys
```
<!-- /grid:19-review-back-after-approval-small -->

## 20. E. Back because the branch moved after the approval, in To review

The same work in To review: its line in the list and its page both say "back: the branch moved after your approval", and "your reading" gives the commit approved and the commit of now.

`20-to-review-back-after-approval-large.png` (200x60)

<!-- grid:20-to-review-back-after-approval-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
 ◇ behind this window: the tree, as it was





              ╔═ To review ══ M Messages ═ J Journal ═ W Worktrees ═ H History ══════════════════════════════════════════════════════════════════════════════════════════════ esc close ═╗
              ║   3 to review · finished work holds nobody up                                                                                                             M Messages 1   ║
              ║  ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────  ║
              ║  FINISHED · 3 · nobody waits for an answer                 │                                                                                                             ║
              ║                                                            │  Round the cart total once   cart-totals · on its own · shop-web · ✓ has finished · 41 min                  ║
              ║    ^>   Refund from the order page                  6 min  │  ↺ back: the branch moved after your approval                                                               ║
              ║    RA   refunds-api · +363 −74 · ✓ tested on this result   │                                                                                                             ║
              ║                                                            │  ASKED     you, yesterday · your words                                                                      ║
              ║ ▌  <^   Round the cart total once                  41 min  │    “The total shown in the cart is sometimes one cent off what is paid. Fix it.”                            ║
              ║ ▌  CT   cart-totals · +57 −12 · ≠ changed since the test   │    the first sentence of 3 lines · v the whole request                                                      ║
              ║ ▌       ↺ back: the branch moved after your approval       │                                                                                                             ║
              ║                                                            │  DONE      what cart-totals said in its last report · its word, not a proof                                 ║
              ║    ^>   Prepare the shop project for agents           2 h  │    cartTotal rounds once, at the end; a test covers three lines at 0.335.                                   ║
              ║    SS   setup-shop · +120 −0 · ○ never tested              │    After your approval it added: percent discounts rounded the same way.                                    ║
              ║                                                            │    It says: “tests pass”. volee did not see them run on this result.                                        ║
              ║                                                            │                                                                                                             ║
              ║                                                            │  TO KNOW   what volee checked itself                                                                        ║
              ║                                                            │    check         ≠ changed since the test   bun test passed at 4f1c2ab · 2 files changed after it           ║
              ║                                                            │    size          +57 −12 · 3 files · 2 commits · 1 part · risk low                                          ║
              ║                                                            │    your reading  approved at 4f1c2ab 3 h ago · now at 8c3d9e1: 1 commit, 2 files, +9 −3                     ║
              ║                                                            │    start with    what changed since: totals.ts, totals.test.ts                                              ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │  One place to read: ↵ opens the review window, as d does. The review is ended there, with d.                ║
              ║                                                            │                                                                                                             ║
              ╚═ ↵ read the change ═ m merge ═ f ask for a fix ═ l later ═ x seen ═ i write ═ o its conversation ═ v the request ═ ↑↓ next work ═════════════════════════════════════════╝












 TO REVIEW    esc back to the tree   M Messages 1   J Journal   W Worktrees   H History   ? keys
```
<!-- /grid:20-to-review-back-after-approval-large -->

`20-to-review-back-after-approval-small.png` (100x30)

<!-- grid:20-to-review-back-after-approval-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ To review ══ M Messages ═ J Journal ═ W Worktrees ═ H History ══════════════════════ esc close ═╗
║   3 to review · finished work holds nobody up                                     M Messages 1   ║
║  ──────────────────────────────────────────────────────────────────────────────────────────────  ║
║   2 of 3   · Refund from the order    ✓ Round the cart total o   · Prepare the shop p   ↓ next   ║
║                                                                                                  ║
║   Round the cart total once   cart-totals · shop-web · ✓ has finished · 41 min                   ║
║   ↺ back: the branch moved after your approval                                                   ║
║                                                                                                  ║
║   ASKED     you, yesterday · your words                                                          ║
║     “The total shown in the cart is sometimes one cent off what is paid. Fix it.”                ║
║     the first sentence of 3 lines · v the whole request                                          ║
║                                                                                                  ║
║   DONE      what cart-totals said in its last report · its word, not a proof                     ║
║     cartTotal rounds once, at the end; a test covers three lines at 0.335.                       ║
║     After your approval it added: percent discounts rounded the same way.                        ║
║     It says: “tests pass”. volee did not see them run on this result.                            ║
║                                                                                                  ║
║   TO KNOW   what volee checked itself                                                            ║
║     check         ≠ changed since the test                                                       ║
║                   bun test passed at 4f1c2ab · 2 files changed after it                          ║
║     size          +57 −12 · 3 files · 2 commits · 1 part · risk low                              ║
║     your reading  approved at 4f1c2ab 3 h ago · now at 8c3d9e1: 1 commit, 2 files, +9 −3         ║
║     start with    what changed since: totals.ts, totals.test.ts                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
╚═ ↵ read the change ═ m merge ═ f ask for a fix ═ l later ═ x seen ═ i write ═════════════════════╝
 TO REVIEW    M Messages 1   J Journal   W Worktrees   ? keys
```
<!-- /grid:20-to-review-back-after-approval-small -->

## 21. F. To review: asked, done, to know, and one line of keys

To review says what each work is. The list is titled by the subject, with the agent's name, the size and the proof small under it. The page of a work has three parts: ASKED (the first sentence of the first request, in the person's own words); DONE (what the agent said in its last report, labelled "its word, not a proof"); TO KNOW (what volee checked itself: the check, the size, the reading, where to start). The five long choices of 0.33.0 are one line of keys in the bottom of the frame: `↵` read the change (it opens the review window, as `d` does: one place to read), `m` merge, `f` ask for a fix, `l` later, `x` seen, `i` write, `o` its conversation, `v` the request. At 100 columns it is one work at a time, as the narrow To review of today.

`21-to-review-large.png` (200x60)

<!-- grid:21-to-review-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
 ◇ behind this window: the tree, as it was





              ╔═ To review ══ M Messages ═ J Journal ═ W Worktrees ═ H History ══════════════════════════════════════════════════════════════════════════════════════════════ esc close ═╗
              ║   3 to review · finished work holds nobody up                                                                                                             M Messages 1   ║
              ║  ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────  ║
              ║  FINISHED · 3 · nobody waits for an answer                 │                                                                                                             ║
              ║                                                            │  Refund from the order page   refunds-api · worker of refunds · shop-api · ✓ has finished · 6 min           ║
              ║ ▌  ^>   Refund from the order page                  6 min  │                                                                                                             ║
              ║ ▌  RA   refunds-api · +363 −74 · ✓ tested on this result   │  ASKED     you, 2 h ago · your words                                                                        ║
              ║                                                            │    “Let a customer be refunded from the order page, with the reason kept.”                                  ║
              ║    <^   Round the cart total once                  41 min  │    the first sentence of 14 lines · v the whole request                                                     ║
              ║    CT   cart-totals · +57 −12 · ≠ changed since the test   │                                                                                                             ║
              ║         ↺ back: the branch moved after your approval       │  DONE      what refunds-api said in its last report · its word, not a proof                                 ║
              ║                                                            │    Endpoint POST /orders/:id/refunds, RefundPolicy, PaymentGateway.refund and the migration                 ║
              ║    ^>   Prepare the shop project for agents           2 h  │    0042_refunds.sql are written. The old path legacy_refund.ts is removed.                                  ║
              ║    SS   setup-shop · +120 −0 · ○ never tested              │    It says: “all tests pass”. Left open, in its words: partial refunds of a gift card.                      ║
              ║                                                            │                                                                                                             ║
              ║                                                            │  TO KNOW   what volee checked itself                                                                        ║
              ║                                                            │    check         ✓ tested on this result   bun test · 212 passed · 6 min ago · at 4f1c2ab                   ║
              ║                                                            │    size          +363 −74 · 12 files · 5 commits · 3 parts · risk medium: touches payments, a migration     ║
              ║                                                            │    your reading  3 of 12 files read · 2 remarks are drafts                                                  ║
              ║                                                            │    start with    the tests: create_refund.test.ts, then gateway.ts (reading order)                          ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │  One place to read: ↵ opens the review window, as d does. The review is ended there, with d.                ║
              ║                                                            │                                                                                                             ║
              ╚═ ↵ read the change ═ m merge ═ f ask for a fix ═ l later ═ x seen ═ i write ═ o its conversation ═ v the request ═ ↑↓ next work ═════════════════════════════════════════╝












 TO REVIEW    esc back to the tree   M Messages 1   J Journal   W Worktrees   H History   ? keys
```
<!-- /grid:21-to-review-large -->

`21-to-review-small.png` (100x30)

<!-- grid:21-to-review-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ To review ══ M Messages ═ J Journal ═ W Worktrees ═ H History ══════════════════════ esc close ═╗
║   3 to review · finished work holds nobody up                                     M Messages 1   ║
║  ──────────────────────────────────────────────────────────────────────────────────────────────  ║
║   1 of 3   ✓ Refund from the order    · Round the cart total o   · Prepare the shop p   ↓ next   ║
║                                                                                                  ║
║   Refund from the order page   refunds-api · shop-api · ✓ has finished · 6 min                   ║
║                                                                                                  ║
║   ASKED     you, 2 h ago · your words                                                            ║
║     “Let a customer be refunded from the order page, with the reason kept.”                      ║
║     the first sentence of 14 lines · v the whole request                                         ║
║                                                                                                  ║
║   DONE      what refunds-api said in its last report · its word, not a proof                     ║
║     Endpoint POST /orders/:id/refunds, RefundPolicy, PaymentGateway.refund and the migration     ║
║     0042_refunds.sql are written. The old path legacy_refund.ts is removed.                      ║
║     It says: “all tests pass”. Left open, in its words: partial refunds of a gift card.          ║
║                                                                                                  ║
║   TO KNOW   what volee checked itself                                                            ║
║     check         ✓ tested on this result                                                        ║
║                   bun test · 212 passed · 6 min ago · at 4f1c2ab                                 ║
║     size          +363 −74 · 12 files · 5 commits · 3 parts · risk medium                        ║
║     your reading  3 of 12 files read · 2 remarks are drafts                                      ║
║     start with    the tests: create_refund.test.ts, then gateway.ts (reading order)              ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
╚═ ↵ read the change ═ m merge ═ f ask for a fix ═ l later ═ x seen ═ i write ═════════════════════╝
 TO REVIEW    M Messages 1   J Journal   W Worktrees   ? keys
```
<!-- /grid:21-to-review-small -->

## 22. F. The whole request, on a key

`v` shows the whole request, exactly as the person wrote it, in a window over To review. In the review window the same text is on `i`.

`22-to-review-whole-request-large.png` (200x60)

<!-- grid:22-to-review-whole-request-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
 ◇ behind this window: the tree, as it was





              ╔═ To review ══ M Messages ═ J Journal ═ W Worktrees ═ H History ══════════════════════════════════════════════════════════════════════════════════════════════ esc close ═╗
              ║   3 to review · finished work holds nobody up                                                                                                             M Messages 1   ║
              ║  ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────  ║
              ║  FINISHED · 3 · nobody waits for an answer                 │                                                                                                             ║
              ║                                                            │  Refund from the order page   refunds-api · worker of refunds · shop-api · ✓ has finished · 6 min           ║
              ║ ▌  ^>   Refund from the order page                  6 min  │                                                                                                             ║
              ║ ▌  RA   refunds-api · +363 −74 · ✓ tested on this result   │  ASKED     you, 2 h ago · your words                                                                        ║
              ║                                   ╔═ What you asked refunds-api ══════════════════════════════════════════ you, 2 h ago · your words ╗”                                  ║
              ║    <^   Round the cart total once ║                                                                                                  ║                                   ║
              ║    CT   cart-totals · +57 −12 · ≠ ║  Let a customer be refunded from the order page, with the reason kept.                           ║                                   ║
              ║         ↺ back: the branch moved a║                                                                                                  ║of                                 ║
              ║                                   ║  - a button on the order page, only for an order that was paid                                   ║ and the migration                 ║
              ║    ^>   Prepare the shop project f║  - POST /orders/:id/refunds, with an amount and a reason                                         ║.                                  ║
              ║    SS   setup-shop · +120 −0 · ○ n║  - never more than what was captured, and not after 30 days (make it a setting)                  ║ a gift card.                      ║
              ║                                   ║  - go through the payment gateway we have, do not write a new client                             ║                                   ║
              ║                                   ║  - keep every refund in the database: who, when, how much, why                                   ║                                   ║
              ║                                   ║  - remove the old refund script once the new path works                                          ║ago · at 4f1c2ab                   ║
              ║                                   ║                                                                                                  ║ touches payments, a migration     ║
              ║                                   ║  Tests first. Do not touch the checkout. Gift cards can wait:                                    ║                                   ║
              ║                                   ║  say so in your report if you leave them out.                                                    ║ng order)                          ║
              ║                                   ║                                                                                                  ║                                   ║
              ║                                   ║  Ask me before any change to the orders table itself.                                            ║                                   ║
              ║                                   ║  When done, tell me what I should read first.                                                    ║                                   ║
              ║                                   ║                                                                                                  ║                                   ║
              ║                                   ║                                                                                                  ║                                   ║
              ║                                   ║                                                                                                  ║                                   ║
              ║                                   ║  14 lines · the first message of this work, exactly as you wrote it                              ║                                   ║
              ║                                   ║                                                                                                  ║                                   ║
              ║                                   ╚═ j k scroll   y copy   esc close ════════════════════════════════════════════════════════════════╝                                   ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │  One place to read: ↵ opens the review window, as d does. The review is ended there, with d.                ║
              ║                                                            │                                                                                                             ║
              ╚═ ↵ read the change ═ m merge ═ f ask for a fix ═ l later ═ x seen ═ i write ═ o its conversation ═ v the request ═ ↑↓ next work ═════════════════════════════════════════╝












 TO REVIEW    esc close
```
<!-- /grid:22-to-review-whole-request-large -->

`22-to-review-whole-request-small.png` (100x30)

<!-- grid:22-to-review-whole-request-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ To review ══ M Messages ═ J Journal ═ W Worktrees ═ H History ══════════════════════ esc close ═╗
║   3 to review · finished work holds nobody up                                     M Messages 1   ║
║  ──────────────────────────────────────────────────────────────────────────────────────────────  ║
║   1 of 3   ✓ Refund from the order    · Round the cart total o   · Prepare the shop p   ↓ next   ║
║   ╔═ What you asked refunds-api ══════════════════════════════════ you, 2 h ago · your words ╗   ║
║   ║                                                                                          ║   ║
║   ║  Let a customer be refunded from the order page, with the reason kept.                   ║   ║
║   ║                                                                                          ║   ║
║   ║  - a button on the order page, only for an order that was paid                           ║   ║
║   ║  - POST /orders/:id/refunds, with an amount and a reason                                 ║   ║
║   ║  - never more than what was captured, and not after 30 days (make it a setting)          ║   ║
║   ║  - go through the payment gateway we have, do not write a new client                     ║   ║
║   ║  - keep every refund in the database: who, when, how much, why                           ║   ║
║   ║  - remove the old refund script once the new path works                                  ║   ║
║   ║                                                                                          ║   ║
║   ║  Tests first. Do not touch the checkout. Gift cards can wait:                            ║   ║
║   ║  say so in your report if you leave them out.                                            ║   ║
║   ║                                                                                          ║   ║
║   ║  Ask me before any change to the orders table itself.                                    ║   ║
║   ║  When done, tell me what I should read first.                                            ║   ║
║   ║                                                                                          ║   ║
║   ║  14 lines · the first message of this work, exactly as you wrote it                      ║   ║
║   ║                                                                                          ║   ║
║   ╚═ j k scroll   y copy   esc close ════════════════════════════════════════════════════════╝   ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
╚═ ↵ read the change ═ m merge ═ f ask for a fix ═ l later ═ x seen ═ i write ═════════════════════╝
 TO REVIEW    esc close
```
<!-- /grid:22-to-review-whole-request-small -->

## 23. F. The same summary at the top of the review window

The same summary at the top of the review window: the subject in the title, then ASKED, DONE ("the agent says") and TO KNOW ("volee checked") on three lines at 200 columns, and the line of 0.33.0 (files read, folded, remarks) under them with the two new keys. At 100 columns it is two lines instead of one today, so the diff loses one line and no more; `i` shows the whole.

`23-review-summary-at-top-large.png` (200x60)

<!-- grid:23-review-summary-at-top-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ═══════════════════════════════════════════════════════════════════ esc close ══╗
║ ASKED    “Let a customer be refunded from the order page, with the reason kept.”   you, 2 h ago                                                                               i the whole request    ║
║ DONE     refunds-api says: endpoint, policy and gateway written, migration 0042 added, the old refund path removed. Left open: gift cards.                                                           ║
║ TO KNOW  volee checked: ✓ tested on this result  bun test · 212 passed · at 4f1c2ab   ·   12 files · +363 −74 · 5 commits · 3 parts   ·   start with the tests, then gateway.ts                      ║
║ 3 of 12 files read ▰▰▰▱▱▱▱▱▱▱▱▱ · 2 folded  ·  2 remarks to send                                                                                          x the explanation   d end the review       ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ M packages/payments/src/gateway.ts   +16 −4                                                                               file 10 of 12 · change 2 of 5 ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -38,6 +38,19 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/api/tests/orders/              │  38  38     async capture(orderId: string, amount: Money): Promise<Capture> {                                                                           ║
║    ✓ M order_page.test.ts           +12 −2 │  39  39       const order = await this.orders.find(orderId);                                                                                            ║
║  ▾ packages/api/tests/refunds/             │  40     −     return this.client.capture(order.paymentId, amount);                                                                                      ║
║    ✓ A create_refund.test.ts           +84 │      40 +     const capture = await this.client.capture(order.paymentId, amount);                                                                       ║
║                                            │      41 +     await this.ledger.record("capture", order.id, amount);                                                                                    ║
║ INTERFACES AND DATA · 2                    │      42 +     return capture;                                                                                                                           ║
║  ▾ packages/api/                           │  41  43     }                                                                                                                                           ║
║    ○ M openapi.yaml                    +46 │  42  44                                                                                                                                                 ║
║  ▾ packages/db/migrations/                 │✎     45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {                                                       ║
║    ✓ A 0042_refunds.sql                +31 │      46 +     const order = await this.orders.find(orderId);                                                                                            ║
║                                            │      47 +     if (amount.cents > order.captured.cents) {                                                                                                ║
║ CODE · 7                                   │      48 +       throw new RefundTooLarge(order.id, amount);                                                                                             ║
║  ▾ packages/api/src/orders/                │      49 +     }                                                                                                                                         ║
║    ○ D legacy_refund.ts                −57 │      50 +     const refund = await this.client.refund(order.paymentId, amount);                                                                         ║
║    ○ M order.ts                     +18 −6 │▌     51 +     await this.ledger.record("refund", order.id, amount);                                                                                     ║
║  ▾ packages/api/src/refunds/               │      52 +     return refund;                                                                                                                            ║
║    ○ A policy.ts                       +41 │      53 +   }                                                                                                                                           ║
║    ○ A service.ts                      +96 │      54 +                                                                                                                                               ║
║  ▾ packages/api/src/                       │  43  55     async void(orderId: string): Promise<void> {                                                                                                ║
║    ○ M routes.ts                    +14 −1 │ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/payments/src/                  │  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                                                                                ║
║▌   ○ M gateway.ts                 ✎ +16 −4 │  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                                                                           ║
║    ○ R client.ts → stripe_client.ts  +3 −3 │      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                                                                                ║
║                                            │  73  85         try {                                                                                                                                   ║
║ CONFIGURATION · 1                          │  74  86           return await call();                                                                                                                  ║
║  ▾ packages/payments/                      │  75  87         } catch (error) {                                                                                                                       ║
║    ○ M package.json                  +2 −1 │  76     −         if (!isTransient(error)) throw error;                                                                                                 ║
║                                            │      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;                                                                 ║
║ FOLDED · 2 · lock, generated               │      89 +         await sleep(backoff(attempt));                                                                                                        ║
║    ▸ M bun.lock                    +38 −12 │  77  90         }                                                                                                                                       ║
║    ▸ M packages/api/src/generate… +212 −40 │  78  91       }                                                                                                                                         ║
║                                            │  79     −     throw new Error("unreachable");                                                                                                           ║
║                                            │  80  92     }                                                                                                                                           ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab next file   ] [ next, previous change   space read   c remark   s send 2 remarks   t tree   u side by side   x explain   d end the review   ? keys   esc close
```
<!-- /grid:23-review-summary-at-top-large -->

`23-review-summary-at-top-small.png` (100x30)

<!-- grid:23-review-summary-at-top-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ═════════════════════ esc close ══╗
║ ✓ tested on this result · 12 files · refunds-api says: endpoint, policy, gateway…     i the work ║
║ 3 of 12 read ▰▰▰▱▱▱▱▱▱▱▱▱ · 2 folded  ·  ✎ 2                   x explain  d end  t tree          ║
║ ‹ routes.ts   M gateway.ts +16 −4   stripe_client.ts ›                      file 10/12 · chg 2/5 ║
║  41  43     }                                                                                    ║
║  42  44                                                                                          ║
║✎     45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {║
║      46 +     const order = await this.orders.find(orderId);                                     ║
║      47 +     if (amount.cents > order.captured.cents) {                                         ║
║      48 +       throw new RefundTooLarge(order.id, amount);                                      ║
║      49 +     }                                                                                  ║
║      50 +     const refund = await this.client.refund(order.paymentId, amount);                  ║
║▌     51 +     await this.ledger.record("refund", order.id, amount);                              ║
║      52 +     return refund;                                                                     ║
║      53 +   }                                                                                    ║
║      54 +                                                                                        ║
║  43  55     async void(orderId: string): Promise<void> {                                         ║
║ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                 ║
║  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                         ║
║  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                    ║
║      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                         ║
║  73  85         try {                                                                            ║
║  74  86           return await call();                                                           ║
║  75  87         } catch (error) {                                                                ║
║  76     −         if (!isTransient(error)) throw error;                                          ║
║      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;          ║
║      89 +         await sleep(backoff(attempt));                                                 ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab file   ] [ change   space read   c remark   s send 2   t tree   x explain   d end
```
<!-- /grid:23-review-summary-at-top-small -->

## 24. Revision of 06. The titles and the legend follow the person's language

Screen 06 again, for a French-speaking person. The four titles of the text, the title of the parts touched and every fixed word of its legend are in French, given by the session with the explanation. What stays English is what volee says about the explanation: who wrote it and of which commit, how many links were found, the keys. The title of the flow was already the session's. On the last line, `a` asks again.

`24-explanation-large-change-titles-large.png` (200x60)

<!-- grid:24-explanation-large-change-titles-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ══ Explanation ═══════════════════════════════════════════════════════════════════════════════════════════════ esc back to the diff ══╗
║ AI explanation · an opinion · of 4f1c2ab, this result · the review session, 52 s  │                                                                                                                  ║
║ written in French: what you write to your lead · titles too · code names stay     │  LES PARTIES TOUCHÉES   drawn by volee from git and the package.json files · no model · exact                    ║
║                                                                                   │                                                                                                                  ║
║ CE QUI CHANGE                                                                     │                              ┏━ api ━━━━━━━━━━━━━━━━━━━━━━┓          ┏━ payments ━━━━━━━━━━━━━━━━━┓              ║
║ Un client peut être remboursé depuis la page de commande. La route POST           │  ┌─ web ──────────┐          ┃ 8 fichiers  +311 −66       ┃          ┃ 3 fichiers  +21 −8         ┃              ║
║ /orders/:id/refunds appelle RefundService.create, qui demande à                   │  │ 0 fichiers     │─────────▶┃ + src/refunds/             ┃─────────▶┃ → stripe_client.ts         ┃              ║
║ RefundPolicy.allows si le montant est permis, puis passe par                      │  └────────────────┘          ┃ − legacy_refund.ts         ┃          ┃ ~ package.json             ┃              ║
║ PaymentGateway.refund. Chaque remboursement est écrit dans la table refunds,      │                              ┃ ~ openapi.yaml             ┃          ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛              ║
║ créée par la migration 0042_refunds.sql. L'ancien chemin, legacy_refund.ts, est   │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                        ┊                             ║
║ supprimé.                                                                         │                                            │                                       ┊                             ║
║                                                                                   │                                            │                                       ┊  nouveau lien               ║
║ POURQUOI                                                                          │                                            ▼                                       ┊  payments → db              ║
║ La demande : rembourser sans passer par le support. Le remboursement passe par    │                              ┏━ db ━━━━━━━━━━━━━━━━━━━━━━━┓                        ┊                             ║
║ PaymentGateway plutôt que par un service à part, pour garder un seul endroit qui  │                              ┃ 1 fichier  +31             ┃◀┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┘                             ║
║ parle au prestataire de paiement : c'est la décision que l'agent a déclarée.      │                              ┃ + 0042_refunds.sql         ┃  ajouté dans payments/package.json                   ║
║ client.ts devient stripe_client.ts parce que le nom disait trop peu.              │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                                                      ║
║                                                                                   │                                                                                                                  ║
║ À REGARDER EN PREMIER   ↵ on one: that line in the diff                           │  ━━ touchée   ── non touchée   ─▶ dépend de, déclaré   ┈▶ lien ajouté par ce changement                          ║
║ ▸ 1 packages/payments/src/gateway.ts:47                                           │  + − ~ → ajouté, retiré, modifié, renommé   web est liée à ce qui est touché, donc montrée                       ║
║     Le contrôle compare au montant capturé, pas à ce qui reste après d'autres     │                                                                                                                  ║
║     remboursements : deux remboursements entiers passeraient.                     │                                                                                                                  ║
║   2 packages/db/migrations/0042_refunds.sql:3                                     │  LE PARCOURS D'UN REMBOURSEMENT   AI drawing · an opinion                                                        ║
║     Nouvelle table : la clé étrangère vers orders et l'index sur order_id sont à  │  7 of 8 links found in the code at 4f1c2ab · 1 not found, drawn dotted                                           ║
║     vérifier avant tout.                                                          │  the names are those of the code · the words are the session's, in your language                                 ║
║   3 packages/api/src/refunds/policy.ts:12                                         │                                                                                                                  ║
║     La règle des 30 jours est écrite en dur, alors que la demande parlait d'un    │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║     réglage.                                                                      │  │ page de commande   │── envoie ──────────▶│ POST /orders/:id/refunds   │  ✓ routes.ts:88                       ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║ CE QUI N'Y EST PAS                                                                │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║ Les cartes cadeaux ne sont pas couvertes, l'agent le dit lui-même.                │  │ routes             │── appelle ─────────▶│ RefundService.create       │  ✓ refunds/service.ts:24              ║
║ notifyCustomer est cité dans le rapport mais n'existe pas dans le code.           │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ RefundService      │── demande à ───────▶│ RefundPolicy.allows        │  ✓ refunds/policy.ts:12               ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ RefundService      │── rembourse par ───▶│ PaymentGateway.refund      │  ✓ payments/src/gateway.ts:45         ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ PaymentGateway     │── appelle ─────────▶│ StripeClient.refund        │  ✓ payments/src/stripe_client.ts:61   ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ PaymentGateway     │── enregistre ──────▶│ ledger.record              │  ✓ payments/src/gateway.ts:51         ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ ledger             │── écrit dans ──────▶│ table refunds              │  ✓ migrations/0042_refunds.sql:3      ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ RefundService      │┈┈ prévient ┈┈┈┈┈┈┈┈▶│ notifyCustomer             │  ✗ introuvable refunds/service.ts:71  ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │  volee opened each file at 4f1c2ab and looked for the name on that line. A drawing whose links all exist         ║
║                                                                                   │  can still leave out the one that matters: it is an opinion, and it gates nothing.                               ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║ j k a place   ↵ go to it   l the diagrams   a ask again                           │  h the text   j k a part, a step   ↵ go to that line   y copy as Mermaid text                                    ║
║                                                                                   │                                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again   esc back to the diff
```
<!-- /grid:24-explanation-large-change-titles-large -->

`24-explanation-large-change-titles-small.png` (100x30)

<!-- grid:24-explanation-large-change-titles-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page ══ Explanation ════════════════════ esc back to the diff ══╗
║ AI explanation · an opinion · of 4f1c2ab, this result · the review session, 52 s                 ║
║ written in French: what you write to your lead · titles too · code names stay                    ║
║                                                                                                  ║
║ CE QUI CHANGE                                                                                    ║
║ Un client peut être remboursé depuis la page de commande. La route POST /orders/:id/refunds      ║
║ appelle RefundService.create, qui demande à RefundPolicy.allows si le montant est permis, puis   ║
║ passe par PaymentGateway.refund. Chaque remboursement est écrit dans la table refunds, créée par ║
║ la migration 0042_refunds.sql. L'ancien chemin, legacy_refund.ts, est supprimé.                  ║
║                                                                                                  ║
║ POURQUOI                                                                                         ║
║ La demande : rembourser sans passer par le support. Le remboursement passe par PaymentGateway    ║
║ plutôt que par un service à part, pour garder un seul endroit qui parle au prestataire de        ║
║ paiement : c'est la décision que l'agent a déclarée. client.ts devient stripe_client.ts parce    ║
║ que le nom disait trop peu.                                                                      ║
║                                                                                                  ║
║ À REGARDER EN PREMIER   ↵ on one: that line in the diff                                          ║
║ ▸ 1 packages/payments/src/gateway.ts:47                                                          ║
║     Le contrôle compare au montant capturé, pas à ce qui reste après d'autres remboursements :   ║
║     deux remboursements entiers passeraient.                                                     ║
║   2 packages/db/migrations/0042_refunds.sql:3                                                    ║
║     Nouvelle table : la clé étrangère vers orders et l'index sur order_id sont à vérifier avant  ║
║     tout.                                                                                        ║
║   3 packages/api/src/refunds/policy.ts:12                                                        ║
║     La règle des 30 jours est écrite en dur, alors que la demande parlait d'un réglage.          ║
║                                                                                                  ║
║  text 1 of 3 · l the parts touched · l again the flow, 7 of 8 links found                        ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again
```
<!-- /grid:24-explanation-large-change-titles-small -->

## 25. Revision of 07. The same, for a small change

Screen 07 again. One part is touched, so nothing is drawn, and the session drew no flow: the two titles say it in the person's language, and the status beside them stays English.

`25-explanation-small-change-titles-large.png` (200x60)

<!-- grid:25-explanation-small-change-titles-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Round the cart total once · cart-totals · +48 −9 ══ Explanation ══════════════════════════════════════════════════════════════════════════════════════════════════ esc back to the diff ══╗
║ AI explanation · an opinion · of 4f1c2ab, this result · the review session, 52 s  │                                                                                                                  ║
║ written in French: what you write to your lead · titles too · code names stay     │  LES PARTIES TOUCHÉES   drawn by volee from git and the package.json files · no model · exact                    ║
║                                                                                   │                                                                                                                  ║
║ CE QUI CHANGE                                                                     │  web   3 fichiers  +48 −9      one part: the tree says as much, and nothing is drawn                             ║
║ Le total du panier est arrondi une seule fois, à la fin, dans cartTotal. Avant,   │                                                                                                                  ║
║ chaque ligne était arrondie puis additionnée, ce qui donnait un centime d'écart   │                                                                                                                  ║
║ sur quelques paniers. formatMoney ne change pas.                                  │  PAS DE PARCOURS   the session drew none                                                                         ║
║                                                                                   │                                                                                                                  ║
║ POURQUOI                                                                          │  a diagram is drawn only when the change needs one                                                               ║
║ La demande : le total affiché ne correspondait pas toujours au montant payé.      │                                                                                                                  ║
║ Arrondir à la fin est la règle du service de paiement, donc les deux chiffres     │                                                                                                                  ║
║ sont désormais calculés de la même façon.                                         │                                                                                                                  ║
║                                                                                   │  3 files · +48 −9 · 1 commit · ✓ tested on this result                                                           ║
║ À REGARDER EN PREMIER   ↵ on one: that line in the diff                           │                                                                                                                  ║
║ ▸ 1 packages/web/src/cart/totals.ts:18                                            │                                                                                                                  ║
║     Le seul endroit où le calcul change : roundCents est appelé après             │                                                                                                                  ║
║     l'addition, plus dans la boucle.                                              │                                                                                                                  ║
║   2 packages/web/tests/cart/totals.test.ts:40                                     │                                                                                                                  ║
║     Le nouveau test couvre trois lignes à 0,335 : c'est le cas qui échouait.      │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║ CE QUI N'Y EST PAS                                                                │                                                                                                                  ║
║ Les remises en pourcentage ne sont pas touchées ; elles arrondissent encore par   │                                                                                                                  ║
║ ligne.                                                                            │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║ j k a place   ↵ go to it   l the diagrams   a ask again                           │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again   esc back to the diff
```
<!-- /grid:25-explanation-small-change-titles-large -->

`25-explanation-small-change-titles-small.png` (100x30)

<!-- grid:25-explanation-small-change-titles-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Round the cart total once ══ Explanation ═════════════════════ esc back to the diff ══╗
║ AI explanation · an opinion · of 4f1c2ab, this result · the review session, 52 s                 ║
║ written in French: what you write to your lead · titles too · code names stay                    ║
║                                                                                                  ║
║ CE QUI CHANGE                                                                                    ║
║ Le total du panier est arrondi une seule fois, à la fin, dans cartTotal. Avant, chaque ligne     ║
║ était arrondie puis additionnée, ce qui donnait un centime d'écart sur quelques paniers.         ║
║ formatMoney ne change pas.                                                                       ║
║                                                                                                  ║
║ POURQUOI                                                                                         ║
║ La demande : le total affiché ne correspondait pas toujours au montant payé. Arrondir à la fin   ║
║ est la règle du service de paiement, donc les deux chiffres sont désormais calculés de la même   ║
║ façon.                                                                                           ║
║                                                                                                  ║
║ À REGARDER EN PREMIER   ↵ on one: that line in the diff                                          ║
║ ▸ 1 packages/web/src/cart/totals.ts:18                                                           ║
║     Le seul endroit où le calcul change : roundCents est appelé après l'addition, plus dans la   ║
║     boucle.                                                                                      ║
║   2 packages/web/tests/cart/totals.test.ts:40                                                    ║
║     Le nouveau test couvre trois lignes à 0,335 : c'est le cas qui échouait.                     ║
║                                                                                                  ║
║ CE QUI N'Y EST PAS                                                                               ║
║ Les remises en pourcentage ne sont pas touchées ; elles arrondissent encore par ligne.           ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║  text 1 of 1 · no diagram: one part touched                                                      ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again
```
<!-- /grid:25-explanation-small-change-titles-small -->

## 26. Revision of 21. Asked and done in the person's language, and the letters of both windows

Screen 21 again, for a French-speaking person. ASKED quotes the person's own words as they wrote them, and says so. DONE is what the agent said in its last report, summed up in French. TO KNOW is volee's own and stays English. The last line has the letters of the table above: `z` later, `x` seen, `i` write, `v` the request, `a` the explanation. At 100 columns the line shows what fits, and `?` shows the rest.

`26-to-review-person-language-large.png` (200x60)

<!-- grid:26-to-review-person-language-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
 ◇ behind this window: the tree, as it was





              ╔═ To review ══ M Messages ═ J Journal ═ W Worktrees ═ H History ══════════════════════════════════════════════════════════════════════════════════════════════ esc close ═╗
              ║   3 to review · finished work holds nobody up                                                                                                             M Messages 1   ║
              ║  ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────  ║
              ║  FINISHED · 3 · nobody waits for an answer                 │                                                                                                             ║
              ║                                                            │  Rembourser depuis la page de commande   refunds-api · worker of refunds · shop-api · ✓ has finished · 6 m  ║
              ║ ▌  ^>   Rembourser depuis la page de commande       6 min  │                                                                                                             ║
              ║ ▌  RA   refunds-api · +363 −74 · ✓ tested on this result   │  ASKED     you, 2 h ago · your words, as you wrote them                                                     ║
              ║                                                            │    « Permettre de rembourser un client depuis la page de commande, en gardant le motif. »                   ║
              ║    <^   Arrondir le total du panier une seule fois 41 min  │    the first sentence of 14 lines · v the whole request, as it was written                                  ║
              ║    CT   cart-totals · +57 −12 · ≠ changed since the test   │                                                                                                             ║
              ║         ↺ back: the branch moved after your approval       │  DONE      what refunds-api said in its last report, in short · its word, not a proof                       ║
              ║                                                            │    La route POST /orders/:id/refunds, RefundPolicy, PaymentGateway.refund et la migration                   ║
              ║    ^>   Préparer le dépôt shop pour les agents        2 h  │    0042_refunds.sql sont écrites. L'ancien chemin legacy_refund.ts est supprimé.                            ║
              ║    SS   setup-shop · +120 −0 · ○ never tested              │    Il dit : « tous les tests passent ». Laissé de côté, selon lui : les cartes cadeaux.                     ║
              ║                                                            │                                                                                                             ║
              ║                                                            │  TO KNOW   what volee checked itself                                                                        ║
              ║                                                            │    check         ✓ tested on this result   bun test · 212 passed · 6 min ago · at 4f1c2ab                   ║
              ║                                                            │    size          +363 −74 · 12 files · 5 commits · 3 parts · risk medium: touches payments, a migration     ║
              ║                                                            │    your reading  3 of 12 files read · 2 remarks are drafts                                                  ║
              ║                                                            │    start with    the tests: create_refund.test.ts, then gateway.ts (reading order)                          ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │  One place to read: ↵ opens the review window, as d does. The review is ended there, with d.                ║
              ║                                                            │                                                                                                             ║
              ╚═ ↵ read the change ═ m merge ═ f ask for a fix ═ z later ═ x seen ═ i write ═ o its conversation ═ v the request ═ a the explanation ═ ↑↓ next work ═════════════════════╝












 TO REVIEW    esc back to the tree   M Messages 1   J Journal   W Worktrees   H History   ? keys
```
<!-- /grid:26-to-review-person-language-large -->

`26-to-review-person-language-small.png` (100x30)

<!-- grid:26-to-review-person-language-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ To review ══ M Messages ═ J Journal ═ W Worktrees ═ H History ══════════════════════ esc close ═╗
║   3 to review · finished work holds nobody up                                     M Messages 1   ║
║  ──────────────────────────────────────────────────────────────────────────────────────────────  ║
║   1 of 3   ✓ Rembourser depuis la p   · Arrondir le total du p   · Préparer le dépôt    ↓ next   ║
║                                                                                                  ║
║   Rembourser depuis la page de commande   refunds-api · shop-api · ✓ has finished · 6 min        ║
║                                                                                                  ║
║   ASKED     you, 2 h ago · your words, as you wrote them                                         ║
║     « Permettre de rembourser un client depuis la page de commande, en gardant le motif. »       ║
║     the first sentence of 14 lines · v the whole request, as it was written                      ║
║                                                                                                  ║
║   DONE      what refunds-api said in its last report, in short · its word, not a proof           ║
║     La route POST /orders/:id/refunds, RefundPolicy, PaymentGateway.refund et la migration       ║
║     0042_refunds.sql sont écrites. L'ancien chemin legacy_refund.ts est supprimé.                ║
║     Il dit : « tous les tests passent ». Laissé de côté, selon lui : les cartes cadeaux.         ║
║                                                                                                  ║
║   TO KNOW   what volee checked itself                                                            ║
║     check         ✓ tested on this result                                                        ║
║                   bun test · 212 passed · 6 min ago · at 4f1c2ab                                 ║
║     size          +363 −74 · 12 files · 5 commits · 3 parts · risk medium                        ║
║     your reading  3 of 12 files read · 2 remarks are drafts                                      ║
║     start with    the tests: create_refund.test.ts, then gateway.ts (reading order)              ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
╚═ ↵ read the change ═ m merge ═ f ask for a fix ═ z later ═ x seen ═ v the request ═══════════════╝
 TO REVIEW    M Messages 1   J Journal   W Worktrees   ? keys
```
<!-- /grid:26-to-review-person-language-small -->

## 27. Revision of 21. A request a coordinator wrote in English, summed up

The other case of the rule. A coordinator wrote the request, in English: it is not quoted, it is summed up in the person's language, and the screen says who wrote it, in what language, and that `v` shows it as it was written. This work is also the one that came back after an approval (screen 20).

`27-to-review-asked-by-a-coordinator-large.png` (200x60)

<!-- grid:27-to-review-asked-by-a-coordinator-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
 ◇ behind this window: the tree, as it was





              ╔═ To review ══ M Messages ═ J Journal ═ W Worktrees ═ H History ══════════════════════════════════════════════════════════════════════════════════════════════ esc close ═╗
              ║   3 to review · finished work holds nobody up                                                                                                             M Messages 1   ║
              ║  ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────  ║
              ║  FINISHED · 3 · nobody waits for an answer                 │                                                                                                             ║
              ║                                                            │  Arrondir le total du panier une seule fois   cart-totals · on its own · shop-web · ✓ has finished · 41 mi  ║
              ║    ^>   Rembourser depuis la page de commande       6 min  │  ↺ back: the branch moved after your approval                                                               ║
              ║    RA   refunds-api · +363 −74 · ✓ tested on this result   │                                                                                                             ║
              ║                                                            │  ASKED     shop-lead, yesterday · written in English, summed up in French                                   ║
              ║ ▌  <^   Arrondir le total du panier une seule fois 41 min  │    Corriger le total du panier, parfois faux d'un centime par rapport au montant payé.                      ║
              ║ ▌  CT   cart-totals · +57 −12 · ≠ changed since the test   │    in short, from 9 lines · v the whole request, as it was written                                          ║
              ║ ▌       ↺ back: the branch moved after your approval       │                                                                                                             ║
              ║                                                            │  DONE      what cart-totals said in its last report, in short · its word, not a proof                       ║
              ║    ^>   Préparer le dépôt shop pour les agents        2 h  │    cartTotal arrondit une seule fois, à la fin ; un test couvre trois lignes à 0,335.                       ║
              ║    SS   setup-shop · +120 −0 · ○ never tested              │    Après votre approbation, il a ajouté : les remises en pourcentage arrondies de même.                     ║
              ║                                                            │    Il dit : « les tests passent ». volee ne les a pas vus tourner sur ce résultat.                          ║
              ║                                                            │                                                                                                             ║
              ║                                                            │  TO KNOW   what volee checked itself                                                                        ║
              ║                                                            │    check         ≠ changed since the test   bun test passed at 4f1c2ab · 2 files changed after it           ║
              ║                                                            │    size          +57 −12 · 3 files · 2 commits · 1 part · risk low                                          ║
              ║                                                            │    your reading  approved at 4f1c2ab 3 h ago · now at 8c3d9e1: 1 commit, 2 files, +9 −3                     ║
              ║                                                            │    start with    what changed since: totals.ts, totals.test.ts                                              ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │                                                                                                             ║
              ║                                                            │  One place to read: ↵ opens the review window, as d does. The review is ended there, with d.                ║
              ║                                                            │                                                                                                             ║
              ╚═ ↵ read the change ═ m merge ═ f ask for a fix ═ z later ═ x seen ═ i write ═ o its conversation ═ v the request ═ a the explanation ═ ↑↓ next work ═════════════════════╝












 TO REVIEW    esc back to the tree   M Messages 1   J Journal   W Worktrees   H History   ? keys
```
<!-- /grid:27-to-review-asked-by-a-coordinator-large -->

`27-to-review-asked-by-a-coordinator-small.png` (100x30)

<!-- grid:27-to-review-asked-by-a-coordinator-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ To review ══ M Messages ═ J Journal ═ W Worktrees ═ H History ══════════════════════ esc close ═╗
║   3 to review · finished work holds nobody up                                     M Messages 1   ║
║  ──────────────────────────────────────────────────────────────────────────────────────────────  ║
║   2 of 3   · Rembourser depuis la p   ✓ Arrondir le total du p   · Préparer le dépôt    ↓ next   ║
║                                                                                                  ║
║   Arrondir le total du panier une seule fois   cart-totals · shop-web · ✓ has finished · 41 mi   ║
║   ↺ back: the branch moved after your approval                                                   ║
║                                                                                                  ║
║   ASKED     shop-lead, yesterday · written in English, summed up in French                       ║
║     Corriger le total du panier, parfois faux d'un centime par rapport au montant payé.          ║
║     in short, from 9 lines · v the whole request, as it was written                              ║
║                                                                                                  ║
║   DONE      what cart-totals said in its last report, in short · its word, not a proof           ║
║     cartTotal arrondit une seule fois, à la fin ; un test couvre trois lignes à 0,335.           ║
║     Après votre approbation, il a ajouté : les remises en pourcentage arrondies de même.         ║
║     Il dit : « les tests passent ». volee ne les a pas vus tourner sur ce résultat.              ║
║                                                                                                  ║
║   TO KNOW   what volee checked itself                                                            ║
║     check         ≠ changed since the test                                                       ║
║                   bun test passed at 4f1c2ab · 2 files changed after it                          ║
║     size          +57 −12 · 3 files · 2 commits · 1 part · risk low                              ║
║     your reading  approved at 4f1c2ab 3 h ago · now at 8c3d9e1: 1 commit, 2 files, +9 −3         ║
║     start with    what changed since: totals.ts, totals.test.ts                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
║                                                                                                  ║
╚═ ↵ read the change ═ m merge ═ f ask for a fix ═ z later ═ x seen ═ v the request ═══════════════╝
 TO REVIEW    M Messages 1   J Journal   W Worktrees   ? keys
```
<!-- /grid:27-to-review-asked-by-a-coordinator-small -->

## 28. Revision of 23. The same summary and the same letters at the top of the review window

Screen 23 again: the same two summaries in the person's language at the top of the review window, `v` for the whole request and `a` for the explanation, as in To review.

`28-review-summary-person-language-large.png` (200x60)

<!-- grid:28-review-summary-person-language-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Rembourser depuis la page de commande · refunds-api · mission refunds · shop-api · mission/refunds → main · +363 −74 ════════════════════════════════════════════════════════ esc close ══╗
║ ASKED    « Permettre de rembourser un client depuis la page de commande, en gardant le motif. »   you, 2 h ago · your words                                                   v the whole request    ║
║ DONE     refunds-api says, in short: route, règle et passerelle écrites, migration 0042 ajoutée, ancien chemin de remboursement supprimé. Laissé de côté : les cartes cadeaux.                       ║
║ TO KNOW  volee checked: ✓ tested on this result  bun test · 212 passed · at 4f1c2ab   ·   12 files · +363 −74 · 5 commits · 3 parts   ·   start with the tests, then gateway.ts                      ║
║ 3 of 12 files read ▰▰▰▱▱▱▱▱▱▱▱▱ · 2 folded  ·  2 remarks to send                                                                                          a the explanation   d end the review       ║
║────────────────────────────────────────────┬─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────║
║ FILES  in reading order · T plain tree     │ M packages/payments/src/gateway.ts   +16 −4                                                                               file 10 of 12 · change 2 of 5 ║
║                                            │                                                                                                                                                         ║
║ TESTS · 2                                  │ @@ -38,6 +38,19 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/api/tests/orders/              │  38  38     async capture(orderId: string, amount: Money): Promise<Capture> {                                                                           ║
║    ✓ M order_page.test.ts           +12 −2 │  39  39       const order = await this.orders.find(orderId);                                                                                            ║
║  ▾ packages/api/tests/refunds/             │  40     −     return this.client.capture(order.paymentId, amount);                                                                                      ║
║    ✓ A create_refund.test.ts           +84 │      40 +     const capture = await this.client.capture(order.paymentId, amount);                                                                       ║
║                                            │      41 +     await this.ledger.record("capture", order.id, amount);                                                                                    ║
║ INTERFACES AND DATA · 2                    │      42 +     return capture;                                                                                                                           ║
║  ▾ packages/api/                           │  41  43     }                                                                                                                                           ║
║    ○ M openapi.yaml                    +46 │  42  44                                                                                                                                                 ║
║  ▾ packages/db/migrations/                 │✎     45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {                                                       ║
║    ✓ A 0042_refunds.sql                +31 │      46 +     const order = await this.orders.find(orderId);                                                                                            ║
║                                            │      47 +     if (amount.cents > order.captured.cents) {                                                                                                ║
║ CODE · 7                                   │      48 +       throw new RefundTooLarge(order.id, amount);                                                                                             ║
║  ▾ packages/api/src/orders/                │      49 +     }                                                                                                                                         ║
║    ○ D legacy_refund.ts                −57 │      50 +     const refund = await this.client.refund(order.paymentId, amount);                                                                         ║
║    ○ M order.ts                     +18 −6 │▌     51 +     await this.ledger.record("refund", order.id, amount);                                                                                     ║
║  ▾ packages/api/src/refunds/               │      52 +     return refund;                                                                                                                            ║
║    ○ A policy.ts                       +41 │      53 +   }                                                                                                                                           ║
║    ○ A service.ts                      +96 │      54 +                                                                                                                                               ║
║  ▾ packages/api/src/                       │  43  55     async void(orderId: string): Promise<void> {                                                                                                ║
║    ○ M routes.ts                    +14 −1 │ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                                                                        ║
║  ▾ packages/payments/src/                  │  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                                                                                ║
║▌   ○ M gateway.ts                 ✎ +16 −4 │  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                                                                           ║
║    ○ R client.ts → stripe_client.ts  +3 −3 │      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                                                                                ║
║                                            │  73  85         try {                                                                                                                                   ║
║ CONFIGURATION · 1                          │  74  86           return await call();                                                                                                                  ║
║  ▾ packages/payments/                      │  75  87         } catch (error) {                                                                                                                       ║
║    ○ M package.json                  +2 −1 │  76     −         if (!isTransient(error)) throw error;                                                                                                 ║
║                                            │      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;                                                                 ║
║ FOLDED · 2 · lock, generated               │      89 +         await sleep(backoff(attempt));                                                                                                        ║
║    ▸ M bun.lock                    +38 −12 │  77  90         }                                                                                                                                       ║
║    ▸ M packages/api/src/generate… +212 −40 │  78  91       }                                                                                                                                         ║
║                                            │  79     −     throw new Error("unreachable");                                                                                                           ║
║                                            │  80  92     }                                                                                                                                           ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
║                                            │                                                                                                                                                         ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab next file   ] [ next, previous change   space read   c remark   s send 2 remarks   t tree   u side by side   a explain   d end the review   ? keys   esc close
```
<!-- /grid:28-review-summary-person-language-large -->

`28-review-summary-person-language-small.png` (100x30)

<!-- grid:28-review-summary-person-language-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Rembourser depuis la page de commande · refunds-api · +363 −74 ══════════ esc close ══╗
║ ✓ tested on this result · 12 files · refunds-api : route, règle, passerelle…          v the work ║
║ 3 of 12 read ▰▰▰▱▱▱▱▱▱▱▱▱ · 2 folded  ·  ✎ 2                   a explain  d end  t tree          ║
║ ‹ routes.ts   M gateway.ts +16 −4   stripe_client.ts ›                      file 10/12 · chg 2/5 ║
║  41  43     }                                                                                    ║
║  42  44                                                                                          ║
║✎     45 +   async refund(orderId: string, amount: Money, reason: RefundReason): Promise<Refund> {║
║      46 +     const order = await this.orders.find(orderId);                                     ║
║      47 +     if (amount.cents > order.captured.cents) {                                         ║
║      48 +       throw new RefundTooLarge(order.id, amount);                                      ║
║      49 +     }                                                                                  ║
║      50 +     const refund = await this.client.refund(order.paymentId, amount);                  ║
║▌     51 +     await this.ledger.record("refund", order.id, amount);                              ║
║      52 +     return refund;                                                                     ║
║      53 +   }                                                                                    ║
║      54 +                                                                                        ║
║  43  55     async void(orderId: string): Promise<void> {                                         ║
║ @@ -71,9 +83,10 @@ export class PaymentGateway {                                                 ║
║  71  83     private async retry<T>(call: () => Promise<T>): Promise<T> {                         ║
║  72     −     for (let attempt = 0; attempt < 3; attempt++) {                                    ║
║      84 +     for (let attempt = 0; attempt < this.retries; attempt++) {                         ║
║  73  85         try {                                                                            ║
║  74  86           return await call();                                                           ║
║  75  87         } catch (error) {                                                                ║
║  76     −         if (!isTransient(error)) throw error;                                          ║
║      88 +         if (!isTransient(error) || attempt === this.retries - 1) throw error;          ║
║      89 +         await sleep(backoff(attempt));                                                 ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 REVIEW    tab file   ] [ change   space read   c remark   s send 2   t tree   a explain   d end
```
<!-- /grid:28-review-summary-person-language-small -->

## 29. The guided start asks the language of the AI first

New: the first step of the guided start asks in which language the person wants to speak with the AI. One free text field, filled with a guess that the line under it explains, so `↵` is enough. The two lists say what that language covers and what it does not: volee's screens stay English, and what goes into a repository follows the repository's rules. Drawn again under the same number after it was approved, for two corrections: `esc` keeps the guess, which the Settings then show as a guess (screen 31), and English is only for an install with no guess at all; and the line about a repository is wrapped instead of cut.

`29-guided-start-language-large.png` (200x60)

<!-- grid:29-guided-start-language-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
 setup · nothing has been written
                                             ┏━ the language of the AI · asked first ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
                                             ┃                                                                                                            ┃
                                             ┃  In which language do you want to speak with the AI?                                                       ┃
                                             ┃                                                                                                            ┃
                                             ┃  ▸ français▏                                   write it as you like: English, Deutsch, pt-BR               ┃
                                             ┃    a guess: the language setting of Claude Code says “français” · nothing was sent anywhere                ┃
                                             ┃                                                                                                            ┃
                                             ┃  It is the language of what the AI writes to you:                                                          ┃
                                             ┃    ✓ what your lead and your agents answer, ask and report to you                                          ┃
                                             ┃    ✓ the explanations of a change and the words in their diagrams                                          ┃
                                             ┃    ✓ the summaries of what was asked and of what was done                                                  ┃
                                             ┃                                                                                                            ┃
                                             ┃  It is not:                                                                                                ┃
                                             ┃    · the language of volee: its screens stay in English                                                    ┃
                                             ┃    · the language of what goes into a repository: code, commits and documents follow the rules of each     ┃
                                             ┃      repository                                                                                            ┃
                                             ┃    · a translation of the code: its names are never translated                                             ┃
                                             ┃                                                                                                            ┃
                                             ┃  Everything the AI writes to you is in that language until you change it, in the settings (,). If you      ┃
                                             ┃  skip, the guess is kept and shown there as a guess, not as your choice. With no guess at all, volee       ┃
                                             ┃  writes in English, and says so.                                                                           ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃                                                                                                            ┃
                                             ┃  ↵ keep “français”   type another language   ⌫ erase   esc skip: stays a guess                             ┃
                                             ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
 SETUP    1 of 7 · the language of the AI                                                                                                                                         ↵ keep   esc skip
```
<!-- /grid:29-guided-start-language-large -->

`29-guided-start-language-small.png` (100x30)

<!-- grid:29-guided-start-language-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
 setup · nothing has been written
  ┏━ the language of the AI · asked first ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
  ┃                                                                                              ┃
  ┃  In which language do you want to speak with the AI?                                         ┃
  ┃                                                                                              ┃
  ┃  ▸ français▏                                   as you like: Deutsch, pt-BR                   ┃
  ┃    a guess: the language setting of Claude Code says “français”                              ┃
  ┃                                                                                              ┃
  ┃  It is the language of what the AI writes to you:                                            ┃
  ┃    ✓ what your lead and your agents answer, ask and report to you                            ┃
  ┃    ✓ the explanations of a change and the words in their diagrams                            ┃
  ┃    ✓ the summaries of what was asked and of what was done                                    ┃
  ┃                                                                                              ┃
  ┃  It is not:                                                                                  ┃
  ┃    · the language of volee: its screens stay in English                                      ┃
  ┃    · the language of what goes into a repository: code, commits and documents follow the     ┃
  ┃      rules of each repository                                                                ┃
  ┃    · a translation of the code: its names are never translated                               ┃
  ┃                                                                                              ┃
  ┃  Everything the AI writes to you is in that language until you change it, in the settings    ┃
  ┃  (,). If you skip, the guess is kept and shown there as a guess, not as your choice. With    ┃
  ┃  no guess at all, volee writes in English, and says so.                                      ┃
  ┃                                                                                              ┃
  ┃                                                                                              ┃
  ┃                                                                                              ┃
  ┃                                                                                              ┃
  ┃  ↵ keep “français”   type another language   ⌫ erase   esc skip: stays a guess               ┃
  ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
 SETUP    1 of 7 · the language of the AI                                     ↵ keep   esc skip
```
<!-- /grid:29-guided-start-language-small -->

## 30. Revision of 11. Settings: the language of the AI, chosen

New: one setting, "language of the AI", with the value as the person typed it. The right side says what happens to what exists already (an agent at work keeps the language of its launch; an explanation already written stays and says its language), and, in yellow, that the person's own Claude Code instructions can win in a session.

`30-settings-language-chosen-large.png` (200x60)

<!-- grid:30-settings-language-chosen-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
 ◇ behind this window: the tree, as it was






                                 ╔═ settings of volee ════════════════════════════════════════════════════════════════════════════════════════════════════════════════╗
                                 ║                                                                    │                                                               ║
                                 ║  WHO DECIDES ────────────────────────────────────────────────────  │ language of the AI                                            ║
                                 ║    the lead answers for me     off                        default  │                                                               ║
                                 ║    automatic review            off                        default  │ What your lead and your agents write to you, the              ║
                                 ║    explanation of a change     only on a key              default  │ explanations of a change, their diagrams and the summaries    ║
                                 ║  ▸ language of the AI        ‹ français ›           chosen by you  │ are in this language. volee's own screens stay in English.    ║
                                 ║    reports                     wake                       default  │ What goes into a repository follows its own rules, and names  ║
                                 ║                                                                    │ of the code are never translated.                             ║
                                 ║  TELLING YOU ────────────────────────────────────────────────────  │                                                               ║
                                 ║    sounds                      on                         default  │ français   chosen by you, as you typed it · 2027-01-01        ║
                                 ║      volume                    70%   ▮▮▮▮▮▮▮▯▯▯           default  │                                                               ║
                                 ║      a question                Glass                      default  │ One setting, changed here (↵, then type). It applies to what  ║
                                 ║      a permission              none                       default  │ is written afterwards:                                        ║
                                 ║      an opinion                none                       default  │ · an agent already at work keeps the language it was          ║
                                 ║      work to review            none                       default  │   launched with                                               ║
                                 ║    system notification         when unseen                default  │ · an explanation already written stays as it is, and          ║
                                 ║    remind me after             30 min                     default  │   says its language                                           ║
                                 ║    quiet hours                 none                       default  │                                                               ║
                                 ║                                                                    │ Your own Claude Code instructions can win in a session: if    ║
                                 ║  HOW IT LOOKS ───────────────────────────────────────────────────  │ they ask for another language, the text comes back in it,     ║
                                 ║    theme                       auto                       default  │ and volee says so on the text.                                ║
                                 ║    animations                  on                         default  │                                                               ║
                                 ║    birds at rest               after 5 min                default  │                                                               ║
                                 ║    plumage                     swallow                    default  │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║  ↑↓ line   ↵ type the language   r back to the guess   esc close   │                                                               ║
                                 ╚════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝















 SETTINGS    esc close
```
<!-- /grid:30-settings-language-chosen-large -->

`30-settings-language-chosen-small.png` (100x30)

<!-- grid:30-settings-language-chosen-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
 ╔═ settings of volee ════════════════════════════════════════════════════════════════════════════╗
 ║                                                                                                ║
 ║  WHO DECIDES ────────────────────────────────────────────────────────────────────────────────  ║
 ║    the lead answers for me     off                                                    default  ║
 ║    automatic review            off                                                    default  ║
 ║    explanation of a change     only on a key                                          default  ║
 ║  ▸ language of the AI        ‹ français ›                                       chosen by you  ║
 ║    reports                     wake                                                   default  ║
 ║  TELLING YOU ────────────────────────────────────────────────────────────────────────────────  ║
 ║    sounds                      on                                                     default  ║
 ║      volume                    70%   ▮▮▮▮▮▮▮▯▯▯                                       default  ║
 ║───────────────────────────────────────────────────────────────────────────────────── ▾ 12 more ║
 ║  language of the AI                                                                            ║
 ║  What your lead and your agents write to you, the explanations of a change, their diagrams     ║
 ║  and the summaries are in this language. volee's own screens stay in English. What goes into   ║
 ║  a repository follows its own rules, and names of the code are never translated.               ║
 ║  français   chosen by you, as you typed it · 2027-01-01                                        ║
 ║  One setting, changed here (↵, then type). It applies to what                                  ║
 ║  is written afterwards:                                                                        ║
 ║  · an agent at work keeps the language of its launch                                           ║
 ║  · an explanation already written stays, and says its language                                 ║
 ║  Your own Claude Code instructions can win in a session: if they ask for another language,     ║
 ║  the text comes back in it, and volee says so on the text.                                     ║
 ║                                                                                                ║
 ║                                                                                                ║
 ║                                                                                                ║
 ║  ↑↓ line   ↵ type the language   r back to the guess   esc close                               ║
 ╚════════════════════════════════════════════════════════════════════════════════════════════════╝
 SETTINGS    esc close
```
<!-- /grid:30-settings-language-chosen-small -->

## 31. Revision of 12. Settings: the language of the AI, guessed on an install that exists

New: on an install that never answered, the value is a guess, shown in yellow as a guess, with the three places it can come from and the one that answered. volee does not open the setup again; `↵` chooses, and a choice always wins.

`31-settings-language-guessed-large.png` (200x60)

<!-- grid:31-settings-language-guessed-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
 ◇ behind this window: the tree, as it was






                                 ╔═ settings of volee ════════════════════════════════════════════════════════════════════════════════════════════════════════════════╗
                                 ║                                                                    │                                                               ║
                                 ║  WHO DECIDES ────────────────────────────────────────────────────  │ language of the AI                                            ║
                                 ║    the lead answers for me     off                        default  │                                                               ║
                                 ║    automatic review            off                        default  │ What your lead and your agents write to you, the              ║
                                 ║    explanation of a change     only on a key              default  │ explanations of a change, their diagrams and the summaries    ║
                                 ║  ▸ language of the AI        ‹ français ›   a guess · ↵ to choose  │ are in this language. volee's own screens stay in English.    ║
                                 ║    reports                     wake                       default  │ What goes into a repository follows its own rules, and names  ║
                                 ║                                                                    │ of the code are never translated.                             ║
                                 ║  TELLING YOU ────────────────────────────────────────────────────  │                                                               ║
                                 ║    sounds                      on                         default  │ français   a guess: you never chose                           ║
                                 ║      volume                    70%   ▮▮▮▮▮▮▮▯▯▯           default  │                                                               ║
                                 ║      a question                Glass                      default  │ Where the guess comes from, the first that answers:           ║
                                 ║      a permission              none                       default  │ ▸ 1 what you type to your lead   French, 14 messages          ║
                                 ║      an opinion                none                       default  │   2 the language setting of Claude Code   not read            ║
                                 ║      work to review            none                       default  │   3 English                                                   ║
                                 ║    system notification         when unseen                default  │                                                               ║
                                 ║    remind me after             30 min                     default  │ This install was set up before the question existed, and      ║
                                 ║    quiet hours                 none                       default  │ volee does not open the setup again. ↵ chooses: your choice   ║
                                 ║                                                                    │ always wins over a guess. Said once, where volee first        ║
                                 ║  HOW IT LOOKS ───────────────────────────────────────────────────  │ writes for you.                                               ║
                                 ║    theme                       auto                       default  │                                                               ║
                                 ║    animations                  on                         default  │                                                               ║
                                 ║    birds at rest               after 5 min                default  │                                                               ║
                                 ║    plumage                     swallow                    default  │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║                                                                    │                                                               ║
                                 ║  ↑↓ line   ↵ type the language   r back to the guess   esc close   │                                                               ║
                                 ╚════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝















 SETTINGS    esc close
```
<!-- /grid:31-settings-language-guessed-large -->

`31-settings-language-guessed-small.png` (100x30)

<!-- grid:31-settings-language-guessed-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
 ╔═ settings of volee ════════════════════════════════════════════════════════════════════════════╗
 ║                                                                                                ║
 ║  WHO DECIDES ────────────────────────────────────────────────────────────────────────────────  ║
 ║    the lead answers for me     off                                                    default  ║
 ║    automatic review            off                                                    default  ║
 ║    explanation of a change     only on a key                                          default  ║
 ║  ▸ language of the AI        ‹ français ›                               a guess · ↵ to choose  ║
 ║    reports                     wake                                                   default  ║
 ║  TELLING YOU ────────────────────────────────────────────────────────────────────────────────  ║
 ║    sounds                      on                                                     default  ║
 ║      volume                    70%   ▮▮▮▮▮▮▮▯▯▯                                       default  ║
 ║───────────────────────────────────────────────────────────────────────────────────── ▾ 12 more ║
 ║  language of the AI                                                                            ║
 ║  What your lead and your agents write to you, the explanations of a change, their diagrams     ║
 ║  and the summaries are in this language. volee's own screens stay in English. What goes into   ║
 ║  a repository follows its own rules, and names of the code are never translated.               ║
 ║  français   a guess: you never chose                                                           ║
 ║  Where the guess comes from, the first that answers:                                           ║
 ║  ▸ 1 what you type to your lead   French, 14 messages                                          ║
 ║    2 the language setting of Claude Code   not read                                            ║
 ║    3 English                                                                                   ║
 ║  This install was set up before the question existed, and volee does not open the setup        ║
 ║  again. ↵ chooses: your choice always wins over a guess. Said once, where volee first writes   ║
 ║  for you.                                                                                      ║
 ║                                                                                                ║
 ║                                                                                                ║
 ║  ↑↓ line   ↵ type the language   r back to the guess   esc close                               ║
 ╚════════════════════════════════════════════════════════════════════════════════════════════════╝
 SETTINGS    esc close
```
<!-- /grid:31-settings-language-guessed-small -->

## 32. The explanation says when it came back in another language than the one asked

New: the second line of the explanation. The person chose German, their own Claude Code instructions ask for French, and the session followed them: volee compares the language that came back with the one asked and says it, in one line, on the text itself. Nothing is hidden from the session and nothing is asked again by itself.

`32-explanation-language-came-back-other-large.png` (200x60)

<!-- grid:32-explanation-language-came-back-other-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ══ Explanation ═══════════════════════════════════════════════════════════════════════════════════════════════ esc back to the diff ══╗
║ AI explanation · an opinion · of 4f1c2ab, this result · the review session, 52 s  │                                                                                                                  ║
║ asked in German, came back in French: your own Claude Code instructions ask for   │  LES PARTIES TOUCHÉES   drawn by volee from git and the package.json files · no model · exact                    ║
║                                                                                   │                                                                                                                  ║
║ CE QUI CHANGE                                                                     │                              ┏━ api ━━━━━━━━━━━━━━━━━━━━━━┓          ┏━ payments ━━━━━━━━━━━━━━━━━┓              ║
║ Un client peut être remboursé depuis la page de commande. La route POST           │  ┌─ web ──────────┐          ┃ 8 fichiers  +311 −66       ┃          ┃ 3 fichiers  +21 −8         ┃              ║
║ /orders/:id/refunds appelle RefundService.create, qui demande à                   │  │ 0 fichiers     │─────────▶┃ + src/refunds/             ┃─────────▶┃ → stripe_client.ts         ┃              ║
║ RefundPolicy.allows si le montant est permis, puis passe par                      │  └────────────────┘          ┃ − legacy_refund.ts         ┃          ┃ ~ package.json             ┃              ║
║ PaymentGateway.refund. Chaque remboursement est écrit dans la table refunds,      │                              ┃ ~ openapi.yaml             ┃          ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛              ║
║ créée par la migration 0042_refunds.sql. L'ancien chemin, legacy_refund.ts, est   │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                        ┊                             ║
║ supprimé.                                                                         │                                            │                                       ┊                             ║
║                                                                                   │                                            │                                       ┊  nouveau lien               ║
║ POURQUOI                                                                          │                                            ▼                                       ┊  payments → db              ║
║ La demande : rembourser sans passer par le support. Le remboursement passe par    │                              ┏━ db ━━━━━━━━━━━━━━━━━━━━━━━┓                        ┊                             ║
║ PaymentGateway plutôt que par un service à part, pour garder un seul endroit qui  │                              ┃ 1 fichier  +31             ┃◀┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┘                             ║
║ parle au prestataire de paiement : c'est la décision que l'agent a déclarée.      │                              ┃ + 0042_refunds.sql         ┃  ajouté dans payments/package.json                   ║
║ client.ts devient stripe_client.ts parce que le nom disait trop peu.              │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                                                      ║
║                                                                                   │                                                                                                                  ║
║ À REGARDER EN PREMIER   ↵ on one: that line in the diff                           │  ━━ touchée   ── non touchée   ─▶ dépend de, déclaré   ┈▶ lien ajouté par ce changement                          ║
║ ▸ 1 packages/payments/src/gateway.ts:47                                           │  + − ~ → ajouté, retiré, modifié, renommé   web est liée à ce qui est touché, donc montrée                       ║
║     Le contrôle compare au montant capturé, pas à ce qui reste après d'autres     │                                                                                                                  ║
║     remboursements : deux remboursements entiers passeraient.                     │                                                                                                                  ║
║   2 packages/db/migrations/0042_refunds.sql:3                                     │  LE PARCOURS D'UN REMBOURSEMENT   AI drawing · an opinion                                                        ║
║     Nouvelle table : la clé étrangère vers orders et l'index sur order_id sont à  │  7 of 8 links found in the code at 4f1c2ab · 1 not found, drawn dotted                                           ║
║     vérifier avant tout.                                                          │  the names are those of the code · the words are the session's, in your language                                 ║
║   3 packages/api/src/refunds/policy.ts:12                                         │                                                                                                                  ║
║     La règle des 30 jours est écrite en dur, alors que la demande parlait d'un    │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║     réglage.                                                                      │  │ page de commande   │── envoie ──────────▶│ POST /orders/:id/refunds   │  ✓ routes.ts:88                       ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║ CE QUI N'Y EST PAS                                                                │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║ Les cartes cadeaux ne sont pas couvertes, l'agent le dit lui-même.                │  │ routes             │── appelle ─────────▶│ RefundService.create       │  ✓ refunds/service.ts:24              ║
║ notifyCustomer est cité dans le rapport mais n'existe pas dans le code.           │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ RefundService      │── demande à ───────▶│ RefundPolicy.allows        │  ✓ refunds/policy.ts:12               ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ RefundService      │── rembourse par ───▶│ PaymentGateway.refund      │  ✓ payments/src/gateway.ts:45         ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ PaymentGateway     │── appelle ─────────▶│ StripeClient.refund        │  ✓ payments/src/stripe_client.ts:61   ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ PaymentGateway     │── enregistre ──────▶│ ledger.record              │  ✓ payments/src/gateway.ts:51         ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ ledger             │── écrit dans ──────▶│ table refunds              │  ✓ migrations/0042_refunds.sql:3      ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ RefundService      │┈┈ prévient ┈┈┈┈┈┈┈┈▶│ notifyCustomer             │  ✗ introuvable refunds/service.ts:71  ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │  volee opened each file at 4f1c2ab and looked for the name on that line. A drawing whose links all exist         ║
║                                                                                   │  can still leave out the one that matters: it is an opinion, and it gates nothing.                               ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║ j k a place   ↵ go to it   l the diagrams   a ask again                           │  h the text   j k a part, a step   ↵ go to that line   y copy as Mermaid text                                    ║
║                                                                                   │                                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again   esc back to the diff
```
<!-- /grid:32-explanation-language-came-back-other-large -->

`32-explanation-language-came-back-other-small.png` (100x30)

<!-- grid:32-explanation-language-came-back-other-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page ══ Explanation ════════════════════ esc back to the diff ══╗
║ AI explanation · an opinion · of 4f1c2ab, this result · the review session, 52 s                 ║
║ asked in German, came back in French: your own Claude Code instructions ask for it               ║
║                                                                                                  ║
║ CE QUI CHANGE                                                                                    ║
║ Un client peut être remboursé depuis la page de commande. La route POST /orders/:id/refunds      ║
║ appelle RefundService.create, qui demande à RefundPolicy.allows si le montant est permis, puis   ║
║ passe par PaymentGateway.refund. Chaque remboursement est écrit dans la table refunds, créée par ║
║ la migration 0042_refunds.sql. L'ancien chemin, legacy_refund.ts, est supprimé.                  ║
║                                                                                                  ║
║ POURQUOI                                                                                         ║
║ La demande : rembourser sans passer par le support. Le remboursement passe par PaymentGateway    ║
║ plutôt que par un service à part, pour garder un seul endroit qui parle au prestataire de        ║
║ paiement : c'est la décision que l'agent a déclarée. client.ts devient stripe_client.ts parce    ║
║ que le nom disait trop peu.                                                                      ║
║                                                                                                  ║
║ À REGARDER EN PREMIER   ↵ on one: that line in the diff                                          ║
║ ▸ 1 packages/payments/src/gateway.ts:47                                                          ║
║     Le contrôle compare au montant capturé, pas à ce qui reste après d'autres remboursements :   ║
║     deux remboursements entiers passeraient.                                                     ║
║   2 packages/db/migrations/0042_refunds.sql:3                                                    ║
║     Nouvelle table : la clé étrangère vers orders et l'index sur order_id sont à vérifier avant  ║
║     tout.                                                                                        ║
║   3 packages/api/src/refunds/policy.ts:12                                                        ║
║     La règle des 30 jours est écrite en dur, alors que la demande parlait d'un réglage.          ║
║                                                                                                  ║
║  text 1 of 3 · l the parts touched · l again the flow, 7 of 8 links found                        ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again
```
<!-- /grid:32-explanation-language-came-back-other-small -->

## 33. Revision of 24. Everything inside the explanation is in the person's language

The person's answer to picture 24, on 2027-01-01: "everything in French inside the explanation". So the lines volee writes there are in their language too, not only the titles and the legend: whose word it is and of which commit, the language it is written in, what volee drew itself, how many links it found, the sentence that says it is an opinion, and the hints of keys inside the pane. Names of the code, paths, commit ids and figures stay as they are. The frame of the window and the footer bar of volee stay English, as the rest of volee: the picture asks the person whether that is what they mean.

Three more changes ride on it. The cost is said in the order the person cares about, the seconds then the tokens ("41 s · 227 000 jetons lus"). The flow says that it is one path of several parts touched, and lists the other paths the session named without drawing them. The language line names two sources only, the choice made in volee or Claude Code's `language` setting.

These sentences are volee's own word about the session, so they are not written by the session: they come from a small table in volee, English and French, and a language with no table gets them in English with one line that says so.

`33-explanation-all-in-the-persons-language-large.png` (200x60)

<!-- grid:33-explanation-all-in-the-persons-language-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ══ Explanation ═══════════════════════════════════════════════════════════════════════════════════════════════ esc back to the diff ══╗
║ explication de l'IA · un avis · de 4f1c2ab · 41 s · 227 000 jetons lus            │                                                                                                                  ║
║ en français : la langue choisie dans volee · noms du code tels quels              │  LES PARTIES TOUCHÉES   dessiné par volee depuis git et les package.json · sans modèle · exact                   ║
║                                                                                   │                                                                                                                  ║
║ CE QUI CHANGE                                                                     │                              ┏━ api ━━━━━━━━━━━━━━━━━━━━━━┓          ┏━ payments ━━━━━━━━━━━━━━━━━┓              ║
║ Un client peut être remboursé depuis la page de commande. La route POST           │  ┌─ web ──────────┐          ┃ 8 fichiers  +311 −66       ┃          ┃ 3 fichiers  +21 −8         ┃              ║
║ /orders/:id/refunds appelle RefundService.create, qui demande à                   │  │ 0 fichiers     │─────────▶┃ + src/refunds/             ┃─────────▶┃ → stripe_client.ts         ┃              ║
║ RefundPolicy.allows si le montant est permis, puis passe par                      │  └────────────────┘          ┃ − legacy_refund.ts         ┃          ┃ ~ package.json             ┃              ║
║ PaymentGateway.refund. Chaque remboursement est écrit dans la table refunds,      │                              ┃ ~ openapi.yaml             ┃          ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛              ║
║ créée par la migration 0042_refunds.sql. L'ancien chemin, legacy_refund.ts, est   │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                        ┊                             ║
║ supprimé.                                                                         │                                            │                                       ┊                             ║
║                                                                                   │                                            │                                       ┊  nouveau lien               ║
║ POURQUOI                                                                          │                                            ▼                                       ┊  payments → db              ║
║ La demande : rembourser sans passer par le support. Le remboursement passe par    │                              ┏━ db ━━━━━━━━━━━━━━━━━━━━━━━┓                        ┊                             ║
║ PaymentGateway plutôt que par un service à part, pour garder un seul endroit qui  │                              ┃ 1 fichier  +31             ┃◀┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┘                             ║
║ parle au prestataire de paiement : c'est la décision que l'agent a déclarée.      │                              ┃ + 0042_refunds.sql         ┃  ajouté dans payments/package.json                   ║
║ client.ts devient stripe_client.ts parce que le nom disait trop peu.              │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                                                      ║
║                                                                                   │                                                                                                                  ║
║ À REGARDER EN PREMIER   ↵ sur l'un : cette ligne dans le diff                     │  ━━ touchée   ── non touchée   ─▶ dépend de, déclaré   ┈▶ lien ajouté par ce changement                          ║
║ ▸ 1 packages/payments/src/gateway.ts:47                                           │  + − ~ → ajouté, retiré, modifié, renommé   web est liée à ce qui est touché, donc montrée                       ║
║     Le contrôle compare au montant capturé, pas à ce qui reste après d'autres     │                                                                                                                  ║
║     remboursements : deux remboursements entiers passeraient.                     │                                                                                                                  ║
║   2 packages/db/migrations/0042_refunds.sql:3                                     │  LE PARCOURS D'UN REMBOURSEMENT   dessin de l'IA · un avis                                                       ║
║     Nouvelle table : la clé étrangère vers orders et l'index sur order_id sont à  │  7 liens sur 8 trouvés dans le code à 4f1c2ab · 1 introuvable, en pointillé                                      ║
║     vérifier avant tout.                                                          │  un seul parcours, sur 4 parties touchées · l'IA en cite 2 autres, non dessinés :                                ║
║   3 packages/api/src/refunds/policy.ts:12                                         │  lister les remboursements d'une commande · le formulaire de la page de commande                                 ║
║     La règle des 30 jours est écrite en dur, alors que la demande parlait d'un    │                                                                                                                  ║
║     réglage.                                                                      │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ page de commande   │── envoie ──────────▶│ POST /orders/:id/refunds   │  ✓ routes.ts:88                       ║
║ CE QUI N'Y EST PAS                                                                │  └────────────────────┘                     └────────────────────────────┘                                       ║
║ Les cartes cadeaux ne sont pas couvertes, l'agent le dit lui-même.                │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║ notifyCustomer est cité dans le rapport mais n'existe pas dans le code.           │  │ routes             │── appelle ─────────▶│ RefundService.create       │  ✓ refunds/service.ts:24              ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ RefundService      │── demande à ───────▶│ RefundPolicy.allows        │  ✓ refunds/policy.ts:12               ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ RefundService      │── rembourse par ───▶│ PaymentGateway.refund      │  ✓ payments/src/gateway.ts:45         ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ PaymentGateway     │── appelle ─────────▶│ StripeClient.refund        │  ✓ payments/src/stripe_client.ts:61   ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ PaymentGateway     │── enregistre ──────▶│ ledger.record              │  ✓ payments/src/gateway.ts:51         ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ ledger             │── écrit dans ──────▶│ table refunds              │  ✓ migrations/0042_refunds.sql:3      ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │  ┌────────────────────┐                     ┌────────────────────────────┐                                       ║
║                                                                                   │  │ RefundService      │┈┈ prévient ┈┈┈┈┈┈┈┈▶│ notifyCustomer             │  ✗ introuvable refunds/service.ts:71  ║
║                                                                                   │  └────────────────────┘                     └────────────────────────────┘                                       ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │  volee a ouvert chaque fichier à 4f1c2ab et cherché le nom sur cette ligne. Un dessin dont tous les liens        ║
║                                                                                   │  existent peut encore oublier celui qui compte : c'est un avis, et il ne bloque rien.                            ║
║                                                                                   │                                                                                                                  ║
║ j k un endroit   ↵ y aller   l les schémas   a redemander                         │  h le texte   j k une partie, une étape   ↵ aller à cette ligne   y copier en texte Mermaid                      ║
║                                                                                   │                                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again   esc back to the diff
```
<!-- /grid:33-explanation-all-in-the-persons-language-large -->

`33-explanation-all-in-the-persons-language-small.png` (100x30)

<!-- grid:33-explanation-all-in-the-persons-language-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page ══ Explanation ════════════════════ esc back to the diff ══╗
║ explication de l'IA · un avis · de 4f1c2ab · 41 s · 227 000 jetons lus                           ║
║ en français : la langue choisie dans volee · noms du code tels quels                             ║
║                                                                                                  ║
║ CE QUI CHANGE                                                                                    ║
║ Un client peut être remboursé depuis la page de commande. La route POST /orders/:id/refunds      ║
║ appelle RefundService.create, qui demande à RefundPolicy.allows si le montant est permis, puis   ║
║ passe par PaymentGateway.refund. Chaque remboursement est écrit dans la table refunds, créée par ║
║ la migration 0042_refunds.sql. L'ancien chemin, legacy_refund.ts, est supprimé.                  ║
║                                                                                                  ║
║ POURQUOI                                                                                         ║
║ La demande : rembourser sans passer par le support. Le remboursement passe par PaymentGateway    ║
║ plutôt que par un service à part, pour garder un seul endroit qui parle au prestataire de        ║
║ paiement : c'est la décision que l'agent a déclarée. client.ts devient stripe_client.ts parce    ║
║ que le nom disait trop peu.                                                                      ║
║                                                                                                  ║
║ À REGARDER EN PREMIER   ↵ sur l'un : cette ligne dans le diff                                    ║
║ ▸ 1 packages/payments/src/gateway.ts:47                                                          ║
║     Le contrôle compare au montant capturé, pas à ce qui reste après d'autres remboursements :   ║
║     deux remboursements entiers passeraient.                                                     ║
║   2 packages/db/migrations/0042_refunds.sql:3                                                    ║
║     Nouvelle table : la clé étrangère vers orders et l'index sur order_id sont à vérifier avant  ║
║     tout.                                                                                        ║
║   3 packages/api/src/refunds/policy.ts:12                                                        ║
║     La règle des 30 jours est écrite en dur, alors que la demande parlait d'un réglage.          ║
║                                                                                                  ║
║  texte 1 sur 3 · l les parties touchées · l encore le parcours, 7 liens sur 8                    ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again
```
<!-- /grid:33-explanation-all-in-the-persons-language-small -->

## 34. Revision of 08. Before it is asked: the three asks and the price, in the person's language

The same decision, on the state before anything is asked: the three things to ask for, what each is expected to cost and the sentence on what is kept are in the person's language. The price says the seconds first, then the tokens, with the figures of the trial for a change of this size (a diff of 19 KB): they are replaced by this machine's own once it has some. No sum of money is shown: "a few cents at most" is an equivalent, not a bill.

`34-explanation-not-asked-persons-language-large.png` (200x60)

<!-- grid:34-explanation-not-asked-persons-language-large -->
```text
 VOLEE   ◉ 1 waits for you  search-spike 4 min                                                                                                                   ✓ 3 to review   3 at work · 4 missions
╔═ Review ══ Refund from the order page · refunds-api · +363 −74 ══ Explanation ═══════════════════════════════════════════════════════════════════════════════════════════════ esc back to the diff ══╗
║ Pas encore d'explication de ce changement. Rien n'a été demandé, rien dépensé.    │                                                                                                                  ║
║ Votre réglage : seulement sur une touche · , change quand elle est écrite         │  LES PARTIES TOUCHÉES   dessiné par volee depuis git et les package.json · sans modèle · exact                   ║
║                                                                                   │                                                                                                                  ║
║ DEMANDER À LA SESSION DE RELECTURE   le prix est dit avant, rien ne part avant ↵  │                              ┏━ api ━━━━━━━━━━━━━━━━━━━━━━┓          ┏━ payments ━━━━━━━━━━━━━━━━━┓              ║
║                                                                                   │  ┌─ web ──────────┐          ┃ 8 fichiers  +311 −66       ┃          ┃ 3 fichiers  +21 −8         ┃              ║
║ ▸ 1 L'explication et la relecture, en une passe                                   │  │ 0 fichiers     │─────────▶┃ + src/refunds/             ┃─────────▶┃ → stripe_client.ts         ┃              ║
║     environ 35 s · environ 180 000 jetons lus, 7 000 écrits                       │  └────────────────┘          ┃ − legacy_refund.ts         ┃          ┃ ~ package.json             ┃              ║
║                                                                                   │                              ┃ ~ openapi.yaml             ┃          ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛              ║
║   2 L'explication seule                                                           │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                        ┊                             ║
║     ce qui change, pourquoi, quoi regarder en premier, un parcours s'il aide ·    │                                            │                                       ┊                             ║
║     environ 30 s · environ 45 000 jetons lus, 5 000 écrits                        │                                            │                                       ┊  nouveau lien               ║
║                                                                                   │                                            ▼                                       ┊  payments → db              ║
║   3 La relecture seule                                                            │                              ┏━ db ━━━━━━━━━━━━━━━━━━━━━━━┓                        ┊                             ║
║     des remarques à leur ligne, comme r aujourd'hui · environ 20 s · environ      │                              ┃ 1 fichier  +31             ┃◀┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┈┘                             ║
║     90 000 jetons lus, 3 500 écrits                                               │                              ┃ + 0042_refunds.sql         ┃  ajouté dans payments/package.json                   ║
║                                                                                   │                              ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                                                      ║
║ Le temps en premier, puis les jetons, qui comptent dans votre quota : quelques    │                                                                                                                  ║
║ centimes au plus en équivalent, mesurés sur 32 sessions d'essai, puis sur les     │  ━━ touchée   ── non touchée   ─▶ dépend de, déclaré   ┈▶ lien ajouté par ce changement                          ║
║ vôtres. Une session en lecture seule du petit modèle de la relecture : elle lit   │  + − ~ → ajouté, retiré, modifié, renommé   web est liée à ce qui est touché, donc montrée                       ║
║ le changement à 4f1c2ab et n'écrit rien dans le dépôt. Ce qu'elle écrit est       │                                                                                                                  ║
║ gardé pour ce commit : le rouvrir ne coûte rien, et un commit de plus le fait     │                                                                                                                  ║
║ dire « de 4f1c2ab ».                                                              │  LE PARCOURS D'UN REMBOURSEMENT   dessin de l'IA · un avis                                                       ║
║                                                                                   │  pas demandé : il est dessiné avec l'explication, quand le changement a un parcours qui le vaut                  ║
║ Elle sera écrite en français : la langue choisie dans volee · , pour la changer   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║ ↵ demander les deux   1-3 choisir   esc retour au diff                            │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
║                                                                                   │                                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    ↵ ask   1-3 choose   esc back to the diff
```
<!-- /grid:34-explanation-not-asked-persons-language-large -->

`34-explanation-not-asked-persons-language-small.png` (100x30)

<!-- grid:34-explanation-not-asked-persons-language-small -->
```text
 VOLEE   ◉ 1 waits for you  search-spike                                              ✓ 3 to review
╔═ Review ══ Refund from the order page ══ Explanation ════════════════════ esc back to the diff ══╗
║ Pas encore d'explication de ce changement. Rien n'a été demandé, rien dépensé.                   ║
║ Votre réglage : seulement sur une touche · , change quand elle est écrite                        ║
║                                                                                                  ║
║ DEMANDER À LA SESSION DE RELECTURE   le prix est dit avant, rien ne part avant ↵                 ║
║                                                                                                  ║
║ ▸ 1 L'explication et la relecture, en une passe                                                  ║
║     environ 35 s · environ 180 000 jetons lus, 7 000 écrits                                      ║
║                                                                                                  ║
║   2 L'explication seule                                                                          ║
║     ce qui change, pourquoi, quoi regarder en premier, un parcours s'il aide · environ 30 s ·    ║
║     environ 45 000 jetons lus, 5 000 écrits                                                      ║
║                                                                                                  ║
║   3 La relecture seule                                                                           ║
║     des remarques à leur ligne, comme r aujourd'hui · environ 20 s · environ 90 000 jetons       ║
║     lus, 3 500 écrits                                                                            ║
║                                                                                                  ║
║ Le temps en premier, puis les jetons, qui comptent dans votre quota : quelques centimes au plus  ║
║ en équivalent, mesurés sur 32 sessions d'essai, puis sur les vôtres. Une session en lecture      ║
║ seule du petit modèle de la relecture : elle lit le changement à 4f1c2ab et n'écrit rien dans le ║
║ dépôt. Ce qu'elle écrit est gardé pour ce commit : le rouvrir ne coûte rien, et un commit de     ║
║ plus le fait dire « de 4f1c2ab ».                                                                ║
║                                                                                                  ║
║ Elle sera écrite en français : la langue choisie dans volee · , pour la changer                  ║
║                                                                                                  ║
║ ↵ demander les deux   1-3 choisir   esc retour au diff                                           ║
║                                                                                                  ║
╚══════════════════════════════════════════════════════════════════════════════════════════════════╝
 EXPLANATION    ↵ ask   1-3 choose   esc back to the diff
```
<!-- /grid:34-explanation-not-asked-persons-language-small -->

# 0093. One subject is one mission

- Status: Proposed. Would amend [0061](0061-all-work-is-a-mission.md): two open missions of one repository
  may not have the same subject, as they may not have the same name today. Not a practice of
  [0079](0079-volee-looks-after-good-practice.md): no setting turns it off. Goes with
  [0094](0094-volee-protects-the-subscription.md), which says what the rest of 0.35.0 does for the
  person's subscription.
- Date: 2027-01-02

## Context

A mission opened beside another one on the same subject costs twice: two agents read the same files, and
their branches meet at the merge. It happened twice (cases 1 and 2 below).

What volee does today, by the code:

- **Only names are compared.** The client refuses a name in use (`taken` and `no_room`,
  `crates/volee-tui/src/launch/mod.rs`), and the daemon refuses it again under one lock (`may_add`,
  `free_name` and `told`, `crates/volee-daemon/src/missions/launched.rs`).
- **The lead is asked to look.** "when an open mission covers the subject, ask it there"
  (`crates/volee-tui/src/launch/briefs/lead.md`). It is an instruction: nothing checks it.
- **One door joins already.** `volee fix` adds an action to the open mission of the next version (ADR
  0061). That stays as it is.
- **The same words are noticed, too late.** When a launched agent comes after its mission was closed,
  `of_a_closed_mission` (`crates/volee-daemon/src/missions/door.rs`) looks for a mission that asks for the
  same goal, word for word.

The person decided: one subject is one mission, always. Work that an open mission covers joins it without
asking. A second mission on that subject opens only on the person's yes.

## Decision

### 1. Where it is judged

In the daemon, where a launch is first written (`told`), under the lock that already guards names, so that
two launches at once cannot both pass. It holds for `launch worker` without `--mission`, for `launch
mission`, and for the form of the interface, which asks the same function before it shows its last step.
The judge is pure: facts in, answer out. No model is asked (ADR 0079, section 4).

**Who is compared.** The open missions of the same repository (the main checkout; for a launch in several
repositories, each of them). Not one that is being closed, not a version whose release started (its list
is closed), and not one that is finished: nothing asked is left and its branch is in the base. A finished
one is named in the answer, with the command that closes it.

**What is compared.** Its name and the names it was shown with (`names.rs`, ADR 0068), its objective, and
each action that was not dropped, **one at a time**: the words of ten actions put together would look like
everything. Then the files its branch changed, which git says.

### 2. The words

- Words are read as `choice.rs` reads them: lower case, no accents, and here no plural. Left out: empty
  words (those of `name_from`, and up, they, were), numbers, the name of the repository, paths, addresses,
  and a closed list of **work words**, which say what is done and not to what (fix, finish, redesign, new,
  version, current, variation, page, and verbs of `choice.rs`, in full: `check*` would take `checkout`).
- A closed table of pairs puts French and English together (`remboursement` and `refund`).
- What is left are the **subject words**; a side that has none matches nothing but S1 and S2. The **stem**
  of a name is its subject words: `landing-redesign` and `landing-5-variations` both have the stem
  `landing`.
- An **area** is a place of the repository that a word names: a folder of its first two levels, by its
  name or the end of it (`daemon` for `crates/volee-daemon`), and one family that is fixed because its
  words never look alike: `site` (site, website, doc, documentation, guide, readme, logo, demo).

### 3. The rule, in this order

| | Fact | Alone, it gives |
| --- | --- | --- |
| S1 | each side names one issue or pull request, and it is the same one of this repository | **same** |
| S2 | the same words, once cleaned of accents and case | **same** |
| S3 | the same stem, and the same set of subject words, one of which is no area; and not when each says numbers and they differ | **same** |
| V | both sides name areas, and none is common | **other**, whatever words they share |
| D1 | two subject words in common, or all those of one side | unsure |
| D2 | all the subject words of one side are areas, and the other side names one of them, or its branch changed files there | unsure |
| D3 | a path both write, or that one writes and the other's branch changed (`paths_in`, `same`, `crates/volee-core/src/named.rs`) | unsure |
| D4 | a stem that holds the other one | unsure |
| D5 | the other mission is named (a name of one word: after "mission", or as `name/3`), or a number is shared among several or after a word such as "after", "like", "depuis", "comme" | unsure |
| | nothing of this | **other** |

**The side it leans to.** A false match mixes two works in one branch, in silence. A missed one costs
tokens. So S1 to S3 ask for equality, never for a likeness, and everything that is only alike is unsure.
Unsure is cheap when the subject is the same: the caller joins with one more command, and the person is
not asked.

### 4. Three answers

- **Same: it joins**, as an action of that mission, with the model and the effort named kept. The answer
  says so, with the fact: `joined landing-redesign as action 3: same subject (landing)`. `launch mission`
  joins too and starts no coordinator; the one there, if any, is told as for any action. Who may not add
  an action there (ADR 0061) has it proposed, and the person or the lead above starts it.
- **Other: it opens**, as today.
- **Unsure: nothing starts and nothing is merged.** The launch is refused, with each candidate, its
  objective and the fact. The caller then does one of two things:
  - it joins: `volee mission ask <name> "<task>"`;
  - it launches again with `--because "<why it is another subject>"`. This is a reason, not a yes: the
    launch is kept and becomes **one question to the person**, which quotes it. Join is the first choice,
    open beside it the second, drop it the third.

With `--because`, a *same* becomes that question too. Two missions that are both *same* are unsure: volee
names them and chooses none.

**A mission whose agent is stopped or heavy** is joined all the same: the action goes to a fresh agent in
the worktree of the mission (ADR 0061, point 5; ADR 0094, point 3). It is never a reason to open a second
one.

**Three holes in the first idea, closed here.**

- *Other words for the same thing.* A lead that was refused could launch again with words that do not
  match. So for `reworded_within`, a launch of the same caller in the same repository is judged on the
  refused words as well as on the new ones.
- *Joining is free and arguing is not*, so a lead will lean to join what it should not. An action joined
  after an unsure keeps the mark "volee was not sure", in the Journal and on the action.
- *A lead may answer for the person* (ADR 0031). Not here: see below.

### 5. How the person says yes

The question is a card volee holds, as the one of a change of settings (`requests`,
`crates/volee-daemon/src/tune/card.rs`, ADR 0067): counted, with its sound and its notification. Only the
person answers it: the daemon reads who calls (`person_only`, `crates/volee-daemon/src/delegation.rs`), a
lead that answers questions does not answer this one, and no message and no option is a yes. The yes is
for those words beside those missions: a candidate that closes takes the card away, and the caller is told
to launch again. The client that reads the yes starts the agent (ADR 0015).

| Who launches | Same | Unsure |
| --- | --- | --- |
| The person, in the interface | a line says which mission it joins; one key opens another one | the candidates; their key is the yes |
| The person, in their terminal | it joins, and says so | asked there, and the answer is checked as theirs (ADR 0059) |
| An agent volee knows | it joins | refused, then a card with `--because` |
| A script or a program volee cannot tell (`Caller::Unknown`) | refused, with the name: it adds nothing to an open mission today either (ADR 0061) | refused, with no card: a job that runs each hour would ask each hour |

**With no interface open**, the command ends at once, says that it waits for the person, and holds no
agent. The card stays, the system's notification calls them (`notify.rs`), and nothing starts before they
open volee and answer. There is no delay after which it is taken for a yes.

### 6. Undoing a wrong join

`volee mission split <mission>/<number>`, by the person, or by a lead on their yes:

- **not started**: the action leaves and opens its own mission. Nothing else moves;
- **started in a folder of its own, not delivered**: the launch of its agent goes to the new mission, in
  place, as a hand over does (ADR 0085). No commit moves;
- **started in the worktree of the mission, or delivered**: the work is mixed, and volee does not pretend
  to separate it. It opens the new mission, lists the commits made while that action was in progress, and
  leaves every branch as it is. Bringing them over is an action for an agent, and taking them out of the
  first branch is the person's choice.

The line of the Journal that says a join names this command.

## The cases

They are the unit tests of `crates/volee-core/src/subject.rs`.

| # | Open mission | New launch | Answer | What decides |
| --- | --- | --- | --- | --- |
| 1 | `landing-redesign`: "Redesign the landing page of the product" | `landing-5-variations`: "Five variations of the landing page of the product" | same | S3: stem `landing`, words {landing, product} |
| 2 | "Nouvelle doc, nouveau README, nouveau logo et démo interactive" | "Finish the site and bring it up to the current version" | **unsure** | D2: {site} is all area, and doc, readme, logo, demo are of that area |
| 3 | case 1, whose objective adds "for small teams" | the same | **unsure** | D1: the sets differ |
| 4 | "Redesign the landing page", repository A | "Redesign the pricing page", repository B | other | not the same repository |
| 5 | the same, in one repository | | other | {landing} and {pricing}: nothing in common |
| 6 | "Fix the site's search" | "Fix the daemon's search" | other | V: `site` and `crates/volee-daemon` |
| 7 | "Export invoices to PDF" | "Import invoices from CSV" | other | one word in common of three |
| 8 | "Dark theme of the tui" | "Keyboard of the tui" | other | only an area in common, and each side has more |
| 9 | "Cart loses its items, #12" | "Corrige le panier, #12" | same | S1 |
| 10 | "Cart loses its items, #12" | "Show the totals, as they were after #12" | unsure | D5: the number is a landmark there |
| 11 | "Fix the daemon" | "Refactor the daemon" | unsure | the only word is an area, so not S3; D1 |
| 12 | "Fix the rounding in src/cart.rs" | "Split src/cart.rs" | unsure | D3 |
| 13 | `refunds`: "Add refunds to the checkout" | `remboursements`: "Ajoute les remboursements au paiement" | same | S3, by two pairs of the table |
| 14 | "Redesign the landing page", finished and merged | "Redesign the landing page" | other | a finished mission is no candidate, and is named |
| 15 | "Finish the site" | "Redesign the landing page" | other, **missed** | `landing` names no area; found only if a folder of the site has that name |
| 16 | "Write ADR 93" | "Write ADR 94" | unsure | the numbers differ, so not S3; D1 |
| 17 | "Cart loses its items, #12" | the same words, #13 | unsure | the same |

**Said plainly.** Case 2, one of the two that started this, is only reached as unsure, and only by the
fixed family `site`: without it there is no word in common. Case 1 is same with the words above, and falls
to case 3 as soon as one objective says more. In both, nothing starts twice: the lead reads the name of
the open mission and joins it.

## Named values

| Name | Value | Where it comes from |
| --- | --- | --- |
| `words_in_common` (D1) | 2 | a default, not measured; the cases above hold with it |
| `area_depth` | 2 levels | a default, not measured: `docs/site` and `crates/volee-daemon` are two deep |
| `reworded_within` | 30 minutes | a default, not measured |

The lists of work words, pairs and areas grow by one case at a time, each with its row above.

## Consequences

- An agent that does not belong to volee keeps the rule: it reads the launch, never the agent. One that is
  started outside volee opens no mission, and is not seen here.
- A subject in two repositories is two missions unless one launch names both: a miss that is accepted.
- A doubtful launch waits for the person, at night too. The rest of the mission goes on.
- In a small repository, unsure will come often. How often is counted ([the
  measure](../../../journeys/MEASURE.md)).

## Alternatives considered

- **Ask a model whether two subjects are the same:** it costs what the rule saves, and cannot be tested.
- **A score with a threshold:** nobody can say why 0.61 joins; a fact can be read and argued with.
- **Join when unsure:** two works in one branch, found at the merge.
- **Open when unsure, and say so:** it is today's line of the brief, and case 2 passed through it.
- **A setting:** the person decided that there is none.
- **An option that forces the second mission:** an agent would pass it.

# 0093. One subject is one mission

- Status: Accepted on 2027-01-02. Amends [0061](0061-all-work-is-a-mission.md): two open missions of one repository
  may not have the same subject, as they may not have the same name today. Not a practice of
  [0079](0079-volee-looks-after-good-practice.md): no setting turns it off. Goes with
  [0094](0094-volee-protects-the-subscription.md), the rest of 0.35.0 for the person's subscription.
- Date: 2027-01-02

## Context

A mission opened beside another one on the same subject costs twice: two agents read the same files, and their branches
meet at the merge. It happened twice (cases 1 and 2 below). Until now only names were compared, and the lead was asked to
look for an open mission, which nothing checked. `volee fix` joins already the mission of the next version (ADR 0061).

The person decided: one subject is one mission, always. Work that an open mission covers joins it without asking. A
second mission on that subject opens only on the person's yes.

## Decision

### 1. Where it is judged

In the daemon, where a launch is first written (`launch.open`, `crates/volee-daemon/src/missions/subject.rs`), under
the lock that already guards names, so that two launches at once cannot both pass. Git is read before that lock, for 2
seconds at most: what it did not say is no changed file, and no finished mission. It holds for `launch worker` without
`--mission`, for `launch mission`, and for the form of the interface, which asks the same function before its last step.
The judge is pure: facts in, answer out. No model is asked (ADR 0079, section 4).

**Who is compared.** The open missions of the same repository (the main checkout; for a launch in several repositories,
each of them: same in one and not in the others is unsure). Not one made by links alone, not one that is being closed,
not a version whose release started (its list is closed), and not one that is finished: nothing asked is left and its
branch is in the base. A finished one is named in the answer, with the command that closes it.

**What is compared.** Its name and the names it was shown with (`names.rs`, ADR 0068), its objective, and
each action that was not dropped, **one at a time**: the words of ten actions put together would look like
everything. Then the files its branch changed, which git says. Of a launch, an objective and an action,
only the **short line** is read, never the whole task: two long tasks always share words (see Measured).

### 2. The words

- Words are read as `choice.rs` reads them: lower case, no accents, and here no plural. Left out: empty
  words (those of `name_from`, and up, they, were), numbers, the name of the repository, paths (`Next.js` is a
  product, not one), addresses, and a closed list of **work words**, which say what is done and not to what (fix,
  finish, redesign, new, version, current, variation, page, and verbs of `choice.rs`, in full: `check*` would take `checkout`).
- A closed table of pairs puts French and English together (`remboursement` and `refund`).
- What is left are the **subject words**; a side that has none matches nothing but S1 and S2. The **stem**
  of a name is its subject words: `landing` for `landing-redesign` and for `landing-5-variations`.
- An **area** is a place of the repository that a word names: a folder of its first two levels, by its
  name or the end of it (`daemon` for `crates/volee-daemon`), and one family that is fixed because its
  words never look alike: `site` (site, website, doc, documentation, guide, readme, logo, demo).

### 3. The rule, in this order

| | Fact | Alone, it gives |
| --- | --- | --- |
| S1 | each side names one issue or pull request, and it is the same one of this repository; and they do not write other paths | **same** |
| S2 | the same words, once cleaned of accents and case | **same** |
| S3 | the same stem, and the same set of subject words, one of which is no area; and they say no other numbers (ADR 93, ADR 94) and write no other paths | **same** |
| V | both sides name areas, and none is common | **other**, whatever words they share |
| D1 | two subject words in common when one is in the name of the mission, three when none is, or all those of one side | unsure |
| D2 | all the subject words of one side are areas, and the other side names one of them, or its branch changed files there | unsure |
| D3 | a path both write, or that one writes and the other's branch changed (`paths_in`, `same`, `crates/volee-core/src/named.rs`) | unsure |
| D4 | a stem that holds the other one | unsure |
| D5 | the other mission is named (a name of one word: after "mission", or as `name/3`), or a number is shared among several or after a word such as "after", "like", "depuis", "comme" | unsure |
| | nothing of this | **other** |

**The side it leans to.** A false match mixes two works in one branch, in silence. A missed one costs
tokens. So S1 to S3 ask for equality, never for a likeness, and everything that is only alike is unsure. A
line that volee cut (it ends with `…`) is equal to none. Unsure is cheap when the subject is the same: the
caller joins with one more command, and the person is not asked.

### 4. Three answers

- **Same: it joins**, as an action of that mission, with the model and the effort named kept. The answer says so, with
  the fact and the way back (section 6): `joined landing-redesign as action 3: same subject (landing)`. `launch mission`
  joins too and starts no coordinator; the one there, if any, is told as for any action. Who may not add an action there
  (ADR 0061) has it proposed, and the person or the lead above starts it.
- **Other: it opens.** An agent is told each open mission of the repository, with the command that joins it, and the
  Journal says "opened beside": 51 real actions of 94 are *other* beside their own mission (Measured), so the program
  stops the doubles it can see, not every one. The person is told nothing more.
- **Unsure: nothing starts and nothing is merged.** The launch is refused, with each candidate, its
  objective and the fact. The caller then does one of two things:
  - it joins: `volee mission ask <name> "<task>"`;
  - it launches again with `--because "<why it is another subject>"`. This is a reason, not a yes: the launch
    is kept and becomes **one question to the person**, which quotes it: join, open beside it, or drop it.

With `--because`, a *same* becomes that question too. Two missions that are both *same* are unsure. A mission whose agent
is stopped or heavy is joined all the same: the action goes to a fresh agent there (ADR 0061, point 5; ADR 0094, point 3).
Three holes are closed:

- *Other words for the same thing*, after a refusal: for `reworded_within`, a launch of the same caller in the same
  repository that shares a subject word, an area, a path or a number with the refused one is judged on the refused words
  as well as on its own. One that shares nothing is another launch.
- *Joining is free and arguing is not*: an action joined after an unsure is marked "volee was not sure", in the Journal
  and on the action, when it shares something with what was refused, in the same way.
- *A lead may answer for the person* (ADR 0031). Not here.

### 5. How the person says yes

The question is a card volee holds, as the one of a change of settings (`requests`,
`crates/volee-daemon/src/tune/card.rs`, ADR 0067): counted, with its sound and its notification. Only the person answers
it: the daemon reads who calls (`person_only`, `crates/volee-daemon/src/delegation.rs`), a lead that answers questions
does not answer this one, and no message and no option is a yes. The yes is for those words beside those missions: a
candidate that closes takes the card away, and the caller is told to launch again. The client that reads the yes starts
the agent (ADR 0015). `volee mission beside` lists the cards in a terminal. Nothing is chosen for the person.

The form of the interface asks `subject.judge` while the person types, which keeps nothing. Their answer leaves with the
launch, is refused from anyone else, and names the missions they read: one opened since stops the launch.

| Who launches | Same | Unsure |
| --- | --- | --- |
| The person, in the interface | a line says which mission it joins; one key opens another one | the candidates; their key is the yes |
| The person, in their terminal | it joins, and says so | refused, then kept with `--because`; `volee mission beside <n> open` is the yes, checked as theirs (ADR 0059) |
| An agent volee knows | it joins | refused, then a card with `--because` |
| A script or a program volee cannot tell (`Caller::Unknown`) | refused, with the name: it adds nothing to an open mission today either (ADR 0061) | refused, with no card: a job that runs each hour would ask each hour |

**With no interface open**, the command ends at once and holds no agent. The card stays, a notification calls the
person, and nothing starts before they answer: no delay is a yes.

### 6. Undoing a wrong join

`volee mission split <mission>/<number>` takes an action out, into a mission of its own, or `--into <mission>` into
another open one of the repository: one command, since the way back of each is the other. For the person, or a lead above
both missions once they agreed; never the coordinator, nor an agent for itself. Section 3 is not asked again. The Journal
names the command with each join and each "opened beside".

- **Not started**: the action moves, with its words, model and effort. A mission left with nothing is closed.
- **In a folder of its own, nothing delivered**: its agent goes along, at rest only, its launch rewritten in place (ADR
  0085). So does the only agent of a mission that is only this action, which stays open for its worktree.
- **Mixed** (the worktree of the mission, work delivered, older commits under it): it stays. The other mission gets a
  *proposed* action that lists the commits made meanwhile, to bring over. Taking them out is the person's choice.

No branch moves. What moves is one write in the store. An action that is done, or a release, is refused.

## The cases, which are the unit tests of `crates/volee-core/src/subject.rs`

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
| 18 | `refunds`: "Write the code of the refunds, and only that" | "Write the code of the menu, and only that" | other | two words in common, none in the name |
| 19 | "You read the guide as a beginner and you report…" | the same line, cut too | unsure | never S2 nor S3; D1 |
| 20 | "Fix the rounding in src/cart.rs" | "Fix the rounding in src/refund.rs" | unsure | the paths differ, so not S3; D1 |

## Measured

On the missions of one machine, 2027-01-02, by a replay that only reads: 33 missions, of which 6 still have their
actions (100) and so a date of opening: the 27 others are only in the last row, where the repository of most is taken
from their name. Each launch is judged against the missions open at its time. Each cell: same / unsure / other.

| | Whole task, two words | Short line, two words | Short line, this rule |
| --- | --- | --- | --- |
| A mission that opens, beside the others (4) | 0 / 3 / 1 | 0 / 0 / 4 | 0 / 0 / 4 |
| An action alone, beside the other missions (41) | 0 / 28 / 13 | 0 / 9 / 32 | 0 / 2 / 39 |
| An action, beside its own mission before it (94) | 0 / 90 / 4 | 2 / 56 / 36 | 0 / 43 / 51 |
| Any two objectives of a repository, no date (315 pairs) | 0 / 222 / 93 | 0 / 23 / 292 | 0 / 9 / 306 |

- **Read one by one,** the 9 unsures of the second row were 1 right, 2 arguable and 6 wrong (by "only", "whether"); the
  2 left are 1 right and 1 wrong. Of the two *same* of the third row, whose line was cut at one place, one was the same
  task sent again and one was another task. The two known doubles, in their real words, are unsure (D1 and D4).
- **The price** is in the third row: 15 actions are no longer brought home, most often for two words in common only.
- **Not measured:** S1 and S3 never decided; the files of old branches are gone, so D2 and D3 had only the
  words. With so few missions, 2 and 3 are a guess that these counts do not contradict.

## Named values

| Name | Value | Where it comes from |
| --- | --- | --- |
| `words_in_common` (D1) | 3 | Measured, above: 2 stopped 9 launches of 41 |
| `words_with_name` (D1) | 2 | Measured, above: enough when the name has one of them |
| `area_depth` | 2 levels | a default, not measured: `docs/site` and `crates/volee-daemon` are two deep |
| `reworded_within` | 30 minutes | a default, not measured |

## Consequences

- The lists of words, pairs and areas grow by one case at a time, each with its row.
- Two repositories are two missions, unless one launch names both. A doubtful launch waits, at night too.
- How often unsure comes is counted at each version ([the measure](../../../journeys/MEASURE.md)).

## Alternatives considered

- **Ask a model:** it costs what the rule saves, and cannot be tested. **A score with a threshold:** nobody can
  say why 0.61 joins; a fact can be read and argued with.
- **Leave out the frequent words, by a count:** too few missions to count on. **Join when unsure:** two works in
  one branch. **Open when unsure, and say so:** case 2 passed through it. **A setting:** the person decided
  that there is none. **An option that forces it:** an agent would pass it.

# The words around the demo

For the opening and for the demo that plays while the page scrolls. The six texts beside it
are in [home.en.md](home.en.md) and [home.fr.md](home.fr.md), first section. The screen of the
demo stays in English, in both languages: it is the program's.

## The bubble of the opening

The red bird is `search-spike`, the same agent as in steps 1 and 3. Its real question, on the
screen, is `Which search index should I try first?`. The bubble is a drawing, not the screen:
it is translated.

| Where | English | Français |
| --- | --- | --- |
| In the bubble | Which index to try? | Quel index essayer ? |
| Under it, or on hover | search-spike waits for you | search-spike vous attend |
| For a screen reader | A red bird, the agent search-spike, has stopped to ask you: which index to try? | Un oiseau rouge, l'agent search-spike, s'est arrêté pour vous demander : quel index essayer ? |

## The commands of the playback

| Command | English | Français |
| --- | --- | --- |
| Take the keyboard | Try it yourself | Essayer vous-même |
| Give it back | Back to the tour | Reprendre la visite |
| Leave the demo | Skip the demo | Passer la démo |
| Once more, at the end | See it again | Revoir |
| Said while it plays | Scroll to go on | Faites défiler pour continuer |
| Said once the keyboard is taken | You have the keyboard. Tab leaves the screen. | Vous avez le clavier. Tab sort de l'écran. |
| Said under the screen | Invented agents: nothing runs, nothing is sent. | Agents inventés : rien ne tourne, rien n'est envoyé. |

## Step 2: a conversation with refunds-web

Three scenes, all on the screen, so all in English. They agree with the card of `refunds-web`:
repository `web`, 1 commit, three files (`src/orders/RefundButton.tsx`,
`src/orders/OrderPage.tsx`, `src/orders/RefundButton.test.tsx`), `+71 −5`, and with its opinion,
which is already waiting. **None of them changes the words on the button**: the opinion is about
them. `npm test` needs no permission: the Journal says that it was allowed.

How to read the scenes: `**bold**` and `` `code` `` are marks of the screen, not to be typed out.
A line that starts with `·` is discreet. The time at the end of a turn is invented.

**Already there, when the conversation opens.** A whole exchange, then what it does now:

```text
> Add the refund button to the order page.

· Read 4 files, edited 3 files, ran 2 shell commands
  npm test
  18 tests passed

  **The button is on the order page, under the total.**
  - It shows only once the order is paid
  - `RefundButton.test.tsx` covers both cases
  - One commit: `5e0d7b3 feat: add the refund button`

  It waits for the refund route, which `refunds-api` is writing.

· ✻ Worked for 2m 41s

· ✶ Tidying `RefundButton.tsx`…
```

**The one that plays by itself:**

```text
> Once an order is refunded, say when, in place of the button.

  I will show the date first, before anything about the button.

· Read 1 file, edited 1 file, ran 1 shell command
  src/orders/RefundButton.tsx  +3 −0
    12     export function RefundButton({ order }: Props) {
    13 +     if (order.refundedOn) {
    14 +       return <p>Refunded on {order.refundedOn}</p>;
    15 +     }
    16       if (!order.paid) return null;
  npm test
  18 tests passed

  **A refunded order now shows its date, and no button.**
  - One file changed, `RefundButton.tsx`, not committed yet
  - No test covers the date yet
  - The words on the button still wait for your opinion

· ✻ Crunched for 19s
```

From then on, its card says `+74 −5`, still 3 files and 1 commit: this change has no commit yet.
Its diff, opened with `d`, has the three new lines. Its turn is over: in volee its card would say
`idle`.

**Two more, that the person can choose:**

| On the button | In French, beside it |
| --- | --- |
| What is left to do? | Que reste-t-il à faire ? |
| Stay out of the cart page. | Ne touche pas à la page du panier. |

```text
> What is left to do?

· Ran 1 shell command

  **Two things, and I can finish neither alone.**
  - The refund route: `refunds-api` is writing it
  - The words on the button: they wait for your opinion

· ✻ Brewed for 8s
```

```text
> Stay out of the cart page.

· Ran 1 shell command
  git diff --stat main
  src/orders/OrderPage.tsx          +9  −5
  src/orders/RefundButton.test.tsx  +24 −0
  src/orders/RefundButton.tsx       +38 −0

  **Understood: I stay in `src/orders`.**
  - I have changed nothing outside it so far

· ✻ Worked for 6s
```

After the scene that plays by itself, the last file of this list says `+41 −0`.

**The line under the prompt**, discreet, the same all along:

```text
web  ·  refunds-web  ·  context 27%
```

**When the person writes something else.** Shown as a note of the page, never as words of the
agent:

| English | Français |
| --- | --- |
| This reply was written in advance: no agent reads you here, and nothing has left this page. In volee, your words go to refunds-web itself, which reads them at its next step. | Cette réponse était déjà écrite : aucun agent ne vous lit ici, et rien n'a quitté cette page. Dans volee, vos mots vont à refunds-web lui-même, qui les lit à sa prochaine étape. |

## The guided mission "Talk to an agent"

First of four. The key that stops writing is not the same here: a browser keeps `ctrl+q` for
itself, and the last step says so.

| | English | Français |
| --- | --- | --- |
| Name | Talk to an agent | Parler à un agent |
| 1 | Select **refunds-web**, then press `↵`. | Choisissez **refunds-web**, puis appuyez sur `↵`. |
| Why | It is at work and does not wait for you: you can open any agent when you like. | Il travaille et ne vous attend pas : vous ouvrez n'importe quel agent quand vous voulez. |
| 2 | Press `i`. | Appuyez sur `i`. |
| Why | Before that, nothing you type reaches it. The last line says who receives your keys. | Avant cela, rien de ce que vous tapez ne lui parvient. La dernière ligne dit qui reçoit vos touches. |
| 3 | Choose a request, or write yours, then press `↵`. | Choisissez une demande, ou écrivez la vôtre, puis appuyez sur `↵`. |
| Why | It goes to this agent, and to no other. | Elle va à cet agent, et à aucun autre. |
| 4 | Press `esc`, then `esc` again. | Appuyez sur `esc`, puis encore sur `esc`. |
| Why | The first stops writing, the second goes back to the tree. In volee, `ctrl+q` does the first. | La première arrête d'écrire, la deuxième revient à l'arbre. Dans volee, c'est `ctrl+q` qui fait la première. |
| End | refunds-web does what you asked, and the others did not stop. | refunds-web fait ce que vous avez demandé, et les autres ne se sont pas arrêtés. |
| End, after words of your own | In volee, refunds-web would now be at work on it. | Dans volee, refunds-web serait en train de s'en occuper. |

## The guided mission "Answer a question"

Second of four. Messages is the overview, and answering there is a shortcut: the text says that
the conversation of the agent does it too. In the demo only Messages answers.

| | English | Français |
| --- | --- | --- |
| Name | Answer a question | Répondre à une question |
| 1 | Press `M`. | Appuyez sur `M`. |
| Why | Messages gathers all that waits for you, so that nothing gets lost. | Messages réunit tout ce qui vous attend, pour que rien ne se perde. |
| 2 | Press `n` until **search-spike** is in front of you. | Appuyez sur `n` jusqu'à voir **search-spike**. |
| Why | `n` goes to the next one that waits. The one you skip comes back. | `n` passe au suivant qui attend. Celui que vous passez revient. |
| 3 | Choose `1` or `2`. | Choisissez `1` ou `2`. |
| Why | A digit only chooses. Nothing has left yet. | Un chiffre choisit seulement. Rien n'est encore parti. |
| 4 | Press `↵` to send it. | Appuyez sur `↵` pour envoyer. |
| Why | It leaves after five seconds: `u` takes it back until then. | La réponse part après cinq secondes : d'ici là, `u` la reprend. |
| End | search-spike goes back to work. In volee, you could also have answered in its conversation. | search-spike se remet au travail. Dans volee, vous auriez aussi pu répondre dans sa conversation. |

## Around the missions

Two lines change:

| | English | Français |
| --- | --- | --- |
| Title | Four things to try | Quatre missions à essayer |
| Once all are done | You have seen the loop: talk, answer, refuse, read, merge. | Vous avez vu la boucle : parler, répondre, refuser, relire, fusionner. |

In "Read, then merge", since `o` opens the result and `m` opens the work first:

| | English | Français |
| --- | --- | --- |
| Why, after `o` | Its result opens: what it did, and what it left open. | Son résultat s'ouvre : ce qui est fait, et ce qui reste. |
| After the diff | Press `m`. The whole work opens, with its risk. | Appuyez sur `m`. Le travail entier s'ouvre, avec son risque. |
| Then | Press `m` again. volee asks first, and shows the exact commit it would merge. | Appuyez encore sur `m`. volee demande avant, et montre le commit exact qu'il fusionnerait. |

## The menu at the top

"How it works" is no longer a section of the home page. Its place in the top menu goes to the
demo.

| Now | English | Français |
| --- | --- | --- |
| How it works, Comment ça marche | See it work | Voyez-le à l'œuvre |

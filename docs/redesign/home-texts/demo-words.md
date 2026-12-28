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

**Already there, when the conversation opens:**

```text
> Add the refund button to the order page.

  The button is on the order page, in one commit. It waits for the refund
  route. I go on with the order page.
```

**The one that plays by itself:**

```text
> Once an order is refunded, say when, in place of the button.

  I will show the date when there is one, before anything else in the button.

  Edit  src/orders/RefundButton.tsx  +3 −0
      export function RefundButton({ order }: Props) {
    +   if (order.refundedOn) {
    +     return <p>Refunded on {order.refundedOn}</p>;
    +   }
        if (!order.paid) return null;

  Run   npm test
        18 tests passed

  A refunded order now shows its date, and no button. The words on the
  button still wait for your opinion.
```

From then on, its card says `+74 −5`, still 3 files and 1 commit: this change has no commit yet.
Its diff, opened with `d`, has the three new lines.

**Two more, that the person can choose:**

| On the button | In French, beside it |
| --- | --- |
| What is left to do? | Que reste-t-il à faire ? |
| Stay out of the cart page. | Ne touche pas à la page du panier. |

```text
> What is left to do?

  Two things. The button waits for the refund route, which refunds-api is
  writing. And its words wait for your opinion.
```

```text
> Stay out of the cart page.

  Understood. Let me check what I have changed so far.

  Run   git diff --stat main
        src/orders/OrderPage.tsx          +9  −5
        src/orders/RefundButton.test.tsx  +24 −0
        src/orders/RefundButton.tsx       +38 −0

  Nothing outside src/orders, and I will keep it that way.
```

After the scene that plays by itself, the last line of this list says `+41 −0`.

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
| Why | Its conversation opens here: no terminal to look for. | Sa conversation s'ouvre ici : pas de terminal à chercher. |
| 2 | Press `i`. | Appuyez sur `i`. |
| Why | Before that, nothing you type reaches it. The last line says who receives your keys. | Avant cela, rien de ce que vous tapez ne lui parvient. La dernière ligne dit qui reçoit vos touches. |
| 3 | Choose a request, or write yours, then press `↵`. | Choisissez une demande, ou écrivez la vôtre, puis appuyez sur `↵`. |
| Why | It goes to this agent, and to no other. | Elle va à cet agent, et à aucun autre. |
| 4 | Press `esc`, then `esc` again. | Appuyez sur `esc`, puis encore sur `esc`. |
| Why | The first stops writing, the second goes back to the tree. In volee, `ctrl+q` does the first. | La première arrête d'écrire, la deuxième revient à l'arbre. Dans volee, c'est `ctrl+q` qui fait la première. |
| End | refunds-web does what you asked, and the others did not stop. | refunds-web fait ce que vous avez demandé, et les autres ne se sont pas arrêtés. |

Around it, two lines change:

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

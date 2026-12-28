# Notes on "Who does what", on the home page

The text is in [home.en.md](home.en.md) and [home.fr.md](home.fr.md), right after "One mission, one
branch". The captions of the drawing are in `../home/words.en.json` and `words.fr.json` (`who.*`).
Proofs in [proofs.md](proofs.md), "The roles, on the home page".

The agents are those of the demo: `lead`, `refunds`, `refunds-api`, `refunds-web`.

## What the scroll can play

One step at a time, each one still readable when nothing moves:

| Step | What moves |
| --- | --- |
| 1 | The sentence goes from you to `lead` |
| 2 | `refunds` appears under `lead`, then the two workers under `refunds`, each with its part |
| 3 | The two workers work at the same time. Nothing else moves |
| 4 | A short report goes up from each worker to `refunds`, then one from `refunds` to `lead` |
| 5 | Two results reach you, one from `api` and one from `web`: you merge each one |

The permission of the last line, `make migrate`, goes from `refunds-api` straight to you, past
`refunds` and `lead`.

# The roles, on the home page

In French: [home-roles.fr.md](home-roles.fr.md).

**Its place:** a section of its own, right after "One mission, one branch". It is in a file apart
because `../home/build.mjs` reads the sections of `home.en.md` and `home.fr.md` by their order: one
more `##` there would shift all those that follow. Whoever adds the section to the page moves these
texts in the two files, and adds its key to the list.

The agents are those of the demo: `lead`, `refunds`, `refunds-api`, `refunds-web`. Proofs in
[proofs.md](proofs.md), "The roles, on the home page".

## Who does what

**Roles are optional.** One agent alone works very well. They help with a bigger task: "add refunds
to the site and to the API".

1. **You ask**, in one sentence, to the lead.
2. **It is shared out.** The lead opens a mission. Its coordinator, `refunds`, makes two parts.
3. **It gets done.** `refunds-api` and `refunds-web` write the code, side by side.
4. **The news comes up.** volee tells each agent when one below it stops.
5. **You merge**, once you have read.

A permission comes straight to you. And you can open any of them, at any time, to talk to it.
[The roles](roles.md)

## The captions

| Who | On the drawing | Caption |
| --- | --- | --- |
| You | A person, at the top | You ask, and you decide |
| The lead | `lead` | It hands out the work |
| The coordinator | `refunds` | It runs one mission |
| The workers | `refunds-api`, `refunds-web` | They write the code |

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

## What changes in "One mission, one branch"

The new section presents the coordinator. The last sentence of the first paragraph goes, and the
second paragraph opens with it:

> For something larger, `space`, `a`, `m` shares it between several agents. However many they are, a
> mission has **one branch per repository**.

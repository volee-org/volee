---
title: How we measured
description: The figures behind the good practice of volee, where they come from, what they cannot say, and the results that go against volee.
---

[Good practice](../guides/good-practice.md) rests on figures. This page says where they come from, how far they can be
trusted, and what they say against volee. **It is one measure, of one person, on one project.** It proves nothing for you
yet.

## What was read

The conversations Claude Code kept for the repository of volee itself, from 21 November to 29 December 2026.

| What was counted | How many |
| --- | --- |
| Days with activity | 18 |
| Main sessions | 183 |
| Subagents | 432 |
| Requests to a model | 44,623 |
| People | 1 |
| Projects | 1 |

Only numbers were read: the count of tokens of each request, its time, its model, and what opened each turn. No text of a
conversation was read. Which session was a lead, a coordinator or a worker ([each is an agent](../guides/roles.md)) comes from volee's own records: 1 lead, 17
coordinators and 74 workers, and 91 sessions with no role recorded.

These sessions are of one kind. One model made 60 % of the requests. Claude Code compacted each conversation at about
367,000 tokens. Every write to the cache was kept for one hour.

## Public prices, used as weights

A request holds four kinds of tokens: read from the cache, written to the cache, plain input and output. To add them up,
each kind is weighed by its public list price, read on 29 December 2026. So a dollar on this page is a unit, not a bill:
on a subscription nobody pays it, and the usage counts against a quota.

One ratio carries most of the results: what writing a token to the cache costs against reading it. By the price list it
was 20, 40 or 80, by the size of the model. If a quota weighs tokens otherwise than the price list does, every ratio here
moves with it.

## What the figures say

| What was seen | The figure | Counted on |
| --- | --- | --- |
| Where the price goes | 48 % written to the cache, 35 % read from it, 16 % output | 44,623 requests |
| The price of a request follows the size of its conversation | a straight line | 35,000 requests |
| After a rest, the whole conversation is written again | 0.7 % of the requests up to 55 minutes, 78 % at 60 to 65 minutes, all of them after | 37,000 requests |
| A wake that finds the cache cold | its first request cost 28 times that of a warm wake | 234 cold wakes, 5,018 warm |
| A message from another agent that wakes one at rest | 45 % of what the main sessions cost | 5,252 wakes |
| A change of model in a conversation | the conversation was written again each time; one change cost what 38 ordinary requests cost | 15 changes |
| A hold of 5 minutes on those messages | 52 % of the wakes would have joined another | 5,252 wakes |
| The size from which a fresh conversation costs less | 250,000 tokens, or 120,000 once the cache is cold | 129 to 169 sessions |

The last line is a computation, not a trial: a measured price put in a formula. Its true place is between 150,000 and
300,000 tokens, and it moves with what the fresh conversation must read again, which nothing measures beforehand.

So every size volee uses is a default, and may change from one version to the next.

## What goes against volee

- **A coordinator costs a lot.** With one worker, it was 43 % of what the whole mission cost (6 missions, from 32 to
  89 %). With two or three workers, about a quarter (8 missions, from 13 to 52 %). A wake cost the same at a coordinator
  and at a lead, so a coordinator does not pay for itself in tokens. What it brings otherwise is in no figure.
- **The messages between agents are the largest share.** Reports and answers are how volee makes agents work together,
  and they are 45 % of the price. In 29 % of the wakes, the agent said a few words and did nothing.
- **Holding reports may gain little.** Between 1.3 % and 12 % of everything. The figures cannot say where in between,
  because they do not say which messages could have waited.
- **Claude Code already does much of it.** Its own compaction holds a conversation between about 160,000 and 367,000
  tokens, so 50 requests cost the same late in a session as early. And a rest of 5 to 60 minutes cost nothing more than a
  rest of 10 seconds.
- **No limit on the number of agents was found.** The price per agent rose up to 4 or 5 at once, then stayed flat. The
  advice of three to five is neither confirmed nor contradicted.
- **Two counts do not agree.** A second count, by another hand on the same conversations, includes the rests of a day and
  finds lower sizes for a fresh conversation: about 110,000 to 150,000 tokens. And a sentence about the
  first one was wrong for a while: the 43 % above is a share of the mission, which is about 70 to 75 % on top of what the
  worker costs.
- **volee itself cost more.** While agents work, volee 0.32.0 took about twice the processor that 0.31.0 took: a whole
  core against half of one, with 40 agents. Version 0.33.0 repaired it, and takes 40 % to 57 % less than 0.31.0.
- **Three trials with real agents did not pass as hoped.** A coordinator started by volee alone did not start once in
  three. An agent handed over to another mission delivered by itself once in three. A fresh lead told to read its summary
  in a file answered twice without opening it. This is why volee asks first for these in this version, and why the
  summary is now inside the instructions of the fresh lead.

## What is not measured

- **Quality.** Nothing says whether a fresh conversation works as well as the one it replaces, whether a report that
  waited left somebody waiting, or whether a coordinator made the work better. No size was checked by doing the thing.
- **Anybody else.** One person, one project, one way of working, mostly one model.
- **Another account.** Where the cache lives five minutes and not one hour, every "55 minutes" becomes 4.
- **A quota.** No conversation carries one, and how a quota weighs each kind of token is not published.
- **What a message was.** A report, a question and an answer look the same in the figures.
- **The lead.** There was one. Every figure about a lead is one session.
- **Large missions.** One mission had five workers, none had more.
- **What Claude Code spends outside a conversation.** Its own totals are 3 to 4 % above the requests it logs.

## The fuller comparison

It is not made yet. This section holds no figure until it is.

## Next

[How volee is tested](how-volee-is-tested.md): what is tried before a version comes out.

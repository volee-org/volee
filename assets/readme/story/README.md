# The story film: candidates

One work, from its launch to its merge, in one take: made by [`docs/films/story.mjs`](../../../docs/films/story.mjs)
with volee 0.34.0. The agent is played from a script ([`docs/films/story.py`](../../../docs/films/story.py)): no
model is called. Every screen is one that volee drew, and the band above it is added afterwards.

This page is a trial: it shows each candidate the way GitHub draws it, beside text of the size of a README. The
README itself does not use them yet.

## GIF, English

![The story of one work in volee, in seven steps: launch, the agent works, it asks and you answer, its work is finished, you read the change, you write a remark on a line, it corrects and you merge.](story.en.gif)

## Animated WebP, English

![The same film, as an animated WebP.](story.en.webp)

## GIF, French

![Le même film, avec la bande en français.](story.fr.gif)

## The same steps, in words

1. **Launch a work**: `space`, `a`, `w`, your sentence, `tab`, `→` to choose the project, `↵`. volee shows the
   command it will run, then runs it. Once you have a lead, you say the same sentence to it and it opens the
   mission: both give the same mission.
2. **The agent works**: `esc` leaves its conversation, which volee opens after a launch. Its card says what it is
   doing.
3. **It asks, you answer**: `M`, then `1` and `↵`.
4. **Its work is finished**: `esc`, then `R` opens To review.
5. **Read the change**: `d`, then `tab` from file to file.
6. **Write a remark on a line**: `j` to the line, `c`, your remark, `↵`, then `d`, `↵` and `↵` to send it.
7. **It corrects, you merge**: `esc`, `R`, then `m`, `m` and `y`.

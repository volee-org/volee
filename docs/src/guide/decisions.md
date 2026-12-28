# Decisions and finished work

## A permission or a question

A held request of the selected agent opens a panel at the bottom that shows it; `o`
opens the whole of it. **No key decides during the first half second** a
request is under the cursor, so a key already on its way answers nothing.

On a permission:

| Key | Effect |
| --- | --- |
| `y` | Allow once. When the command is not whole on screen, the first `y` only opens it |
| `a` | Allow, with the first rule Claude Code suggests, so it does not ask again |
| `n` | Deny |
| `r` | Deny, with a reason the model reads |
| `t` | Leave it to the agent's terminal |

On a question (Claude Code's `AskUserQuestion`), the arrows or `1` to `9`
choose, `space` ticks when several answers are allowed, `↵` sends, and the last
line, **Other answer**, takes free text (`ctrl+u` clears it). Claude Code shows
its own question in the agent's terminal at the same time: answer wherever you
see it first, and the other one closes. `t` leaves it to the terminal. A
connection written by an earlier volee holds a question for ten minutes with
nothing in the terminal; volee offers to update it when it starts.

If you answer in the agent's terminal first, the request leaves volee. Questions
asked with [`ask_human`](../reference/mcp.md) appear among them and wait without
limit. What becomes of a question volee can no longer hold, and of an agent that waits
without asking one, is in [the interface](interface.md#a-question-volee-no-longer-holds).

## For you

`3` opens Messages on what waits for you: a line for each request on the left,
and the whole of the chosen one on the right, with **what each answer does**. The
effect of a command comes from volee's own reading of it, and it says that it does
not know when it does not. The effect of an answer to a question is what the agent
wrote about it; when it wrote nothing, nothing is said.

| Key | Effect |
| --- | --- |
| `1` to `9` | Give that answer, and go to the next request |
| `u` | Take the last answer back, during three seconds |
| `i` | Answer in your own words. Where only the agent's terminal can take them, its conversation opens and you write there |
| `x` | The agent does not wait for you: only where volee guessed it from its text, or once its session ended. The line says so, and `2` does it too where no answer is left to give |
| `j` `k`, `J` `K` | Move; scroll a long request |
| `l` | [What the agents wrote to one another](interface.md#between-agents) |

- During the three seconds the answer has not left: **the agent still waits**, and
  the line says so. A refusal leaves at once, and so does an answer to a request
  about to end. Going to another screen, opening an editor in this terminal, or
  [quitting](interface.md#what-you-did-right-before-quitting), sends what waits.
  Words you typed for an answer that did not leave are given back to you.
- What you type as a request arrives never answers it. The next part of a question
  counts as one that arrives.
- A request that is not whole on the screen is not answered: `J` goes down to its
  end. On a very small screen, only what an agent says of its command is cut to a
  line, and `o` opens the whole request. A question, a command, and what an answer
  does, are never cut.
- A question whose time ran out stays there. It is answered the same way, unless
  only the agent's terminal can still take the answer: the line then opens it.
- `y`, `a`, `n`, `r`, `t` and the keys of finished work below do here what they do
  everywhere.
- What you settled in the last day is folded at the end; `↵` shows it.

## Finished work

Finished work stays to read (Messages, under what waits for you) until you merge it or tidy
its worktree, whether its agent still runs or not: ending the agent (`space a k`) does
not make it disappear. Work of an ended agent that reached its base through
another branch, such as a release, leaves the list within a few minutes, once
volee can prove it. An agent that ended with nothing to read is hidden, and
`.` lists it as `ended`.

Some released work cannot be proven, for example when a file it added was
renamed before the release. Its line stays. Once you have checked it, remove its
worktree yourself, from the main checkout:

```sh
git -C <worktree> status --ignored   # ignored files would be lost: look at them
git worktree remove <worktree>       # the branch and its commits stay
```

`git worktree remove` refuses while something is not committed, but it deletes
the files git ignores without a word: build output, and also local settings or a
`.env`. Look at them first.

`o` on a finished agent opens the work:

| Section | Holds |
| --- | --- |
| Summary | The agent's closing words, and one line of the change |
| Risk | The level and its reasons |
| AI review | The findings of `/code-review`, an opinion |
| Left open | What the agent says it did not do, and what volee noticed: unfinished plan steps, a failed last test run, code changed with no test run, uncommitted changes |
| Files | Each file, lines added and removed, and whether tests were touched |
| Commits | The commits of the branch |
| Plan | The agent's task list or plan, or else the steps you asked for, labelled as such |

Git is the truth for what changed. The transcript only adds why and how; when
it cannot be read, the screen shows what git and the hooks know.

| Key | Effect |
| --- | --- |
| `d` | The diff, in a [popup](interface.md#the-diff) |
| `r` | Ask for the AI review |
| `f` | Write a fix request |
| `m`, then `y` | Merge: on the open work `m` asks at once; from a Messages line the first `m` opens the work (and says so), the next one asks |
| `R` | Raise the risk by hand one level (low, medium, high), then back to the rules' own; kept until the next commit |
| `e`, `E` | Open the selected file, or the whole worktree, in your editor |
| `↵` | View the agent |
| `j` `k`, `esc` | Move, scroll; close |

## Merge

A repository whose `origin` is on GitHub gets its pull request merged through
`gh` (a draft is marked ready; the method is
[`repos.<name>.merge`](configuration.md#repos), else the first one the
repository allows). Any other gets a merge commit into the base in the main
checkout, which must have the base checked out and be clean.

The merge is of the commit you read: it is refused if the branch moved since. A
[guessed base](configuration.md#the-base-branch) is said in the confirmation.
Nothing is forced, no branch is deleted, and a merge that git or GitHub cannot
show afterwards is reported as failed.

**Automatic merge** happens only when your [rules](../reference/rules.md) say
so for a low risk change, in a repository you listed in `auto_merge_repos`, and never
while something asked of its mission has no result (`volee done`). The Journal says it was
a rule.

## Asking for a fix

`f` opens the request, prefilled with the important findings of the review;
edit it and send it. A live session receives it on its messaging socket; a
stopped one is resumed in the background with it. volee says **delivered** only
when the agent took it, and otherwise **not delivered**, with the text to copy.

Claude Code shows a live session the message as coming from another session,
which volee cannot change: a model may hesitate over a request that contradicts
its task. Nothing is ever typed into the agent's terminal.

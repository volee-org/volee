---
title: Rules
description: How volee decides how much care a change needs, and how to change that with a file.
---

When an agent finishes, volee says how risky its change is: low, medium or high. From that come the
model and the number of reviewers, and whether a merge may happen without you. Built-in rules decide.
You can change them with a file, in Lua, a small language made for settings.

Here is one for a shop, where payments and sign-in always ask for care:

```lua
return {
  sensitive_paths = { "src/payments/**", "src/auth/**" },
  size = { medium_lines = 150, high_lines = 600 },
}
```

## Two files

| File | For whom |
| --- | --- |
| `<project>/.volee/rules.lua` | Everyone who works on this project. It is committed with it |
| `~/.config/volee/rules.lua` | You, on all your projects |

Both can be left out, and volee reads them again when they change. The built-in rules come first, then
the file of the project, then yours:

- a value replaces the one before;
- `size` and `review` are changed one line at a time;
- a list replaces the whole list before it. An empty list clears it;
- `editors` adds to the list. The same name replaces.

A project's file is written by someone else. [What it cannot do](#the-file-of-a-project)

## The settings

| Name | What it is | Default |
| --- | --- | --- |
| `sensitive_paths` | Files that make a change high risk | none |
| `migration_paths` | Changes of a database: high risk | `**/migrations/**`, `**/migrate/**` |
| `dependency_paths` | Medium risk at least | `package.json`, `Cargo.toml`, their lock files, and those of Python, Go, PHP and Ruby |
| `size` | The sizes from which a change is medium or high | below |
| `review` | The model and the number of reviewers | below |
| `auto_merge` | `true`: a low risk change may merge by itself, in the projects you list | `false` |
| `auto_merge_repos` | [Those projects](#merge-by-itself). In your own file only | none |
| `trust_repo_rules` | Trusts the file of every project. In your own file only | `false` |
| `trusted_repos` | Trusts the file of these projects. In your own file only | none |
| `editors` | [Your editors](#editors). In your own file only | none |
| `held_question_timeout` | How long a question waits, for a connection older than volee 0.20 | `"10m"` |

In a path, `*` stays in one folder, `**` goes through several, and `?` is one character. A name
without `/`, such as `Cargo.lock`, is found anywhere. A `/` at the end means all that is inside.

### size

| Name | What it is | Default |
| --- | --- | --- |
| `medium_lines` | Lines added and removed, from which a change is medium | `200` |
| `high_lines` | From which it is high | `800` |
| `medium_files` | Files changed, from which it is medium | `10` |
| `high_files` | From which it is high | `30` |
| `untested_lines` | From which it is medium when no test changed | `50` |

### review

| Name | What it is | Default |
| --- | --- | --- |
| `model` | The model that reviews finished work, by itself or when you press `r` | `"haiku"` |
| `reviewers` | How many. `0`: no review | `1` |
| `high_reviewers` | How many when the risk is high | `2` |

### Editors

```lua
editors = {
  { name = "nvim", kind = "terminal", cmd = "nvim +{line} {file}" },
  { name = "code", kind = "external", cmd = "code -g {file}:{line}" },
}
```

| Name | What it is |
| --- | --- |
| `name` | The name you choose it by |
| `kind` | `"terminal"`, or `"external"` for one with its own window |
| `cmd` | The command. `{file}`, `{line}`, `{dir}` and `{repo}` are filled in |

If [`config.lua`](settings.md#editors) has a list of editors, that one is used.

## Write a rule of your own

When a table is not enough, write a function. Each can be left out.

| Function | What it gives back |
| --- | --- |
| `risk(change)` | `"low"`, `"medium"` or `"high"`, then a list of reasons if you like |
| `review(change, risk, reasons)` | `{ model = "sonnet", reviewers = 2 }` |
| `auto_merge(change, risk, reasons)` | `true` or `false`, then a reason |
| `finished(facts)` | `true` when the work is finished |

This one lets documentation be low risk, and asks for care when a database changes without a test:

```lua
return {
  risk = function(change)
    if volee.touches(change, "docs/**") and change.file_count == 1 then
      return "low", { "documentation only" }
    end
    if change.migrations and not change.tests_touched then
      return "high", { "the database changes, and no test does" }
    end
    return volee.default.risk(change)
  end,
}
```

### What a change holds

| Field | What it is |
| --- | --- |
| `repo` | The project |
| `branch` | The branch of the work |
| `base` | The branch it goes back to |
| `files` | A list. Each has `path`, `added` and `removed` |
| `added`, `removed` | Lines added, lines removed |
| `lines` | The two together |
| `file_count` | How many files |
| `commits` | How many commits the base does not have |
| `tests_touched` | Whether a test changed |
| `migrations` | Whether a database changes |
| `agent` | Who did it, such as `claude` |
| `developer` | Who looks at it |

### What `finished` receives

| Field | What it is |
| --- | --- |
| `stopped_last` | The agent stopped after the last thing it did |
| `busy` | It works, or waits for an answer |
| `commits` | How many commits the base does not have |
| `unique_commits` | Of those, how many bring something the base does not have |
| `merged` | The work is already in the base |

With no function of yours, work is finished when the agent is not busy, stopped last, and has at
least one commit that brings something the base does not have.

### What you can call

| Helper | What it does |
| --- | --- |
| `volee.api` | The version of these helpers: `1` |
| `volee.glob(pattern, path)` | Says whether a path matches |
| `volee.touches(change, patterns)` | The first file that matches, or nothing |
| `volee.settings()` | The settings, once all the files are read |
| `volee.default.risk(change)` | The answer of the built-in rule, with its reasons |
| `volee.default.review(risk)` | The same, for the review |
| `volee.default.auto_merge(risk)` | The same, for the merge |

Your file also receives what the files before it said, with `local base = ...` on its first line.

A rule only decides: it cannot read a file, start a program or reach the network. Of Lua, it has
`table`, `string`, `utf8`, `math`, and `os.time`, `os.clock` and `os.date`. One that takes more than
half a second, 10 million steps or 16 MB of memory is stopped.

## Merge by itself

volee never merges without you, unless you ask for it twice, in **your own** file: with a rule, and
with the list of the projects where it may.

```lua
return {
  auto_merge_repos = { "~/code/docs" },
  auto_merge = function(change, risk)
    return risk == "low", "low risk, in the documentation"
  end,
}
```

- Name each project by its own folder, not by the copy of an agent.
- **A high risk change never merges by itself**, whatever the rule says.
- Nothing merges on a base that volee [guessed](settings.md#the-base-branch).
- It is judged when the agent has finished, and the Journal gives your reason.
- **It needs the checks of the pull request.** It is refused when a check fails or cannot be read, and waits while
  they run. Passing checks are read twice, a minute apart, and the Journal says once that it waits. Right after a
  push, volee waits two minutes before it says that a project has no checks.
- **In a project that [declares a check](signs.md#the-proof-of-a-work)**, only what is `tested on this result`
  merges.
- **[Good practice](../guides/good-practice.md#the-automatic-merge) decides per project.** A project of this list
  merges as before until you choose something for `auto_merge` in that project.

A check listed for the first time more than a minute after the others passed is not waited for, unless your code
host requires it: it is a known limit.

To stop it for a project, take it off the list. The merge itself is [the one you do with
`m`](../guides/read-and-merge.md#merge).

## The file of a project

A project's file is code that came with the project. volee does not trust it, and decides twice: with
it and without it.

- Of the two risks, the **higher** is kept. A project can raise the risk, never lower it.
- It can never let a merge happen by itself.
- Its `editors` are ignored: an editor is a command run on your machine.
- The rest applies: the sizes, the model of the review and the number of reviewers. **A project can so
  turn off its own review.** Its changes then reach you without the opinion of an AI.

To trust one, say it in your own file:

```lua
return {
  trusted_repos = { "~/code/shop" },
}
```

`trust_repo_rules = true` trusts them all. In both cases, its editors are still ignored, and it still
cannot add itself to `auto_merge_repos`.

## When a file is wrong

volee takes the careful side: every change is high risk, nothing merges by itself, and two reviewers
read at least. The screen gives the file and the line. A function that fails does the same for its own
answer only, except `finished`, where the built-in rule answers.

A name volee does not know is a warning.

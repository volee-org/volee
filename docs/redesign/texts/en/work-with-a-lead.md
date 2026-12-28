<!-- Part of page 10 of plan.md: only what a lead may do. The rest of the page waits
     for 0.30.0. Facts: section 6 of facts.md. True of 0.27.0. -->

# Work with a lead

> **TO BE WRITTEN WITH 0.30.0**: starting one, talking to it, following its missions.

## What a lead may do in your place

A lead is a session you put in charge of others. You need none.

| | You | A lead | Any other agent |
| --- | --- | --- | --- |
| Allow a command | Yes | No | No |
| Answer another agent's question | Yes | Only if you turn it on, and only for agents under it | No |
| Merge | Yes | Work under it. Not if its last tests failed, nor while the checks of its pull request fail or still run | No |
| End an agent whose work is delivered, and put its copy away | Yes | One under it | Only the coordinator of its mission |
| Close a mission | Yes | One under it, or that no other lead has | No |
| Start an agent | Yes | Yes | **Yes** |
| Start a lead | Yes | Yes | No |

**A lead is told to merge, or to close, only when you ask it to.** volee cannot check
that you did: it writes down who merged.

**If you let it answer questions, its yes counts as yours**, for a publication too. It
is off until you write `lead = { answers = true }` in `~/.config/volee/config.lua`. It
never answers a permission.

**Any agent can start another one**, and that spends your quota. No setting prevents it
today.

You are not held to the lead's rules: volee shows you a failing check, and lets you
merge.

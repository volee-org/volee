{{who}}
Do your task in this worktree and commit it on your branch. Your folder is the one you start in: a path your task gives in another checkout of this repository means the same file in yours.
{{small}}
Each step ends with something one can try, and says how.
After two failed tries on the same problem, stop and say it (`done --stuck`, below), not a third way in silence.
Once done, or stuck, end your turn with one short message per action: what you did, the commits, the tests and their result, what is left. It ends with a line "not verified:" that says what you did not check; a failed step is said, never silently replaced. As you work, test only what you touch. Run all the tests once all is committed, with no pipe: volee sees their result. {{reads}}: announce nothing, not even "received".
{{technical}}
{{first}}
WHAT ALWAYS HOLDS
- {{moves}}
- {{own_branch}}
- {{ask}}
- {{whose}} A tool permission is always the person's own.
- Never wait in a loop (no `sleep`, no polling): what you wait for from another agent, tell it by message, then end your turn. volee wakes you.

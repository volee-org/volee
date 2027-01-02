/* Every word the demo shows, and the invented team it shows them about.
   The screen speaks English, as the program does. Source: the screens of volee
   0.34.0 (`volee demo`, as published). When a word changes
   there, it changes here and nowhere else. `{x}` is filled in by the engine. */
export const WORDS = {
  head: {
    badge: ' VOLEE ', one: '◉ 1 waits for you', many: '◉ {n} wait for you', few: '◉ {n} wait', nobody: '✓ nothing waits for you',
    read: '✓ {n} to review', opinion1: '◐ 1 opinion', yours: 'your opinion', opinions: '◐ {n} opinions', work: '{n} at work', missions: '{n} missions',
    demo: 'DEMO · invented agents · nothing runs, nothing is sent · tab leaves the screen', demoShort: 'DEMO · invented agents',
  },
  rail: { title: 'RAIL', keys: ' ? keys ', LEADS: 'LEADS', MISSIONS: 'MISSIONS', OWN: 'ON THEIR OWN' },
  status: { permission: 'permission', question: 'question', working: 'working', finished: 'finished', result: 'to read', idle: 'idle', merged: 'merged' },
  glyph: { permission: '◉', question: '◉', working: '●', finished: '✓', result: '✓', idle: '○', merged: '✓' },
  role: { lead: 'lead', mission: 'mission', worker: 'worker', own: 'on its own' },
  facts: { repo: 'repo', branch: 'branch', changes: 'changes', mission: 'mission', role: 'role', model: 'model', ctx: 'ctx', where: 'where', terminal: 'a terminal' },
  panel: { answer: 'M answer', read: 'R review', open: '↵ open', diff: 'd diff', detail: 'o detail', did: 'Mission: {about}', merged: 'merged → main' },
  view: { tree: 'Tree', list: 'List', all: 'all', waits: 'waits for you', work: 'at work', read: 'finished', opinion: 'opinion', repo: 'repo…', mission: 'mission…', none: ['The filter shows nobody.', 'esc shows everybody'] },
  tree: {
    card: { zoom: '+ zoom', answer: 'M answer', open: '↵ open', settings: 'S settings', result: 'o result', detail: 'o detail' },
    LEAD: '◆ LEAD ', MISSION: '▣ MISSION ', noLead: 'Without a lead', own: 'On their own', nWaits: '{n} waits', nWork: '{n} working', failed: 'failed, exit 2', failedShort: 'failed',
    lead: 'missions {m}  workers {w}', above: '▴ {n} more', below: '▾ {n} more', waits: ' · {n} waits', merged: 'merged → main {tip}',
    notes: ['A mission is one line while one agent does it: + shows its actions.', 'docs-fix is finished: press R to read what it did.'],
  },
  list: { NAME: 'NAME', ROLE: 'ROLE', STATE: 'STATE', SINCE: 'SINCE', REPOSITORY: 'REPOSITORY', BRANCH: 'BRANCH', MODEL: 'MODEL', CTX: 'CTX', CHANGES: 'CHANGES' },
  foot: {
    modes: { tree: ' DEMO ', list: ' DEMO ', merged: ' SEE ', messages: ' MESSAGES ', review: ' TO REVIEW ', journal: ' JOURNAL ', worktrees: ' WORKTREES ', history: ' HISTORY ', work: ' REVIEW ', result: ' RESULT ', merge: ' CONFIRM ', window: ' REVIEW ', end: ' REVIEW ', rkeys: ' REVIEW ', explain: ' EXPLANATION ', keys: ' KEYS ', menu: ' MENU ', view: ' NORMAL ', insert: ' INSERT ', write: ' INSERT ', birds: ' BIRDS ' },
    open: '↵ open', toList: 'v list', toTree: 'v tree', filter: '/ filter', messages: 'M Messages', toReview: 'R To review', journal: 'J Journal', worktrees: 'W Worktrees', history: 'H History', settings: ', settings', menu: '␣ menu', keys: '? keys', leave: 'tab leave',
    back: 'esc back to the tree', close: 'esc close', birds: 'any key brings volee back', review: 'esc back   ? help', result: 'esc later   ? help', write: '↵ send   esc keep it', fix: '↵ send   esc back', confirm: 'y yes   esc no', anyKey: 'any key closes', end: '↵ does what is chosen   1-3 choose   esc not yet',
    window: '] [ next, previous change   space read   t tree   d end the review   a the explanation   ? keys   esc close', windowSmall: '] [ change   space read   d end   a explain',
    explainAsk: '↵ ask   1-3 choose   esc back to the diff', explainThere: 'j k place   ↵ go to it   h l text, parts, flow   a ask again', explainRuns: 'esc back to the diff',
    leaves: '◷ answer to {name} leaves in {s} s', undo: 'u undo',
    view: 'reading {name}: your keys are volee’s', insert: 'writing to {name}: every key goes to it',
  },
  box: {
    name: 'Messages', journal: 'J Journal', worktrees: 'W Worktrees', messages: 'M Messages', review: 'R To review', history: 'H History', close: 'esc close',
    forYou: 'For you', between: 'Between agents', other: 'tab the other part', toAnswer: '{n} to answer', opinion: '{n} opinion', opinions: '{n} opinions', toRead: 'R {n} to review',
    groups: { ask: 'TO ANSWER', opinion: 'YOUR OPINION', read: 'TO READ', done: 'ANSWERED' },
    of: '{role} of {mission}',
    permission: 'asks you a permission', question: 'asks you a question', asksOpinion: 'asks your opinion, and goes on', finished: 'has finished', result: 'has a result to read',
    wants: 'It wants to run this command:',
    allow: 'Allow, this time only', deny: 'Deny', always: 'Allow, and do not ask again', alwaysWhat: '{rule}',
    terminal: 'Answer it in its own terminal', terminalWhat: 'Its terminal asks it already. volee sends nothing, and holds it no more.',
    denyWords: 'deny it, and say why in your own words', ownWords: 'answer in your own words', write: 'write to it',
    finishedAbout: 'It has finished: {about}',
    merge: 'Merge it', mergeWhat: 'Its work opens first: there, m asks, then merges into main.', change: 'Read the change', changeWhat: 'It opens here. Nothing changes.',
    fix: 'Ask for a correction', fixWhat: 'You write what is wrong, on the next screen.', result1: 'Read the result', result1What: 'It opens here.',
    came: 'This just came: read it first.', choose: 'Choose with ↓ or a digit: nothing leaves without ↵.', chooseShort: 'Nothing leaves without ↵.', send: ' ↵ Send ', does: ' ↵ {what} ', waitsFor: 'It waits for {what}.', onlyThere: 'Its own terminal asks, and only it can take the answer.', openIt: 'Open it', asideWords: 'set aside, nothing was sent', asideHead: 'goes on without an answer', nothing: 'nothing waits', chosen: '“{label}”',
    leaves: 'your answer leaves', yours: 'Your answer: “{label}”', bar: 'leaves in {s} s', next: ' ↵ Next ', nobody: 'Nothing else waits for you.',
    arrived: 'It arrived.', final: 'It cannot be taken back any more. To change your mind, write to it: o.', has: 'has your answer',
    field: 'Your words:', fieldFoot: 'Your words leave with ↵, and wait five seconds first.',
    answeredAll: 'You have answered everything.', works: ['No agent works now.', '1 agent works.', '{n} agents work.'],
    empty: ['Nobody waits for you.', '', 'You can look away: this window fills when an agent needs you.'],
    keys: {
      choose: '↑↓ 1-{n} choose', send: '↵ send', merge: '↵ read, then merge', read: '↵ open', talk1: '↵ open', fix: '↵ write', write: 'i write', undo: 'u undo', next: 'n next, it comes back', talk: 'o its conversation', part: 'tab between agents', see: 'e see what it shows', aside: 'x set aside',
      on: '↵ go on', changes: 'd changes', sendWords: '↵ send your answer', backWords: 'esc back to the answers', nextShort: 'n next',
    },
  },
  effect: {
    low: 'It only reads.',
    rm: 'It deletes "{what}", with all that is inside. Nothing brings it back.',
  },
  work: {
    title: '▸ {state} · {name} · {branch} → main',
    summary: 'SUMMARY', risk: 'RISK {level}', review: 'AI REVIEW · an opinion, never a gate', reviewNone: 'not asked yet (r asks)', reviewRuns: 'running…', reviewDone: 'done · small',
    open: 'LEFT OPEN', files: 'FILES {n} · +{a} −{d} · {tests}', commits: 'COMMITS', plan: 'PLAN', next: 'NEXT',
    keys: { diff: 'd diff', review: 'r review', fix: 'f fix', merge: 'm merge', edit: 'e/E edit  K risk', view: '↵ view', write: 'w write', close: 'esc close' },
  },
  /* What came of an action, over what can come next: `o` on a mission that finished. */
  result: { title: '▸ {name} · {n}', none: 'Nothing was changed.', next: 'NEXT', same: 'same agent', other: 'Something else...', close: 'Close the mission', kept: 'says first what stays and what goes', free: 'nothing was written, nothing is lost',
    choose: '1-{n} choose', talk: 'o conversation', diff: 'd diff', merge: 'm merge', review: 'r review', write: 'w write to it', later: 'esc later' },
  merge: { title: 'merge {branch} into main? ({name})', how: 'a merge commit on this machine · tip {tip} · risk {level}', found: 'The review found {n} thing(s). It is an opinion, not a gate.', keep: 'No branch is deleted. The journal records the result.', yes: 'y merge', no: 'esc cancel', done: 'Merged {name} into main.', doneTitle: 'merge', ok: 'esc close' },
  diff: { title: 'diff · {name} · against main', close: 'q closes it', small: '   every key goes to the diff ', last: 'end of the diff', more: 'more below' },
  /* To review: the finished work, which holds nobody up. */
  review: { name: 'To review', sum: '{n} to review · finished work holds nobody up', sumShort: '{n} to review', none: ['Nothing to review.', '', 'Finished work comes here. It holds nobody up: you read it when you like.'], group: 'FINISHED · {n} · nobody waits for an answer', groupShort: 'FINISHED · {n}',
    finished: 'Its work is finished', said: 'said what came of an action', has: '✓ has finished', row: '{name} · +{add} −{del} · {files}',
    asked: 'ASKED', askedBy: 'you, 2 h ago · your words', askedMore: 'the first sentence of {n} lines · v the whole request, as it was written',
    done: 'DONE', doneBy: 'what {name} said in its last report · its word, not a proof', doneMore: 'the start of what it said · o its conversation',
    know: 'TO KNOW', knowBy: 'what volee checked itself', facts: ['check', 'size', 'your reading', 'start with'], reading: '{n} of {all} files read', parts1: '1 part', parts: '{n} parts',
    foot: 'One place to read: ↵ opens the review window, as d does. The review is ended there, with d.',
    resultAsk: 'Finished, nobody waits for an answer: it said what came of « {did} ». Read it, keep it for later, or say you saw it.',
    choices: [['Read the result', 'It opens here.'], ['Keep it for later', 'It stays in this list.'], ['Seen: put it away', 'It leaves this list and the counts. The mission keeps the result.']],
    resultFoot: '↵ opens its changes, as d does. A digit chooses what to do with it.', own: 'write to it', does: ' ↵ {what} ',
    keys: '↵ read   m merge   f fix   z later   i write   o talk   a explain   ↑↓ next', resultKeys: '1-3 choose   ↑↓ next work   ↵ changes   i write   o its conversation', smallKeys: '↵ read   m merge   f fix   a explain',
    later: 'Kept for later: {name} stays in To review.', seen: 'Put away: {name} leaves To review. The mission keeps the result.', approved: 'Nothing to report: {name} leaves To review. volee keeps that you approved {tip}.' },
  /* The review window: the files on the left, the change beside. */
  window: { title: 'Review', head: '{name} · {role} · {repo} · {branch} → main · {commits} · +{add} −{del}', headShort: '{name} · +{add} −{del}', asked: 'ASKED', done: 'DONE', know: 'TO KNOW', by: 'you, 2 h ago · your words', says: '{name} says: {said}', checked: 'volee checked: {check}', noReport: 'it has not reported yet', noCheck: 'volee knows no check for this work',
    toRead: '{n} files to read', toRead1: '1 file to read', read: ' · {n} read', explain: 'a the explanation', end: 'd end the review', tree: 't tree', files: 'FILES', order: 'in reading order', of: 'file {i} of {n} · change {c} of {m}', ofShort: 'file {i}/{n} · chg {c}/{m}',
    smallKeys: 'a explain  d end  t tree', smallTree: '↑↓ choose  ↵ opens it  t back', last: 'end of this file · ] the next change', rest: 'The rest of this diff is not in the demo.',
    endTitle: 'End the review of {name}', youRead: 'You read {n} of {all} files.', notRead: '{n} are not read, and that holds nothing:', allRead: 'Every file is read.',
    ends: [['Nothing to report', 'The work leaves To review. volee keeps that you approved {tip}, and brings the work back if the branch moves.'], ['Nothing to report, and merge', 'The same, then the merge of {branch} into main is asked once more, as m asks today.'], ['Send my remarks', 'You wrote none: c writes one on a line, C on the whole change.']],
    endKeys: '↵ does what is chosen   1-3 choose   esc not yet', noRemarks: 'You wrote no remark, so nothing is sent: in volee, c writes one on a line.', notFinished: '{name} is still at work: its review ends once it has finished.',
    keysTitle: 'keys of the review', anyKey: 'any key closes', dim: 'Greyed: in volee, not in this demo.',
    keyRows: [['] [', 'the next change, the one before; goes on in the next file'], ['↑ ↓  j k', 'one line; in the tree, one file'], ['g G', 'the first line, the last'], ['t', 'the tree: ↑ ↓ choose a file, ↵ opens it, t comes back'], ['space', 'mark the file read; again takes the mark away'], ['d', 'end the review: nothing to report, merge, or your remarks'], ['a', 'the explanation of the AI: it asks first, and says the cost'], ['esc  q', 'close'],
      ['tab  ⇧tab', 'the next file, the one before: here tab leaves the screen', 1], ['T  u  w', 'plain tree; side by side; what changed since', 1], ['c  C  s', 'a remark on a line, on the change; send them', 1], ['v  r  D', 'the whole request; the AI review; your diff tool', 1]] },
  /* The explanation: asked first, with its price, then a text and its diagrams. */
  explain: { title: 'Explanation', back: 'esc back to the diff', none: 'No explanation of this change yet. Nothing was asked, nothing was spent.', setting: 'Your setting: only on a key · , changes when it is written',
    ask: 'ASK THE REVIEW SESSION', askMore: 'the price is said before, nothing leaves before ↵',
    choices: [['The explanation and the review, in one pass', 'remarks at their line, then what changes and why · about 35 s · about 180,000 tokens read, 7,000 written'], ['The explanation alone', 'what changes, why, what to look at first, a path if it helps · about 30 s · about 45,000 tokens read, 5,000 written'], ['The review alone', 'remarks at their line · about 20 s · about 90,000 tokens read, 3,500 written']],
    from: 'from the last 32 sessions of this machine', cost: 'The time first, then the tokens, which count in your quota: a few cents at most as an equivalent. A read-only session: it reads the change at {tip} and writes nothing in the repository. What it writes is kept for this commit: opening it again costs nothing.',
    lang: 'It will be written in English · , to change it', askKeys: ['↵ ask for both', '↵ ask for the explanation', '↵ ask for the review'], askRest: '1-3 choose   esc back to the diff',
    runs: 'The review session reads the change at {tip}…', demo: 'This is a demo: no session runs and nothing is spent. The explanation was written in advance.',
    head: 'AI explanation · an opinion · of {tip} · 41 s · 52,000 tokens read', head2: 'in English: a guess, not yet chosen in volee · names of the code as they are',
    what: 'WHAT CHANGES', why: 'WHY', look: 'LOOK AT FIRST', lookMore: '↵ opens this line in the code', not: 'NOT IN IT', text: 'the text', partsTab: 'The parts touched',
    textKeys: 'j k a place   ↵ go to it   l the diagrams   a ask again', drawKeys: 'h the text   l the next one   y copy as Mermaid text',
    parts: 'THE PARTS TOUCHED', partsBy: 'drawn by volee from git and the manifests · no model · exact', legend: ['━━ touched   ─▶ depends on', '+ − ~ → added, removed, changed, renamed'], files: '{n} files  +{a} −{d}', files0: '0 files', depends: 'depends on',
    pathBy: 'AI drawing · an opinion', found: '{n} of {all} links found in the code at {tip}', lost: ' · {n} not found, drawn dotted', one: 'one path, of {n} parts touched', missing: '✗ not found',
    pathNote: 'volee opened each file at {tip} and looked for the name on that line. A drawing whose links all exist can still leave out the one that matters: it is an opinion, and it gates nothing.',
    noReview: 'The AI review is not in this demo: 1 or 2 shows the explanation.', again: 'It is kept for this commit: asking again would spend again. Not in this demo.', copy: 'y copies the drawing as Mermaid text in volee: nothing is copied here.' },
  journal: { name: 'Journal', count: '{n} entries', you: 'you', keys: 'j k choose   g G ends' },
  history: { name: 'History', count: '{n} closed missions', by: '{repo} · {tag} · by {who} · closed by {closer}', keys: 'j k choose   g G ends' },
  worktrees: { name: 'Worktrees', count: '{n} worktrees · {c} can go', go: 'can go: merged into main', main: 'it is the main checkout', inIt: 'an agent is in it', used: 'in it: {who}', ahead: 'its work is not in main', keys: 'j k choose   g G ends' },
  view1: { state: '{glyph} {state}', where: '·  {role}  ·  repo {repo}  ·  branch {branch}', note: 'In volee this is the agent’s own screen, live. Here no agent reads what you write.', under: '{repo}  ·  {branch}  ·  context {ctx}%',
    /* The keys on the bottom edge. In volee ctrl+q stops writing, and esc goes to the agent. */
    keys: 'i write   j k scroll back   d diff   esc back to volee   ? all keys', writing: '↵ send   esc stop writing   esc again closes', small: 'i write   d diff   esc back   ? keys',
    real: 'ctrl+q stop writing   esc interrupts the agent   ctrl+q again closes', busy: 'Working…', whose: 'your keys are volee’s', whoseWriting: 'every key goes to it' },
  write: { title: 'write to {name}', fix: 'ask {name} for a fix', fixWhat: 'Sent as your own request, to the session itself, never typed into its terminal.', keys: '↵ send  ^u clear  esc keep it', fixKeys: '↵ send   ^u clear   esc cancel', sent: 'Sent to {name}.' },
  keys: {
    title: 'keys', close: 'esc close', dim: 'Greyed: in volee, not in this demo.',
    rows: [
      ['EVERYWHERE'],
      ['↑↓←→ hjkl', 'move, along the links'], ['↵  i', 'read the agent here; write to it'], ['o  d', 'open: its request, work or card; its changes'],
      ['M  R', 'Messages: who waits. To review: finished work'], ['J  W  H', 'Journal, Worktrees, History: open, close'], ['n  N', 'who waits for you: the next, the one before'], ['v', 'tree or list'], ['b', 'the birds; any key comes back'], ['g G', 'first, last'],
      ['A PERMISSION OR A QUESTION'],
      ['↑↓ 1-9', 'in Messages: choose an answer'], ['↵  i', 'send what is chosen; answer in your own words'], ['u', 'take the last answer back, for 5 seconds'], ['e  x', 'an opinion: see it, set it aside'],
      ['FINISHED WORK'],
      ['R ↑↓ a', 'To review: choose a work; a explains it'], ['d ↵ z', 'the review window (inside: ? its keys); z later'], ['f m', 'ask for a fix; merge (y confirms)'],
      ['NOT IN THIS DEMO', 1],
      ['+ - 0  .  /', 'zoom; show ended; filter by a word', 1], ['p w L A x', 'in your multiplexer; write; link; resume; not waiting', 1], ['S  ,', 'the settings of the agent; those of volee', 1], ['␣ a …', 'start and close missions, end an agent', 1],
    ],
  },
  menu: {
    title: '␣ leader',
    rows: [['a', 'agents…', 'lead, mission, link, end', 1], ['o', 'open', 'everything volee knows of it'], ['u', 'interface…', 'theme, sound, setup, demo', 1], [',', 'settings', 'of volee: who decides, sound (also ,)', 1], ['S', 'its settings', 'of the selected agent (also S)', 1], ['k', 'keys', 'every key of this screen (also ?)'],
      ['M', 'Messages', 'who waits for you, and answering'], ['R', 'To review', 'the finished work, one line each'], ['J', 'Journal', 'what happened, the newest first'], ['W', 'Worktrees', 'what each one weighs, and tidying'], ['H', 'History', 'the closed missions, and their result'], ['v', 'tree or list', 'the same agents, as a list'], ['/', 'filter', 'who the tree shows (also /)', 1], ['q', 'quit', 'the daemon keeps running', 1]],
  },
  /* What the last line says. */
  said: {
    early: 'keys wait: this just changed', escFirst: 'A window is open: esc closes it first.', inWindow: '{key} does nothing in the review: ? lists its keys.', inExplain: '{key} does nothing here: h l change the page, esc goes back to the diff.', endKeys: '{key} ends nothing: a digit chooses, ↵ does it, esc is not yet.', lastChange: 'It is the last change: d ends the review.', firstChange: 'It is the first change.', tab: 'In volee, tab is the next file. Here it leaves the screen: ] goes on in the next file.', noExplain: 'Nothing is asked yet: ↵ asks, esc goes back to the diff.', yesOrNo: '{key} answers nothing here: y confirms, esc cancels.',
    digit: 'No numbered list here. M Messages, R To review, J Journal.', notHere: 'Nothing is answered from here: M opens the request, to read it first.', readFirst: 'Reading the work first: press m again to merge it.', noDigit: 'There is no answer {n}: the last one is {last}.', nothing: 'Nothing waits for you.', noReview: 'There is nothing to review.',
    chooseFirst: 'Nothing is chosen: ↓ or a digit first. ↵ alone sends nothing.', answered: 'It is answered: ↵ goes on, u takes it back while it waits.', late: 'No answer waits to leave: one that left is not taken back.',
    back: 'Taken back: nothing left for {name}. Your choice is still there.', arrived: 'Your answer reached {name}.', noDiff: '{name} has changed nothing against main.', mergedDiff: '{name} is merged into main: nothing is left to review.',
    notMerge: '{name} has no finished work to read.', isMerged: 'The work of {name} is merged.', aside: 'Set aside. Nothing is sent to {name}, which goes on.', notAside: 'It is stopped until you answer: a question is not set aside.', notAsideRead: 'It does not wait for you: it leaves this list once it is read.', letter: '{key} answers nothing here: a digit or ↓ chooses, ↵ sends.', noRule: 'Claude Code suggests no rule here: 1 allows it once.', iDenies: 'i denies it, and says why in your own words.', noLast: 'volee has none of its last messages: o opens its conversation.', see: 'In volee, this opens the page or the file it shows.', empty: 'Nothing is written yet: esc goes back to the answers.',
    ended: 'You are at the tree: tab leaves the screen.', here: '{key} is a key of volee, not of this demo: {what}.', unknown: '{key} does nothing here: ? lists the keys.', reviewed: 'The review is there: an opinion, not a gate.',
  },
  /* Keys of the program that the demo leaves out, and what they do there. */
  absent: {
    '+': 'it zooms on a card', '-': 'it shows the tree from farther away', '0': 'it lets volee choose the size of the tree', '.': 'it shows the subagents that ended', '/': 'it filters by a word', 'p': 'it opens the agent in your multiplexer', 'w': 'it writes to the agent',
    'L': 'it links a session to a mission', 'A': 'it resumes the agents that were cut', ',': 'it opens the settings of volee', 'S': 'it opens the settings of the agent', 'x': 'it says that the agent does not wait for you', '!': 'it answers an advice', 'U': 'it lets a held action go', 'O': 'it shows what the agent launched', ']': 'it goes to the next lead', '[': 'it goes to the lead before', 'Z': 'it ignores a project', 'P': 'it lists the projects', 'z': 'it takes a project back', 'q': 'it quits volee, and the agents go on',
    '1': 'it starts the next action of the mission', '2': 'it starts the next action of the mission', '3': 'it starts the next action of the mission',
    'E': 'it opens your editor', 'e': 'it opens your editor', 'K': 'it changes the risk of the work', 's': 'it sorts the list', 'c': 'it closes the mission, or shows the last messages of the agent', 'a': 'it asks for another action',
  },
  /* The same, in To review and in the review window. */
  absentReview: { 'x': 'it says you saw the work, and puts it away', 'v': 'it shows the whole request, as it was written', 'r': 'it asks for the AI review', 'c': 'it shows the last messages of the agent' },
  absentWindow: { 'T': 'it shows every file by its path', 'u': 'it puts the old and the new side by side', 'c': 'it writes a remark on this line', 'C': 'it writes a remark on the whole change', 's': 'it sends every remark as one fix request', 'D': 'it opens your own diff tool', 'v': 'it shows the whole request, the report and the commits', 'r': 'it asks for the AI review', 'w': 'it shows only what changed since your approval', 'y': 'it copies the drawing as Mermaid text', 'enter': 'it shows a folded file' },
  journalKinds: { allow: 'allow', deny: 'deny', answer: 'answer', merge: 'merge', finished: 'finished', fix: 'fix', terminal: 'terminal', opinion: 'opinion', approve: 'approve' },
  did: { allowed: 'Allowed: {what}', always: 'Always allowed: {what}', denied: 'Denied: {what}', answered: 'Answered: {what}', terminal: 'Left to the terminal: {what}', opinion: 'Gave your opinion: {what}', aside: 'Set aside: {what}', asked: 'Asked {name}: {what}', goesOn: 'Goes on with: {what}', other: 'Looking for another way', fixing: 'Reading the fix request', approved: 'Read {name}: nothing to report, at {tip}.' },
};

/* The team of `volee demo` 0.34.0. `min` is an age in minutes. Added here: the
   opinion of refunds-web, the command search-spike asks for once it has its answer,
   and a work of its own for each finished mission: in the program the review window
   shows one invented change for all of them. */
export const TEAM = {
  selected: 'refunds-api',
  agents: [
    { id: 'lead', role: 'lead', repo: 'api', branch: 'main', model: 'Opus 5.5', status: 'working', min: 24, ctx: 31, coat: 'mauve', task: 'Ship the refunds, and fix the broken links in the docs.', note: 'Ships the refunds and tidies the docs', doing: 'Waits for the report of the refunds mission' },
    { id: 'refunds', role: 'mission', parent: 'lead', repo: 'api, web', branch: 'refunds', model: 'Sonnet 5.5', status: 'working', min: 17, ctx: 22, coat: 'green', scarf: 'pink', task: 'Let a customer be refunded from the order page', doing: 'Reading what the workers reported' },
    { id: 'refunds-api', role: 'worker', parent: 'refunds', mission: 'refunds', repo: 'api', branch: 'refunds-api', model: 'Sonnet 5.5', status: 'permission', min: 2, ctx: 48, add: 184, del: 12, ahead: 2, files: 6, coat: 'peach', scarf: 'pink', task: 'Add the refunds table and its endpoint.', doing: 'Bash: make migrate',
      drones: [['◎', '◉', 'monitor', 'watch the migration', 1], ['▷', '▶', 'bash', 'Run all the tests', 2], ['◇', '◆', 'Explore', 'how orders are paid', 3], ['▫', '▪', '', 'gate.sh', 40], ['✗', '✗', 'bash', 'Check the style of the code', 1, 'failed']],
      ask: { kind: 'permission', command: 'make migrate', why: 'Apply the refunds table to the local database', rule: 'make *' } },
    { id: 'refunds-web', role: 'worker', parent: 'refunds', mission: 'refunds', repo: 'web', branch: 'refunds-web', model: 'Sonnet 5.5', status: 'working', min: 6, ctx: 27, add: 71, del: 5, ahead: 1, files: 3, coat: 'yellow', scarf: 'pink', task: 'Add the refund button to the order page.', note: 'Adds a refund button to the order page', doing: 'Edit: src/orders/RefundButton.tsx',
      opinion: { about: 'The words of the button', ask: 'Which words do you prefer on the refund button?', look: 'src/orders/RefundButton.tsx', min: 5, options: [['Refund this order', 'It says what it acts on'], ['Give the money back', 'Plainer, and longer']] } },
    { id: 'docs-fix', role: 'mission', parent: 'lead', one: true, repo: 'docs', branch: 'docs-fix', model: 'Haiku 4.5', status: 'finished', min: 9, ctx: 14, add: 15, del: 12, ahead: 1, files: 2, coat: 'sky', scarf: 'peach', task: 'Fix the dead links of the guide', doing: '', about: 'Fix the dead links of the guide', did: 'Fix the dead links of the guide' },
    { id: 'slow-cart', role: 'mission', repo: 'web', branch: 'mission/slow-cart', model: 'Opus 5.5', status: 'result', min: 7, ctx: 14, next: '3 next', progress: '1 done · 3 next', coat: 'pink', scarf: 'teal', one: true, task: 'Why is the cart slow?', doing: '', about: 'Why is the cart slow?', did: 'Find why the cart is slow' },
    { id: 'web-1.4.1', title: 'web 1.4.1', role: 'mission', repo: 'web', branch: 'mission/web-1.4.1', model: 'Opus 5.5', status: 'result', min: 12, ctx: 14, progress: '2 done', add: 62, del: 18, ahead: 2, files: 5, coat: 'lavender', scarf: 'yellow', one: true, task: 'Fixes after 1.4.0', doing: '', about: 'Fixes after 1.4.0', did: 'The menu stays open on a phone' },
    { id: 'notes', role: 'own', repo: 'docs', branch: 'main', model: 'Haiku 4.5', status: 'idle', min: 52, ctx: 12, coat: 'peach', task: 'What did we decide about the release notes?', doing: '' },
    { id: 'search-spike', role: 'own', repo: 'api', branch: 'search', model: 'Opus 5.5', status: 'question', min: 4, ctx: 18, coat: 'green', task: 'Try a search index on the orders.', doing: 'Which search index should I try first?',
      ask: { kind: 'question', ask: 'Which search index should I try first?', options: [['The database’s own', 'Nothing new to run'], ['A search server', 'Faster, one more service']] },
      then: { kind: 'permission', command: 'rm -rf data', why: 'Start again with an empty index', deletes: 'data' } },
  ],
  work: {
    'docs-fix': { n: 1, says: ['The links of the getting started page and of the install page work again.', 'The link checker ran and passed. The old blog has no replacement: its link is left as it was.'], summary: 'Fixed the broken links of the getting started page and of the install page.', risk: 'low', reasons: ['only documentation files changed'], left: ['The old blog has no replacement: its link is left as it was.'], tests: 'The link checker ran and passed.', files: [['M', 'guide/getting-started.md', 12, 9, 'DOCUMENTATION'], ['M', 'guide/install.md', 3, 3, 'DOCUMENTATION']], commits: ['8c1f2ab docs: fix the dead links'], asked: 'Fix the dead links of the guide.', lines: 4, report: 'The links of the getting started page and of the install page work again. Left open: the old blog has no replacement.', check: '✓ tested on this result: the link checker passed, at 8c1f2ab', parts: 1, plan: ['✓ find the dead links', '✓ point them at the pages that replaced them', '✓ run the link checker'], tip: '8c1f2ab',
      finding: 'low  guide/install.md:14  The new link points at the page, not at the section it used to name.' },
    'slow-cart': { n: 1, says: ['The cart asks for each product alone: 41 requests for 40 lines.', 'One request with all the ids answers in 60 ms instead of 2.1 s.'], next: ['Ask for the products in one request', 'Do the same for the order page', 'Rename the two cart files'] },
    'web-1.4.1': { n: 2, says: ['A tap outside closes the menu.', 'The total of the cart leaves out the refunded lines.'], summary: 'The menu closes on a tap outside, and the total of the cart leaves out the refunded lines.', risk: 'medium', reasons: ['the total of the cart is computed in another way'], left: ['The account menu still closes only on its button.'], tests: 'npm test ran: 64 passed.', plan: ['✓ leave refunded lines out of the total', '✓ close the menu on a tap outside', '✓ run the tests'], asked: 'Fix what came back after 1.4.0: the menu stays open on a phone, and the total counts refunded lines.', lines: 7, report: 'The menu closes on a tap outside, and the total leaves out the refunded lines. Both have a test. Left open: the account menu.', check: '✓ tested on this result: npm test, 64 passed, at 3b7e9d2', parts: 2, tip: '3b7e9d2', commits: ['a41c07e fix: leave refunded lines out of the total', '3b7e9d2 fix: close the menu on a tap outside'],
      files: [['M', 'src/cart/total.test.ts', 12, 4, 'TESTS'], ['M', 'src/menu/Menu.test.tsx', 7, 7, 'TESTS'], ['M', 'src/cart/total.ts', 4, 1, 'CODE'], ['M', 'src/menu/Menu.tsx', 21, 6, 'CODE'], ['A', 'src/menu/useOutsideTap.ts', 18, 0, 'CODE']] },
  },
  diff: {
    'docs-fix': ['@ guide/getting-started.md:5', ' ## Install', '-Follow the [install page](../old/setup.html).', '+Follow the [install page](install.md).', '-The [requirements](../old/setup.html#needs) are short.', '+The [requirements](install.md#what-you-need) are short.', '-The [configuration](../old/config.html) comes next.', '+The [configuration](configuration.md) comes next.', '  ', ' ## Your first agent', '-See [starting an agent](../old/start.html#first).', '+See [starting an agent](agents.md#start-one).', '-Its [states](../old/states.html) have names.', '+Its [states](agents.md#states) have names.', '-To stop it, see [ending](../old/start.html#end).', '+To stop it, see [ending](agents.md#end-one).', '  ', ' ## Later', '-Read [the keys](../old/keys.html).', '+Read [the keys](interface.md#keys).', '-Read [the rules](../old/rules.html).', '+Read [the rules](decisions.md#rules).', '-Ask on [the forum](../old/forum.html).', '+Ask in [the discussions](help.md#ask).', '+Something is missing?', '+', '+See [where to ask](help.md).', '@ guide/install.md:41', ' ## Next', '-Back to [the guide](../old/index.html).', '+Back to [the guide](index.md).', '-Go on with [first steps](../old/start.html).', '+Go on with [first steps](getting-started.md).', '-Remove it: [here](../old/setup.html#remove).', '+Remove it: [here](install.md#remove).'],
    'refunds-api': ['@ migrations/0042_refunds.sql:1', '+create table refunds (', '+  id bigserial primary key,', '+  order_id bigint not null references orders (id),', '+  cents integer not null check (cents > 0),', '+  created_at timestamptz not null default now()', '+);', '@ src/routes.rs:22', '     .route("/orders/:id", get(order))', '+    .route("/orders/:id/refunds", post(refund))', '~The rest of this diff is not in the demo.'],
    'refunds-web': ['@ src/orders/RefundButton.tsx:12', '+export function RefundButton({ order }: Props) {', '+  if (!order.paid) return null;', '+  return <Button onClick={() => refund(order.id)}>Refund this order</Button>;', '+}', '@ src/orders/OrderPage.tsx:18', '     <Total order={order} />', '+    <RefundButton order={order} />', '~The rest of this diff is not in the demo.'],
    'web-1.4.1': ['@ src/cart/total.test.ts:8', ' describe("cartTotal", () => {', '-  it("adds every line", () => {', '-    expect(cartTotal(lines)).toBe(4200);', '-  });', '+  it("adds the lines that are paid", () => {', '+    expect(cartTotal(paid)).toBe(4200);', '+  });', '+', '+  it("leaves out a refunded line", () => {', '+    const lines = [...paid, { cents: 900, refunded: true }];', '+    expect(cartTotal(lines)).toBe(4200);', '+  });', '+', '+  it("is zero when every line is refunded", () => {', '+    expect(cartTotal(paid.map(refund))).toBe(0);', '+  });', '-  it.todo("refunds");', ' });',
      '@ src/menu/Menu.test.tsx:27', ' it("closes on a tap outside", async () => {', '-  render(<Menu />);', '-  await user.click(screen.getByRole("button", { name: "Menu" }));', '-  await user.click(document.body);', '+  render(<Page><Menu /></Page>);', '+  await user.click(screen.getByRole("button", { name: "Menu" }));', '+  await user.click(screen.getByRole("main"));', '   expect(screen.queryByRole("menu")).toBeNull();', ' });', '~The rest of this diff is not in the demo.',
      '@ src/cart/total.ts:5', ' export function cartTotal(lines: Line[]): number {', '-  return lines.reduce(sum, 0);', '+  // A refunded line is still shown in the cart, and counts for nothing.', '+  return lines', '+    .filter((line) => !line.refunded)', '+    .reduce(sum, 0);', ' }',
      '@ src/menu/Menu.tsx:9', ' export function Menu() {', '   const [open, setOpen] = useState(false);', '+  const ref = useRef<HTMLElement>(null);', '+  const close = useCallback(() => setOpen(false), []);', '+  useOutsideTap(ref, close, open);', '  ', '-  return <nav className="menu">', '+  return <nav className="menu" ref={ref}>', '~The rest of this diff is not in the demo.',
      '@ src/menu/useOutsideTap.ts:1', '+import { RefObject, useEffect } from "react";', '+', '+/** Calls `then` when somebody taps outside of `ref`, while `on` is true. */', '+export function useOutsideTap(', '+  ref: RefObject<HTMLElement>,', '+  then: () => void,', '+  on: boolean,', '+) {', '+  useEffect(() => {', '+    if (!on) return;', '+    const tap = (event: PointerEvent) => {', '+      if (!ref.current?.contains(event.target as Node)) then();', '+    };', '+', '+    document.addEventListener("pointerdown", tap);', '+    return () => document.removeEventListener("pointerdown", tap);', '+  }, [ref, then, on]);', '+}'],
  },
  /* What the explanation says of a work: written in advance, as everything here. `links`: from, word, to, where, found. */
  explain: {
    'web-1.4.1': { what: 'On a phone, a tap outside the menu closes it. Menu calls the new hook useOutsideTap, which listens for pointerdown on the document and calls close when the tap is not inside the menu. The total of the cart, cartTotal, leaves out the lines that were refunded.',
      why: 'The request: what came back after 1.4.0. The menu closed only on its own button, so it stayed over the page. The hook is a file of its own, so that the account menu can use it later: it is the decision the agent declared.',
      look: [['src/menu/useOutsideTap.ts:12', 'The button that opens the menu is outside of it too: a tap on it would close the menu, then open it again.'], ['src/cart/total.ts:8', 'A line refunded in part counts for nothing now, and the request spoke of refunded lines only.'], ['src/menu/Menu.test.tsx:30', 'The test taps on the page: nothing tests a tap on the button itself.']],
      not: 'The account menu still closes only on its button, the agent says so itself. closeOnEscape is named in the report and is not in the code.',
      parts: [[{ name: 'layout', path: 'src/layout' }, { name: 'menu', files: 3, add: 46, del: 13, list: ['~ Menu.tsx', '+ useOutsideTap.ts', '~ Menu.test.tsx'] }], [{ name: 'orders', path: 'src/orders' }, { name: 'cart', files: 2, add: 16, del: 5, list: ['~ total.ts', '~ total.test.ts'] }]],
      path: 'The path of a tap', links: [['a tap outside', 'sends', 'pointerdown on document', 'src/menu/useOutsideTap.ts:15', 1], ['useOutsideTap', 'asks', 'ref.current.contains', 'src/menu/useOutsideTap.ts:12', 1], ['useOutsideTap', 'calls', 'close', 'src/menu/Menu.tsx:12', 1], ['close', 'sets', 'open to false', 'src/menu/Menu.tsx:12', 1], ['Menu', 'tells', 'closeOnEscape', 'src/menu/Menu.tsx:24', 0]] },
    'docs-fix': { what: 'The links of two pages of the guide point at the pages that replaced the old site. In getting-started.md, nine links change and three lines are added at the end. In install.md, three links change.',
      why: 'The request: fix the dead links. Each old address is replaced by the page and the section that say the same thing today.',
      look: [['guide/install.md:44', 'The link to remove volee now points at the page, and the old one named a section.'], ['guide/getting-started.md:27', 'Three lines are new and were not asked for: a link to the page where to ask.']],
      not: 'The link to the old blog is left as it was: the agent says it has no replacement.',
      parts: [[null, { name: 'guide', files: 2, add: 15, del: 12, list: ['~ getting-started.md', '~ install.md'] }]] },
  },
  history: [['yesterday', 'checkout-2', 'web, api', 'v1.4.0', 'checkout-2 +2', 'One page to pay, cards and transfers', 'checkout-2, pay-form, pay-api'], ['6 days ago', 'stock-alerts', 'api', '#198', 'stock-alerts +1', 'Mail when a product is back', 'stock-alerts, mail-api']],
  journal: [[9, 'finished', 'docs', 'docs-fix', 'docs-fix left 1 commit.', 'docs-fix'], [26, 'allow', 'web', 'refunds-web', 'Allowed: Bash: npm test'], [63, 'merge', 'api', 'export-csv', 'Merged export-csv into main.']],
  worktrees: [['api', 'main', 0], ['api', 'refunds-api', 2, 'refunds-api'], ['web', 'main', 0], ['web', 'refunds-web', 1, 'refunds-web'], ['web', 'mission/slow-cart', 0, 'slow-cart'], ['web', 'mission/web-1.4.1', 2, 'web 1.4.1'], ['docs', 'main', 0, 'notes'], ['docs', 'docs-fix', 1, 'docs-fix'], ['docs', 'old-links', 0, '', 'go']],
  between: [[22, 'lead', 'refunds', 'The refund button first, then the API', 'Keep the two pull requests apart: the web one can ship behind its flag.'], [15, 'refunds-web', 'refunds', 'The refund button is there, it waits for the route', 'The button is there; the call waits for the route.'], [12, 'docs-fix', 'lead', 'docs-fix has finished', '+15 −12, one commit on docs-fix.'], [6, 'refunds', 'refunds-api', 'Which status for a partial refund?', 'Which status does a partial refund get?'], [4, 'notes', 'old-notes', 'The list of pages', 'Do you still have the list of pages?', 'failed']],
  betweenWords: { title: '{n} messages', lost: ' · {f} not delivered', with: 'with {who}', failed: '✗ not delivered', only: 'Read only: tab in volee, the arrows here, go back to what waits for you.' },
};

/* The guide beside the screen: ours, not the program's. Two languages. */
/* The conversation with refunds-web, from ../home-texts/demo-words.md. A block: what the
   person wrote, what the agent says, a file it changes, a command it runs, or a note of
   this page, which is never said by the agent. */
export const TALK = {
  with: 'refunds-web',
  /* `**` is bold and a backquote the name of a piece of code: signs of the drawing. */
  open: [
    ['you', 'Add the refund button to the order page.'],
    ['tools', 'Read 4 files, edited 3 files, ran 2 shell commands'], ['runs', 'npm test', ['18 tests passed']],
    ['says', '**The button is on the order page, under the total.**\n- It shows only once the order is paid\n- `RefundButton.test.tsx` covers both cases\n- One commit: `5e0d7b3 feat: add the refund button`\n\nIt waits for the refund route, which `refunds-api` is writing.'],
    ['end', 'Worked for 2m 41s'],
  ],
  /* What it does when the conversation opens, until the words of the person arrive. */
  now: 'Tidying `RefundButton.tsx`…',
  /* Each `beat` comes at once, one second after the one before. `busy` is what the moving
     line says meanwhile. */
  scenes: [
    { id: 'date', say: 'Once an order is refunded, say when, in place of the button.', fr: 'Une fois la commande remboursée, dis quand, à la place du bouton.', busy: 'Crunching…', beats: [
      [['says', 'I will show the date first, before anything about the button.']],
      [['tools', 'Read 1 file, edited 1 file'], ['edit', 'src/orders/RefundButton.tsx', '+3 −0', [[12, ' ', 'export function RefundButton({ order }: Props) {'], [13, '+', '  if (order.refundedOn) {'], [14, '+', '    return <p>Refunded on {order.refundedOn}</p>;'], [15, '+', '  }'], [16, ' ', '  if (!order.paid) return null;']]]],
      [['tools', 'Read 1 file, edited 1 file, ran 1 shell command', 'again'], ['runs', 'npm test', ['18 tests passed']]],
      [['says', '**A refunded order now shows its date, and no button.**\n- One file changed, `RefundButton.tsx`, not committed yet\n- No test covers the date yet\n- The words on the button still wait for your opinion'], ['end', 'Crunched for 19s']]] },
    { id: 'left', say: 'What is left to do?', fr: 'Que reste-t-il à faire\u202f?', busy: 'Brewing…', beats: [
      [['tools', 'Ran 1 shell command']],
      [['says', '**Two things, and I can finish neither alone.**\n- The refund route: `refunds-api` is writing it\n- The words on the button: they wait for your opinion'], ['end', 'Brewed for 8s']]] },
    { id: 'cart', say: 'Stay out of the cart page.', fr: 'Ne touche pas à la page du panier.', busy: 'Working…', beats: [
      [['tools', 'Ran 1 shell command'], ['runs', 'git diff --stat main', ['src/orders/OrderPage.tsx          +9  −5', 'src/orders/RefundButton.test.tsx  +24 −0', 'src/orders/RefundButton.tsx       +38 −0']]],
      [['says', '**Understood: I stay in `src/orders`.**\n- I have changed nothing outside it so far'], ['end', 'Worked for 6s']]] },
  ],
  note: { en: 'This reply was written in advance: no agent reads you here, and nothing has left this page. In volee, your words go to {name} itself, which reads them at its next step.', fr: 'Cette réponse était déjà écrite\u00a0: aucun agent ne vous lit ici, et rien n’a quitté cette page. Dans volee, vos mots vont à {name} lui-même, qui les lit à sa prochaine étape.' },
};

export const GUIDE = {
  en: {
    first: 'Press <kbd>esc</kbd> to go back to the tree.', title: 'Four things to try', sub: 'Or explore: the keys of this demo are in ?.', focus: 'Click the screen, or press Tab until it lights up. Then:', start: 'Start', again: 'Do it again', reset: 'Start over', done: 'Done', next: 'The next one', skip: 'Hide the guide', show: 'Show the guide',
    screen: 'The screen of volee, with invented agents', live: 'Live demo', hint: 'The keyboard works inside the screen. Tab leaves it. In Messages, tab changes part, as in volee: press esc first, or shift+tab.', english: 'volee speaks English.', byHand: 'The buttons under the screen are its keys.', pressed: 'Buttons for the keys',
    missions: [
      { name: 'Answer a question', steps: [
        ['Press <kbd>M</kbd>.', 'Messages gathers in one place what waits for your answer, from every agent.'],
        ['Press <kbd>n</kbd> until <b>search-spike</b> is in front of you.', 'n goes to the next one that waits. The one you skip comes back.'],
        ['Choose <kbd>1</kbd> or <kbd>2</kbd>.', 'A digit only chooses. Nothing has left yet.'],
        ['Press <kbd>↵</kbd> to send it.', 'It leaves after five seconds: <kbd>u</kbd> takes it back until then.']],
        end: 'search-spike goes back to work. In volee, you could also have answered in its conversation.' },
      { name: 'Refuse a risky command', steps: [
        ['Press <kbd>M</kbd>, then <kbd>n</kbd> until <b>search-spike</b> is in front of you: it asks for permission.', 'It wants to delete the whole <code>data</code> folder to empty one index.'],
        ['Read the red line, then choose <kbd>2</kbd>, Deny.', 'volee says what the command does when it knows it. It stays silent when it does not.'],
        ['Press <kbd>↵</kbd> to send the refusal.', 'No answer is never a yes: if you do nothing, volee approves nothing.']],
        end: 'The command never ran. search-spike looks for another way.', wrong: 'You allowed it. Nothing is deleted here, but in a real project the folder would be gone.' },
      { name: 'Read, then merge', steps: [
        ['Press <kbd>R</kbd>.', 'To review gathers the finished work. It holds nobody up: you read it when you like.'],
        ['With <b>docs-fix</b> under the cursor, press <kbd>↵</kbd>.', 'The review window opens: the files on the left, the change beside them. What was asked, what the agent says it did and what volee checked stay on top.'],
        ['Read, then press <kbd>d</kbd>.', 'The review ends where it is read. <kbd>]</kbd> goes to the next change, <kbd>space</kbd> marks a file read.'],
        ['Choose <kbd>2</kbd>, Nothing to report, and merge, then press <kbd>↵</kbd>.', 'A file you did not read does not stop the merge: volee only tells you which. It keeps which commit you approved, then asks for the merge once more.'],
        ['Press <kbd>y</kbd>.', 'Here, nothing is merged before your <kbd>y</kbd>.']],
        end: 'Merged. The branch is still there, and <kbd>J</kbd> keeps the trace.' },
      { name: 'Ask for an explanation', steps: [
        ['Press <kbd>R</kbd>, go down to <b>web 1.4.1</b>, then press <kbd>↵</kbd>.', 'Its changes open in the review window: five files this time.'],
        ['Press <kbd>a</kbd>.', 'volee asks first, and says what it would cost in time and in tokens. Nothing leaves before <kbd>↵</kbd>.'],
        ['Choose <kbd>2</kbd>, the explanation alone, then press <kbd>↵</kbd>.', 'In volee, a session that can only read writes it. Here it was written in advance, and nothing is spent.'],
        ['Press <kbd>l</kbd> to see the diagrams, then <kbd>esc</kbd>.', 'volee draws the parts touched from git. The path is an opinion of the AI, and volee checks each link in the code.']],
        end: 'An explanation helps you read. It is an opinion: it approves nothing.' }],
    all: 'You have seen the loop: answer, refuse, read, merge, ask why.',
  },
};

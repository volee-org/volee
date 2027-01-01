/* Every word the demo shows, and the invented team it shows them about.
   The screen speaks English, as the program does. Source: the screens of volee
   0.30.0 (crates/volee-tui: demo, messages, act, draw). When a word changes
   there, it changes here and nowhere else. `{x}` is filled in by the engine. */
export const WORDS = {
  head: {
    badge: ' VOLEE ', one: '◉ 1 waits for you', many: '◉ {n} wait for you', few: '◉ {n} wait', nobody: '✓ nothing waits for you',
    read: '✓ {n} to read', opinion1: '◐ 1 opinion', yours: 'your opinion', opinions: '◐ {n} opinions', work: '{n} at work', missions: '{n} missions',
    demo: 'DEMO · invented agents · nothing runs, nothing is sent · tab leaves the screen', demoShort: 'DEMO · invented agents',
  },
  rail: { title: 'RAIL', keys: ' ? keys ', LEADS: 'LEADS', MISSIONS: 'MISSIONS', OWN: 'ON THEIR OWN' },
  status: { permission: 'permission', question: 'question', working: 'working', finished: 'finished', result: 'to read', idle: 'idle', merged: 'merged' },
  glyph: { permission: '◉', question: '◉', working: '●', finished: '✓', result: '✓', idle: '○', merged: '✓' },
  role: { lead: 'lead', mission: 'mission', worker: 'worker', own: 'on its own' },
  facts: { repo: 'repo', branch: 'branch', changes: 'changes', mission: 'mission', role: 'role', model: 'model', ctx: 'ctx', where: 'where', terminal: 'a terminal' },
  panel: { answer: 'M answer', read: 'M read', open: '↵ open', diff: 'd diff', detail: 'o detail', did: 'Mission: {about}', merged: 'merged → main' },
  view: { tree: 'Tree', list: 'List', all: 'all', waits: 'waits for you', work: 'at work', read: 'to read', opinion: 'opinion', repo: 'repo…', mission: 'mission…', none: ['The filter shows nobody.', 'esc shows everybody'] },
  tree: {
    card: { zoom: '+ zoom', answer: 'M answer', read: 'o read', result: 'o result', detail: 'o detail' },
    lead: 'missions {m}  workers {w}', above: '▴ {n} more', below: '▾ {n} more', waits: ' · {n} waits', merged: 'merged → main {tip}',
    notes: ['A mission is one line while one agent does it: + shows its actions.', 'docs-fix is finished: select it and press o to read it.'],
  },
  list: { NAME: 'NAME', ROLE: 'ROLE', STATE: 'STATE', SINCE: 'SINCE', REPOSITORY: 'REPOSITORY', BRANCH: 'BRANCH', MODEL: 'MODEL', CTX: 'CTX', CHANGES: 'CHANGES' },
  foot: {
    modes: { tree: ' DEMO ', list: ' DEMO ', merged: ' SEE ', messages: ' MESSAGES ', journal: ' JOURNAL ', worktrees: ' WORKTREES ', work: ' REVIEW ', result: ' RESULT ', merge: ' CONFIRM ', diff: ' DIFF ', keys: ' KEYS ', menu: ' MENU ', view: ' NORMAL ', insert: ' INSERT ', write: ' INSERT ', birds: ' BIRDS ' },
    open: '↵ open', toList: 'v list', toTree: 'v tree', filter: '/ filter', messages: 'M Messages', journal: 'J Journal', worktrees: 'W Worktrees', settings: ', settings', menu: '␣ menu', keys: '? keys', leave: 'tab leave',
    back: 'esc back to the tree', close: 'esc close', birds: 'any key brings volee back', review: 'esc back   ? help', result: 'esc later   ? help', write: '↵ send   esc keep it', fix: '↵ send   esc back', confirm: 'y yes   esc no', diff: 'in the diff: every key goes to it',
    leaves: '◷ answer to {name} leaves in {s} s', undo: 'u undo',
    view: 'reading {name}: your keys are volee’s', insert: 'writing to {name}: every key goes to it',
  },
  box: {
    name: 'Messages', journal: 'J Journal', worktrees: 'W Worktrees', messages: 'M Messages', close: 'esc close',
    forYou: 'For you', between: 'Between agents', other: '←→ the other part', toAnswer: '{n} to answer', opinion: '{n} opinion', opinions: '{n} opinions', toRead: '{n} to read',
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
      choose: '↑↓ 1-{n} choose', send: '↵ send', merge: '↵ read, then merge', read: '↵ open', talk1: '↵ open', fix: '↵ write', write: 'i write', undo: 'u undo', next: 'n next, it comes back', talk: 'o its conversation', part: '←→ between agents', see: 'e see what it shows', aside: 'x set aside',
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
    keys: { diff: 'd diff', review: 'r review', fix: 'f fix', merge: 'm merge', edit: 'e/E edit  R risk', view: '↵ view', close: 'esc close' },
  },
  /* What came of an action, over what can come next: `o` on a mission that finished. */
  result: { title: '▸ {name} · {n}', none: 'Nothing was changed.', next: 'NEXT', same: 'same agent', other: 'Something else...', close: 'Close the mission', kept: 'says first what stays and what goes', free: 'nothing was written, nothing is lost',
    choose: '1-{n} choose', talk: 'o conversation', diff: 'd diff', merge: 'm merge', review: 'r review', write: 'w write to it', later: 'esc later' },
  merge: { title: 'merge {branch} into main? ({name})', how: 'a merge commit on this machine · tip {tip} · risk {level}', found: 'The review found {n} thing(s). It is an opinion, not a gate.', keep: 'No branch is deleted. The journal records the result.', yes: 'y merge', no: 'esc cancel', done: 'Merged {name} into main.', doneTitle: 'merge', ok: 'esc close' },
  diff: { title: 'diff · {name} · against main', close: 'q closes it', small: '   every key goes to the diff ', last: 'end of the diff', more: 'more below' },
  journal: { name: 'Journal', count: '{n} entries', you: 'you', keys: 'j k choose   g G ends' },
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
      ['↑↓←→ hjkl', 'move, along the links'], ['↵  i', 'read the agent here; write to it'], ['o  d', 'open: its request, work or card; its diff'],
      ['M  J  W', 'Messages, Journal, Worktrees: open, close'], ['n  N', 'who waits for you: the next, the one before'], ['v', 'tree or list'], ['b', 'the birds; any key comes back'], ['g G', 'first, last'],
      ['A PERMISSION OR A QUESTION'],
      ['↑↓ 1-9', 'in Messages: choose an answer'], ['↵  i', 'send what is chosen; answer in your own words'], ['u', 'take the last answer back, for 5 seconds'], ['e  x', 'an opinion: see it, set it aside'],
      ['FINISHED WORK'],
      ['d r f m', 'diff, review, ask for a fix, merge (y confirms)'],
      ['NOT IN THIS DEMO', 1],
      ['+ - 0  .  /', 'zoom; show ended; filter by a word', 1], ['p w L A', 'in your multiplexer; write; link; resume', 1], ['␣ a …', 'start and close missions, end an agent', 1],
    ],
  },
  menu: {
    title: '␣ leader',
    rows: [['a', 'agents…', 'lead, mission, link, end', 1], ['g', 'git…', 'changes, review, fix, merge', 1], ['o', 'open', 'everything volee knows of it'], ['u', 'interface…', 'theme, sound, setup, demo', 1], ['k', 'keys', 'every key of this screen (also ?)'],
      ['M', 'Messages', 'who waits for you, and answering'], ['J', 'Journal', 'what happened, the newest first'], ['W', 'Worktrees', 'what each one weighs, and tidying'], ['v', 'tree or list', 'the same agents, as a list'], ['/', 'filter', 'who the tree shows', 1]],
  },
  /* What the last line says. */
  said: {
    early: 'keys wait: this just changed', escFirst: 'A window is open: esc closes it first.', inDiff: '{key} went to the diff: q closes it.', yesOrNo: '{key} answers nothing here: y confirms, esc cancels.',
    digit: 'No numbered list here. M Messages, J Journal, W Worktrees.', notHere: 'Nothing is answered from here: M opens the request, to read it first.', readFirst: 'Reading the work first: press m again to merge it.', noDigit: 'There is no answer {n}: the last one is {last}.', nothing: 'Nothing waits for you, and there is nothing to read.',
    chooseFirst: 'Nothing is chosen: ↓ or a digit first. ↵ alone sends nothing.', answered: 'It is answered: ↵ goes on, u takes it back while it waits.', late: 'No answer waits to leave: one that left is not taken back.',
    back: 'Taken back: nothing left for {name}. Your choice is still there.', arrived: 'Your answer reached {name}.', noDiff: '{name} has changed nothing against main.', mergedDiff: '{name} is merged into main: no diff is left.',
    notMerge: '{name} has no finished work to read.', isMerged: 'The work of {name} is merged.', aside: 'Set aside. Nothing is sent to {name}, which goes on.', notAside: 'It is stopped until you answer: a question is not set aside.', notAsideRead: 'It does not wait for you: it leaves this list once it is read.', letter: '{key} answers nothing here: a digit or ↓ chooses, ↵ sends.', noRule: 'Claude Code suggests no rule here: 1 allows it once.', iDenies: 'i denies it, and says why in your own words.', noLast: 'volee has none of its last messages: o opens its conversation.', see: 'In volee, this opens the page or the file it shows.', empty: 'Nothing is written yet: esc goes back to the answers.',
    ended: 'You are at the tree: tab leaves the screen.', here: '{key} is a key of volee, not of this demo: {what}.', unknown: '{key} does nothing here: ? lists the keys.', reviewed: 'The review is there: an opinion, not a gate.',
  },
  /* Keys of the program that the demo leaves out, and what they do there. */
  absent: {
    '+': 'it zooms on a card', '-': 'it shows the tree from farther away', '0': 'it lets volee choose the size of the tree', '.': 'it shows the subagents that ended', '/': 'it filters by a word', 'p': 'it opens the agent in your multiplexer', 'w': 'it writes to the agent',
    'L': 'it links a session to a mission', 'A': 'it resumes the agents that were cut', ',': 'it opens the settings', 'Z': 'it ignores a project', 'P': 'it lists the projects', 'z': 'it takes a project back', 'q': 'it quits volee, and the agents go on',
    '1': 'it starts the next action of the mission', '2': 'it starts the next action of the mission', '3': 'it starts the next action of the mission',
    'E': 'it opens your editor', 'e': 'it opens your editor', 'R': 'it changes the risk of the work', 's': 'it is not used on this screen', 'c': 'it closes the mission, or shows the last messages of the agent', 'a': 'it asks for another action',
  },
  journalKinds: { allow: 'allow', deny: 'deny', answer: 'answer', merge: 'merge', finished: 'finished', fix: 'fix', terminal: 'terminal', opinion: 'opinion' },
  did: { allowed: 'Allowed: {what}', always: 'Always allowed: {what}', denied: 'Denied: {what}', answered: 'Answered: {what}', terminal: 'Left to the terminal: {what}', opinion: 'Gave your opinion: {what}', aside: 'Set aside: {what}', asked: 'Asked {name}: {what}', goesOn: 'Goes on with: {what}', other: 'Looking for another way', fixing: 'Reading the fix request' },
};

/* The team of `volee demo` 0.30.0. `min` is an age in minutes. Two things are
   added here: the opinion of refunds-web, and the command search-spike asks for
   once it has its answer. */
export const TEAM = {
  selected: 'refunds-api',
  agents: [
    { id: 'lead', role: 'lead', repo: 'api', branch: 'main', model: 'large', status: 'working', min: 24, ctx: 31, coat: 'mauve', task: 'Ship the refunds, and fix the broken links in the docs.', doing: 'Waits for the report of the refunds mission' },
    { id: 'refunds', role: 'mission', parent: 'lead', repo: 'api, web', branch: 'refunds', model: 'medium', status: 'working', min: 17, ctx: 22, coat: 'green', scarf: 'pink', task: 'Let a customer be refunded from the order page', doing: 'Reading what the workers reported' },
    { id: 'refunds-api', role: 'worker', parent: 'refunds', mission: 'refunds', repo: 'api', branch: 'refunds-api', model: 'medium', status: 'permission', min: 2, ctx: 48, add: 184, del: 12, ahead: 2, files: 6, coat: 'peach', scarf: 'pink', task: 'Add the refunds table and its endpoint.', doing: 'Bash: make migrate',
      drones: [['◎', '◉', 'monitor', 'watch the migration', 1], ['▷', '▶', 'bash', 'cargo test --workspace', 2], ['◇', '◆', 'Explore', 'how orders are paid', 3], ['▫', '▪', '', 'gate.sh', 40], ['✗', '✗', 'bash', 'npm run lint', 1, 'failed']],
      ask: { kind: 'permission', command: 'make migrate', why: 'Apply the refunds table to the local database', rule: 'make *' } },
    { id: 'refunds-web', role: 'worker', parent: 'refunds', mission: 'refunds', repo: 'web', branch: 'refunds-web', model: 'medium', status: 'working', min: 6, ctx: 27, add: 71, del: 5, ahead: 1, files: 3, coat: 'yellow', scarf: 'pink', task: 'Add the refund button to the order page.', doing: 'Edit: src/orders/RefundButton.tsx',
      opinion: { about: 'The words of the button', ask: 'Which words do you prefer on the refund button?', look: 'src/orders/RefundButton.tsx', min: 5, options: [['Refund this order', 'It says what it acts on'], ['Give the money back', 'Plainer, and longer']] } },
    { id: 'docs-fix', role: 'mission', parent: 'lead', one: true, repo: 'docs', branch: 'docs-fix', model: 'small', status: 'finished', min: 9, ctx: 14, add: 15, del: 12, ahead: 1, files: 2, coat: 'sky', scarf: 'peach', task: 'Fix the dead links of the guide', doing: '', about: 'Fix the dead links of the guide', did: 'Fix the dead links of the guide' },
    { id: 'slow-cart', role: 'mission', repo: 'web', branch: 'mission/slow-cart', model: 'large', status: 'result', min: 7, ctx: 14, next: '3 next', coat: 'pink', scarf: 'teal', one: true, task: 'Why is the cart slow?', doing: '', about: 'Why is the cart slow?', did: 'Find why the cart is slow' },
    { id: 'web-1.4.1', title: 'web 1.4.1', role: 'mission', repo: 'web', branch: 'mission/web-1.4.1', model: 'large', status: 'result', min: 12, ctx: 14, add: 62, del: 18, ahead: 2, files: 5, coat: 'lavender', scarf: 'yellow', one: true, task: 'Fixes after 1.4.0', doing: '', about: 'Fixes after 1.4.0', did: 'The menu stays open on a phone' },
    { id: 'notes', role: 'own', repo: 'docs', branch: 'main', model: 'small', status: 'idle', min: 52, ctx: 12, coat: 'peach', task: 'What did we decide about the release notes?', doing: '' },
    { id: 'search-spike', role: 'own', repo: 'api', branch: 'search', model: 'large', status: 'question', min: 4, ctx: 18, coat: 'green', task: 'Try a search index on the orders.', doing: 'Which search index should I try first?',
      ask: { kind: 'question', ask: 'Which search index should I try first?', options: [['The database’s own', 'Nothing new to run'], ['A search server', 'Faster, one more service']] },
      then: { kind: 'permission', command: 'rm -rf data', why: 'Start again with an empty index', deletes: 'data' } },
  ],
  work: {
    'docs-fix': { n: 1, says: ['The links of the getting started page and of the install page work again.', 'The link checker ran and passed. The old blog has no replacement: its link is left as it was.'], summary: 'Fixed the broken links of the getting started page and of the install page.', risk: 'low', reasons: ['only documentation files changed'], left: ['The old blog has no replacement: its link is left as it was.'], tests: 'The link checker ran and passed.', files: [['M', 'guide/getting-started.md', 12, 9], ['M', 'guide/install.md', 3, 3]], commits: ['8c1f2ab docs: fix the dead links'], plan: ['✓ find the dead links', '✓ point them at the pages that replaced them', '✓ run the link checker'], tip: '8c1f2ab',
      finding: 'low  guide/install.md:14  The new link points at the page, not at the section it used to name.' },
    'slow-cart': { n: 1, says: ['The cart asks for each product alone: 41 requests for 40 lines.', 'One request with all the ids answers in 60 ms instead of 2.1 s.'], next: ['Ask for the products in one request', 'Do the same for the order page', 'Rename the two cart files'] },
    'web-1.4.1': { n: 2, says: ['A tap outside closes the menu.'] },
  },
  diff: {
    'docs-fix': ['@ guide/getting-started.md:5', ' ## Install', '-Follow the [install page](../old/setup.html).', '+Follow the [install page](install.md).', '-The [requirements](../old/setup.html#needs) are short.', '+The [requirements](install.md#what-you-need) are short.', '-The [configuration](../old/config.html) comes next.', '+The [configuration](configuration.md) comes next.', '  ', ' ## Your first agent', '-See [starting an agent](../old/start.html#first).', '+See [starting an agent](agents.md#start-one).', '-Its [states](../old/states.html) have names.', '+Its [states](agents.md#states) have names.', '-To stop it, see [ending](../old/start.html#end).', '+To stop it, see [ending](agents.md#end-one).', '  ', ' ## Later', '-Read [the keys](../old/keys.html).', '+Read [the keys](interface.md#keys).', '-Read [the rules](../old/rules.html).', '+Read [the rules](decisions.md#rules).', '-Ask on [the forum](../old/forum.html).', '+Ask in [the discussions](help.md#ask).', '+Something is missing?', '+', '+See [where to ask](help.md).', '@ guide/install.md:41', ' ## Next', '-Back to [the guide](../old/index.html).', '+Back to [the guide](index.md).', '-Go on with [first steps](../old/start.html).', '+Go on with [first steps](getting-started.md).', '-Remove it: [here](../old/setup.html#remove).', '+Remove it: [here](install.md#remove).'],
    'refunds-api': ['@ migrations/0042_refunds.sql:1', '+create table refunds (', '+  id bigserial primary key,', '+  order_id bigint not null references orders (id),', '+  cents integer not null check (cents > 0),', '+  created_at timestamptz not null default now()', '+);', '@ src/routes.rs:22', '     .route("/orders/:id", get(order))', '+    .route("/orders/:id/refunds", post(refund))', '~The rest of this diff is not in the demo.'],
    'refunds-web': ['@ src/orders/RefundButton.tsx:12', '+export function RefundButton({ order }: Props) {', '+  if (!order.paid) return null;', '+  return <Button onClick={() => refund(order.id)}>Refund this order</Button>;', '+}', '@ src/orders/OrderPage.tsx:18', '     <Total order={order} />', '+    <RefundButton order={order} />', '~The rest of this diff is not in the demo.'],
    'web-1.4.1': ['@ src/cart/total.ts:7', '-  return lines.reduce(sum, 0);', '+  return lines.filter((line) => !line.refunded).reduce(sum, 0);', '@ src/menu/Menu.tsx:15', '+  useOutsideTap(ref, close);', '~The rest of this diff is not in the demo.'],
  },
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
    { id: 'left', say: 'What is left to do?', fr: 'Que reste-t-il à faire ?', busy: 'Brewing…', beats: [
      [['tools', 'Ran 1 shell command']],
      [['says', '**Two things, and I can finish neither alone.**\n- The refund route: `refunds-api` is writing it\n- The words on the button: they wait for your opinion'], ['end', 'Brewed for 8s']]] },
    { id: 'cart', say: 'Stay out of the cart page.', fr: 'Ne touche pas à la page du panier.', busy: 'Working…', beats: [
      [['tools', 'Ran 1 shell command'], ['runs', 'git diff --stat main', ['src/orders/OrderPage.tsx          +9  −5', 'src/orders/RefundButton.test.tsx  +24 −0', 'src/orders/RefundButton.tsx       +38 −0']]],
      [['says', '**Understood: I stay in `src/orders`.**\n- I have changed nothing outside it so far'], ['end', 'Worked for 6s']]] },
  ],
  note: { en: 'This reply was written in advance: no agent reads you here, and nothing has left this page. In volee, your words go to {name} itself, which reads them at its next step.', fr: 'Cette réponse était déjà écrite : aucun agent ne vous lit ici, et rien n’a quitté cette page. Dans volee, vos mots vont à {name} lui-même, qui les lit à sa prochaine étape.' },
};

export const GUIDE = {
  en: {
    first: 'Press <kbd>esc</kbd> to go back to the tree.', title: 'Four things to try', sub: 'Or explore: the keys of this demo are in ?.', focus: 'Click the screen, or press Tab until it lights up. Then:', start: 'Start', again: 'Do it again', reset: 'Start over', done: 'Done', next: 'Next mission', skip: 'Hide the guide', show: 'Show the guide',
    screen: 'The screen of volee, with invented agents', live: 'Live demo', hint: 'The keyboard works inside the screen. Tab leaves it.', english: 'volee speaks English.', byHand: 'The buttons under the screen are its keys.', pressed: 'Buttons for the keys',
    missions: [
      { name: 'Talk to an agent', steps: [
        ['Select <b>refunds-web</b>, then press <kbd>↵</kbd>.', 'It is at work and does not wait for you: you can open any agent when you like.'],
        ['Press <kbd>i</kbd>.', 'Before that, nothing you type reaches it. The last line says who receives your keys.'],
        ['Choose a request, or write yours, then press <kbd>↵</kbd>.', 'It goes to this agent, and to no other.'],
        ['Press <kbd>esc</kbd>, then <kbd>esc</kbd> again.', 'The first stops writing, the second goes back to the tree. In volee, <kbd>ctrl+q</kbd> does the first.']],
        end: 'refunds-web does what you asked, and the others did not stop.', unread: 'In volee, refunds-web would now be at work on it.' },
      { name: 'Answer a question', steps: [
        ['Press <kbd>M</kbd>.', 'Messages gathers all that waits for you, so that nothing gets lost.'],
        ['Press <kbd>n</kbd> until <b>search-spike</b> is in front of you.', 'n goes to the next one that waits. The one you skip comes back.'],
        ['Choose <kbd>1</kbd> or <kbd>2</kbd>.', 'A digit only chooses. Nothing has left yet.'],
        ['Press <kbd>↵</kbd> to send it.', 'It leaves after five seconds: <kbd>u</kbd> takes it back until then.']],
        end: 'search-spike goes back to work. In volee, you could also have answered in its conversation.' },
      { name: 'Refuse a risky command', steps: [
        ['Open <kbd>M</kbd>, then <b>search-spike</b>: it asks for permission.', 'It wants to delete the whole <code>data</code> folder to empty one index.'],
        ['Read the red line, then choose <kbd>2</kbd>, Deny.', 'volee says what the command does when it knows it. It stays silent when it does not.'],
        ['Press <kbd>↵</kbd> to send the refusal.', 'No answer is never a yes: if you do nothing, volee approves nothing.']],
        end: 'The command never ran. search-spike looks for another way.', wrong: 'You allowed it. Nothing is deleted here, but in a real project the folder would be gone.' },
      { name: 'Read, then merge', steps: [
        ['Select <b>docs-fix</b>, then press <kbd>o</kbd>.', 'Its result opens: what it did, and what it left open.'],
        ['Press <kbd>d</kbd> for the diff, then <kbd>q</kbd>.', 'Read the change before it goes into main.'],
        ['Press <kbd>m</kbd>.', 'The whole work opens, with its risk.'],
        ['Press <kbd>m</kbd> again.', 'volee asks first, and shows the exact commit it would merge.'],
        ['Press <kbd>y</kbd>.', 'Here, nothing is merged before your <kbd>y</kbd>.']],
        end: 'Merged. The branch is still there, and <kbd>J</kbd> keeps the trace.' }],
    all: 'You have seen the loop: talk, answer, refuse, read, merge.',
  },
};

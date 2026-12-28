// The parts of volee and what goes between them: the picture of architecture/overview.md.
// The page keeps it as a Mermaid diagram, which GitHub draws; this is the same one, drawn by
// hand for the site. `OF` is the mark of the diagram it stands for: when that one changes, the
// build stops and asks for this drawing to follow.
export const OF = '44e177653547';

const box = (x, y, w, s, kind = '') => `<rect class="${kind}" x="${x}" y="${y}" width="${w}" height="40"/>${s.map((l, i) => `<text x="${x + w / 2}" y="${y + (s.length > 1 ? 17 : 25) + i * 15}"${i ? '' : ' class="strong"'}>${l}</text>`).join('')}`;
const say = (x, y, s) => `<text class="left dim" x="${x}" y="${y}">${s}</text>`;
const line = (d, both) => `<path class="line" d="${d}" marker-end="url(#to)"${both ? ' marker-start="url(#to)"' : ''}/>`;

const ALT = 'Claude Code sessions send their events to the hook server of the daemon. The daemon also asks "claude agents --json" for the list of agents, and reads the transcripts. The events are kept in SQLite. The Lua rules and git feed the view of the agents, which the socket server gives to the terminal interface, the command line and the MCP server. The terminal interface asks for the actions, which use git and send messages and fix requests to the sessions; it also shows and opens the panes of a multiplexer.';

export const architecture = () => `<figure class="wide-picture not-content" role="img" aria-label="${ALT.replace(/"/g, '&quot;')}" tabindex="0"><svg class="picture parts" viewBox="0 0 760 560" width="760" height="560" aria-hidden="true">
<defs><marker id="to" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="head" d="M0 0l8 4-8 4z"/></marker></defs>
<rect class="frame" x="4" y="4" width="724" height="84"/><text class="left strong" x="16" y="24">Claude Code sessions</text>${box(24, 34, 140, ['session'])}${box(544, 34, 164, ['session'])}
<rect class="frame" x="4" y="150" width="724" height="222"/><text class="left strong" x="16" y="362">volee daemon</text>
${box(24, 186, 140, ['hook server', '127.0.0.1'])}${box(194, 186, 140, ['transcript reader'])}${box(364, 186, 150, ['agents view'])}${box(544, 186, 164, ['actions', 'merge, fix, editor'])}
${box(24, 292, 140, ['SQLite'])}${box(194, 292, 140, ['Lua rules'])}${box(364, 292, 150, ['socket server', 'JSON-RPC'])}${box(544, 292, 164, ['git and gh'])}
${line('M94 74V186')}${say(102, 122, 'hook commands')}${line('M264 186V88')}${line('M439 186V88')}${say(447, 122, 'claude agents')}${say(447, 137, '--json')}${line('M626 186V74')}${say(634, 122, 'messages,')}${say(634, 137, 'fix requests')}
${line('M94 226V292')}${line('M264 292V258H396V226')}${line('M439 226V292')}${line('M482 226V258H590V292')}${line('M650 226V292')}
${box(24, 424, 140, ['command line'])}${box(194, 424, 140, ['MCP server'])}${box(364, 424, 150, ['terminal interface'], 'chief')}${box(364, 512, 280, ['multiplexer: Rex, tmux, tuios, herdr'])}
${line('M420 332V398H94V424', true)}${line('M264 398V424')}${line('M456 332V424', true)}${line('M514 444H744V206H708')}${line('M439 464V512')}${say(447, 492, 'show, open, live view')}
</svg></figure>`;

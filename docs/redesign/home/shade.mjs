// Writes demo/shades.js: how `delta`, the tool volee 0.30.0 draws its diff with, colours each
// line of the invented diffs of the demo. Needs `delta` (0.20) on the machine. Run
// `node shade.mjs` after a change of a diff in demo/words.js; the page itself needs no tool.
import fs from 'node:fs';
import vm from 'node:vm';
import { execFileSync } from 'node:child_process';
const here = new URL('.', import.meta.url).pathname, box = vm.createContext({});
vm.runInContext(fs.readFileSync(here + 'demo/words.js', 'utf8') + ';globalThis.all = [Object.values(TEAM.diff), TALK.scenes]', box);
const [diffs, scenes] = box.all, NAMES = { cdd6f4: 'text', '9399b2': 'dim', cba6f7: 'mauve', '89b4fa': 'blue', '94e2d5': 'teal', f9e2af: 'yellow', eba0ac: 'maroon', f5c2e7: 'pink', a6e3a1: 'green', fab387: 'peach', ['f38b' + 'a8']: 'red' };
/* The options volee gives, in its dark theme (crates/volee-tui/src/act/shades.rs). */
const LOOK = ['--no-gitconfig', '--paging=never', '--true-color=always', '--width=200', '--dark', '--minus-style=#cdd6f4 #452f42', '--minus-emph-style=#cdd6f4 #774b5a', '--plus-style=syntax #364143', '--plus-emph-style=syntax #577063', '--syntax-theme=Catppuccin Mocha', '--file-style=omit', '--hunk-header-style=omit'];
const STRONG = ['119;75;90', '87;112;99'], SHADES = {};
/* One file at a time, so that each line of the answer is a line of the diff, in order. */
function shade(file, lines) {
  const n = s => lines.filter(l => l[0] !== s).length, patch = `diff --git a/${file} b/${file}\n--- a/${file}\n+++ b/${file}\n@@ -1,${n('+')} +1,${n('-')} @@\n${lines.join('\n')}\n`;
  const out = execFileSync('delta', LOOK, { input: patch, encoding: 'utf8' }).split('\n').filter(l => l.replace(/\x1b\[[0-9;]*[mK]/g, '').trim());
  const full = lines.filter(l => l.slice(1).trim()); if (out.length !== full.length) throw new Error(`${file}: ${out.length} lines for ${full.length}`);
  out.forEach((l, i) => {
    let name = 'text', strong = 0; const runs = [];
    for (const [, code, text] of l.matchAll(/\x1b\[([0-9;]*)[mK]|([^\x1b]+)/g)) {
      if (text === undefined) { const f = /38;2;(\d+);(\d+);(\d+)/.exec(code); if (f) { const hex = f.slice(1).map(v => (+v).toString(16).padStart(2, '0')).join(''); name = NAMES[hex]; if (!name) throw new Error(`no name for ${hex}`); } if (!code || code === '0') { name = 'text'; strong = 0; } if (code.includes('48;2;')) strong = STRONG.some(c => code.includes(c)) ? 1 : 0; continue; }
      const last = runs.at(-1); if (last && last[1] === name && (last[2] ?? 0) === strong) last[0] += text.length; else runs.push(strong ? [text.length, name, 1] : [text.length, name]);
    }
    let left = full[i].length - 1; SHADES[full[i]] = runs.map(([n, ...x]) => { const k = Math.min(n, left); left -= k; return [k, ...x]; }).filter(r => r[0]);
  });
}
for (const lines of diffs) { let file = '', part = []; for (const l of [...lines, '@']) if (l[0] === '@') { if (part.length) shade(file, part); file = l.slice(2).replace(/:\d+$/, ''); part = []; } else if (l[0] !== '~') part.push(l); }
for (const s of scenes) for (const b of s.beats.flat()) if (b[0] === 'edit') shade(b[1], b[3].filter(l => l[1] === '+').map(l => '+' + l[2]));
fs.writeFileSync(here + 'demo/shades.js', `/* Written by shade.mjs: [cells, colour, 1 for the words that changed], line by line. */\n'use strict';\nconst SHADES = {\n${Object.entries(SHADES).map(([k, v]) => `  ${JSON.stringify(k)}: ${JSON.stringify(v)},`).join('\n')}\n};\n`);

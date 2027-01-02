/* The demo that the scroll plays. A score is a list of beats: one gesture each, or one
   second that passes. Beat n is the state of the engine after the first n gestures, worked
   out once and kept: going back is showing an earlier state, nothing is undone or timed. */
import { Engine } from './engine.js';
import { Screen } from './screen.js';
import { TALK } from './words.js';
export const Score = (() => {
  /* `at`: where in its step, from 0 to 1. `do`: a key, or what a click picks. `show`: what
     the person sees of the gesture. `wait`: milliseconds that pass first. `still`: the
     picture of the step, for who has no movement. `long`: the least time the state before
     it stays, in milliseconds, when the page is far ahead and when it is not. */
  const STEPS = [
    [ // an agent waits
      { at: .4, do: { pick: 'search-spike' }, show: ['click', 'search-spike'] },
    ],
    [ // you talk to an agent: its words come one letter at a time, as the page moves
      { at: .03, do: { pick: 'refunds-web' }, show: ['click', 'refunds-web'] },
      { at: .09, do: 'enter', show: ['↵', 'its conversation'] },
      { at: .22, do: 'i', show: ['i', 'write'] },
      ...[...TALK.scenes[0].say].map((c, i, all) => ({ at: .27 + .2 * i / all.length, type: c })),
      { at: .5, do: 'enter', show: ['↵', 'send'] },
      { at: .55, wait: 1000 }, { at: .6, wait: 1000 }, { at: .65, wait: 1000 }, { at: .7, wait: 1000, still: true },
      { at: .88, do: 'esc', show: ['ctrl+q', 'stop writing'], long: [450, 700] }, { at: .93, do: 'esc', show: ['esc', 'back'] },
    ],
    [ // Messages: the whole list first, then one question
      { at: .02, do: { pick: 'refunds-api' }, show: ['click', 'refunds-api'] },
      { at: .08, do: 'M', show: ['M', 'Messages'] },
      { at: .34, do: { line: 'search-spike:question' }, show: ['click', 'search-spike'], long: [450, 800] },
      { at: .49, do: '1', show: ['1', 'choose'], wait: 800, still: true },
      { at: .59, do: 'enter', show: ['↵', 'send'] },
      { at: .65, wait: 1000 }, { at: .7, wait: 1000 }, { at: .75, wait: 1000 }, { at: .8, wait: 1000 }, { at: .85, wait: 1000 },
    ],
    [ // your opinion
      { at: .04, do: 'n', show: ['n', 'next'] },
      { at: .16, do: 'n', show: ['n', 'next'] },
      { at: .38, do: '1', show: ['1', 'choose'], wait: 800, still: true },
      { at: .54, do: 'enter', show: ['↵', 'send'] },
      { at: .61, wait: 1000 }, { at: .67, wait: 1000 }, { at: .73, wait: 1000 }, { at: .79, wait: 1000 }, { at: .85, wait: 1000 },
    ],
    [ // the change: To review, then the review window
      { at: .02, do: 'esc', show: ['esc', 'back'] },
      { at: .12, do: { pick: 'docs-fix' }, show: ['click', 'docs-fix'] },
      { at: .24, do: 'R', show: ['R', 'To review'] },
      { at: .54, do: 'enter', show: ['↵', 'the changes'], still: true },
    ],
    [ // the merge: the review ends where it is read
      { at: .04, do: 'd', show: ['d', 'end the review'] },
      { at: .2, do: '2', show: ['2', 'choose'] },
      { at: .34, do: 'enter', show: ['↵', 'merge'], still: true },
      { at: .52, do: 'y', show: ['y', 'yes'], wait: 600 },
      { at: .68, do: 'esc', show: ['esc', 'back'] }, { at: .75, do: 'esc', show: ['esc', 'back'] },
      { at: .84, do: 'J', show: ['J', 'Journal'] },
    ],
  ];
  /* How long each step is in the page. A conversation and a list take longer to read. Positions are
     counted in steps, from 0 to 6; `far` and `near` go to the length in the page and back. */
  const LONG = [.8, 2.4, 1.4, 1, 1, 1], START = LONG.map((_, i) => LONG.slice(0, i).reduce((a, b) => a + b, 0)), ALL = START.at(-1) + LONG.at(-1);
  const far = s => { const i = Math.min(LONG.length - 1, Math.floor(s)); return START[i] + (s - i) * LONG[i]; }, near = u => { const i = Math.max(0, START.findLastIndex(x => x <= u)); return i + (u - START[i]) / LONG[i]; };
  const BEATS = STEPS.flatMap((s, step) => s.map(b => ({ ...b, step, pos: step + b.at })));
  let kept = null;
  /* What search-spike asks next stays out of the playback: `Demo` asks it once the person
     has the keyboard.
     Drawn between two gestures, as in the program: the drawing says in which order the
     agents are, and the arrows follow it. */
  function states() {
    if (kept) return kept; const e = new Engine(), see = () => Screen.draw(e, 144, 44, { beat: 0, moves: false }); e.tick(1); see(); kept = [e.keep()];
    for (const b of BEATS) {
      if (b.type) { e.press(b.type); kept.push({ ...kept.at(-1), field: { ...e.field }, log: [] }); continue; } // a letter changes nothing else
      if (b.wait) { e.tick(e.now + b.wait); see(); } if (b.do) typeof b.do === 'string' ? e.press(b.do) : e.act(b.do); if (e.later.length) e.later = []; see(); e.log = []; kept.push(e.keep()); }
    return kept;
  }
  /* How many beats are behind position `s`, from 0 to the number of steps. */
  const at = s => { let n = 0; while (n < BEATS.length && BEATS[n].pos <= s) n++; return n; };
  /* The picture of each step: the state after the beat marked `still`, or the first one. */
  const stills = () => STEPS.map((s, i) => states()[BEATS.findIndex(b => b.step === i && b.still) + 1]);
  return { STEPS, BEATS, LONG, ALL, far, near, states, stills, at };
})();

/* The demo that the scroll plays. A score is a list of beats: one gesture each, or one
   second that passes. Beat n is the state of the engine after the first n gestures, worked
   out once and kept: going back is showing an earlier state, nothing is undone or timed. */
'use strict';
const Score = (() => {
  /* `at`: where in its step, from 0 to 1. `do`: a key, or what a click picks. `show`: what
     the person sees of the gesture. `wait`: milliseconds that pass first. `still`: the
     picture of the step, for who has no movement. */
  const STEPS = [
    [ // an agent waits
      { at: .4, do: { pick: 'search-spike' }, show: ['click', 'search-spike'] },
    ],
    [ // you answer
      { at: .06, do: 'M', show: ['M', 'Messages'] },
      { at: .26, do: '1', show: ['1', 'choose'], wait: 800, still: true },
      { at: .42, do: 'enter', show: ['↵', 'send'] },
      { at: .5, wait: 1000 }, { at: .57, wait: 1000 }, { at: .64, wait: 1000 }, { at: .71, wait: 1000 }, { at: .78, wait: 1000 },
    ],
    [ // your opinion
      { at: .04, do: 'n', show: ['n', 'next'] },
      { at: .16, do: 'n', show: ['n', 'next'] },
      { at: .38, do: '1', show: ['1', 'choose'], wait: 800, still: true },
      { at: .54, do: 'enter', show: ['↵', 'send'] },
      { at: .61, wait: 1000 }, { at: .67, wait: 1000 }, { at: .73, wait: 1000 }, { at: .79, wait: 1000 }, { at: .85, wait: 1000 },
    ],
    [ // the change
      { at: .02, do: 'esc', show: ['esc', 'back'] },
      { at: .12, do: { pick: 'docs-fix' }, show: ['click', 'docs-fix'] },
      { at: .24, do: 'o', show: ['o', 'result'] },
      { at: .54, do: 'd', show: ['d', 'diff'], still: true },
    ],
    [ // the merge
      { at: .02, do: 'esc', show: ['esc', 'back'] },
      { at: .12, do: 'm', show: ['m', 'the work'] },
      { at: .32, do: 'm', show: ['m', 'merge'], still: true },
      { at: .52, do: 'y', show: ['y', 'yes'], wait: 600 },
      { at: .68, do: 'esc', show: ['esc', 'back'] }, { at: .75, do: 'esc', show: ['esc', 'back'] },
      { at: .84, do: 'J', show: ['J', 'Journal'] },
    ],
  ];
  const BEATS = STEPS.flatMap((s, step) => s.map(b => ({ ...b, step, pos: step + b.at })));
  let kept = null;
  /* What search-spike asks next stays out of the playback: `Demo` asks it once the person
     has the keyboard.
     Drawn between two gestures, as in the program: the drawing says in which order the
     agents are, and the arrows follow it. */
  function states() {
    if (kept) return kept; const e = new Engine(), see = () => Screen.draw(e, 144, 44, { beat: 0, moves: false }); e.tick(1); see(); kept = [e.keep()];
    for (const b of BEATS) { if (b.wait) { e.tick(e.now + b.wait); see(); } if (b.do) typeof b.do === 'string' ? e.press(b.do) : e.act(b.do); if (e.later.length) e.later = []; see(); e.log = []; kept.push(e.keep()); }
    return kept;
  }
  /* How many beats are behind position `s`, from 0 to the number of steps. */
  const at = s => { let n = 0; while (n < BEATS.length && BEATS[n].pos <= s) n++; return n; };
  /* The picture of each step: the state after the beat marked `still`, or the first one. */
  const stills = () => STEPS.map((s, i) => states()[BEATS.findIndex(b => b.step === i && b.still) + 1]);
  return { STEPS, BEATS, states, stills, at };
})();

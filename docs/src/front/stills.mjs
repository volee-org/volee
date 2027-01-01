// The six steps of the demo as pictures of the screen, for a phone, for who asked for no
// movement, and for a page without JavaScript. Each step has a narrow picture and a wide one.
import { Score } from './demo/score.js';
import { album } from './drawn.mjs';

const { picture, css: style } = album();
export const stills = Score.stills().map((state, i) => { const at = (e) => e.put(state);
  return picture(at, { w: 42, h: [32, 38][i] ?? 25, line: 1.4, kind: 'narrow' }) + picture(at, { w: 92, h: 30, line: 1.2, kind: 'broad' }); });
export const css = style();

// Starts everything that moves or answers on the home page.
import '../demo/guide.fr.js';
import '../demo/guide.js';
import '../demo/talk.js';
import { start } from './base.js';
import { Branches, Guards } from './branches.js';
import { Demo } from '../demo/demo.js';
import { Birds, Oak } from './oak.js';
import { Pieces } from './pieces.js';
import { Play } from './play.js';
import { Scenes } from './scenes.js';
import { Walk } from './walk.js';
import { Wheel } from './wheel.js';

start();
for (const part of [Demo, Play, Pieces, Oak, Birds, Branches, Guards, Scenes, Walk, Wheel]) part.begin();
/* For the checks of the site, which follow the demo from outside. */
globalThis.voleeDemo = { Demo, Play };

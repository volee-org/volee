'use strict';
for (const e of $$('[data-copyword]')) e.dataset.t = 'copy';
start();
if ($('#screen')) { Demo.begin(); Decor.begin(); $('#play').addEventListener('click', () => { Demo.box.scrollIntoView({ block: 'nearest' }); Demo.box.focus({ preventScroll: true }); }); }

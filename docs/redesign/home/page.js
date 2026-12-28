'use strict';
start();
if ($('#screen')) { Demo.begin(); Decor.begin(); Pieces.begin(); Branches.begin(); Oak.begin(); $('#play').addEventListener('click', () => { Demo.box.scrollIntoView({ block: 'nearest' }); Demo.box.focus({ preventScroll: true }); }); }

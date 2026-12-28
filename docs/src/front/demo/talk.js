/* Under the screen, while a conversation is open: the requests that have a scene, and for a
   finger a real field with a button. What is written goes in the screen as text, and never
   leaves the page. */
import { $, site } from '../scripts/base.js';
import { Demo } from './demo.js';
import { TALK } from './words.js';
import { Tree } from './tree.js';
import { fill } from './grid.js';
const Talk = (() => {
  const box = $('#say'), E = Demo.E, field = $('input', box), list = $('.asks', box), label = $('label', box); let drawn = '';
  const writing = () => E.field?.kind === 'view', put = text => { if (E.win !== 'view') return; Demo.take(); if (!writing()) E.press('i'); E.field.text = text.slice(0, 160); Demo.render(); };
  function look() {
    const open = Demo.hand && E.win === 'view', mine = E.selected === TALK.with, touch = !$('#pad').hidden; box.hidden = !open || !mine && !touch; if (box.hidden) { drawn = ''; return; }
    const key = [E.selected, site.lang, touch].join(); if (key !== drawn) {
      drawn = key; label.textContent = fill($('#say-to').textContent, { name: Tree.name(E.me) }); field.hidden = !touch;
      list.replaceChildren(...(mine ? TALK.scenes : []).map(s => { const b = document.createElement('button'), say = document.createElement('span'); b.type = 'button'; b.dataset.say = s.id; say.lang = 'en'; say.textContent = s.say; b.append(say); if (site.lang === 'fr') { const fr = document.createElement('small'); fr.textContent = s.fr; b.append(fr); } return b; }));
    }
    const text = writing() ? E.field.text : ''; if (field.value !== text) field.value = text; $('.send', box).disabled = !text.trim();
  }
  field.addEventListener('input', () => put(field.value));
  field.addEventListener('focus', () => { if (!writing()) put(''); });
  list.addEventListener('click', e => { const b = e.target.closest('[data-say]'); if (!b) return; put(TALK.scenes.find(s => s.id === b.dataset.say).say); if (field.hidden) Demo.box.focus({ preventScroll: true }); });
  box.addEventListener('submit', e => { e.preventDefault(); if (writing() && E.field.text.trim()) { E.press('enter'); Demo.render(); if (field.hidden) Demo.box.focus({ preventScroll: true }); } });
  Demo.after.push(look); look();
})();

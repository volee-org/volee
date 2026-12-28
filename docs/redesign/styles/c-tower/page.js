'use strict';
Object.assign(FR, {
  h1: 'La tour de contrôle de vos agents de code', tree: 'L’équipe', send: 'Envoyer', undo: 'Annuler', pages: 'Pages',
  c1: 'répartit les traversées', c2: 'Les horaires sur mobile', c4: 'Les billets sans réseau', c5: 'La carte est prête.',
  r1: 'Ce qu’est volee', r2: 'Comment ça marche', r5: 'Répondre à un agent', r6: 'Lire et fusionner son travail',
});
grain(2);
const WAIT = 5; // seconds to take an answer back
let T = 0, picked = 0, answer = 0, left = 0, timer = 0;
const TT = { name: 'timetable', role: 'worker', c: M.blue, state: 'wait', off: 7, u: 1.5, d: 1 };

function face() { // the head of the bird, cut in a square
  TT.state = answer ? (left ? 'watch' : 'work') : 'wait'; const box = $('.face').clientWidth, { sprite: g } = look(TT, T), cell = box / 26, cv = $('#face'); if (!box) return;
  const w = 26 * 2, im = new ImageData(w, w), X0 = -g.ax + 8 * 2, Y0 = -g.ay + 32 * 2 - 6; cv.width = w; cv.height = w; cv.style.width = cv.style.height = w * cell / 2 + 'px';
  for (let j = 0, k = 0; j < g.h; j++) for (let i = 0; i < g.w; i++, k++) { const c = g.px[k], X = X0 + i, Y = Y0 + j - 4; if (c >= 0 && X >= 0 && Y >= 0 && X < w && Y < w) { const q = (Y * w + X) * 4; im.data[q] = c >> 16; im.data[q + 1] = c >> 8 & 255; im.data[q + 2] = c & 255; im.data[q + 3] = 255; } }
  cv.getContext('2d').putImageData(im, 0, 0);
}
function keys() {
  const inAsk = $('#ask').contains(document.activeElement), k = $('#keys'), li = l => l.map(([a, b]) => `<span><strong>${a}</strong> ${b}</span>`).join('');
  k.classList.toggle('call', inAsk && !answer);
  k.innerHTML = !inAsk ? `<b>${t('HOME', 'ACCUEIL')}</b>` + li([['tab', t('next', 'suivant')], ['↵', t('open', 'ouvrir')]])
    : answer ? `<b>timetable</b>` + li(left ? [['u', t('undo', 'annuler')], ['tab', t('leave', 'sortir')]] : [['↵', t('again', 'rejouer')], ['tab', t('leave', 'sortir')]])
      : `<b>timetable</b>` + li([['1 2', t('choose', 'choisir')], ['↵', t('send', 'envoyer')], ['tab', t('leave', 'sortir')]]);
}
function show() {
  const done = answer && !left;
  $('#ask').classList.toggle('calm', !!answer); $('#tt').classList.toggle('calm', !!answer);
  $('#askl').textContent = answer ? t('has your answer', 'a votre réponse') : t('asks you a question', 'vous pose une question');
  $('#count').textContent = answer ? t('nobody waits for you', 'personne ne vous attend') : t('◉ 1 waits for you', '◉ 1 vous attend'); $('#count').classList.toggle('none', !!answer);
  $('#tts').textContent = answer ? '● works' : '◉ 4 min';
  $('#ttl').textContent = answer === 1 ? t('In UTC, as you said.', 'En heure universelle.') : answer === 2 ? t('In local time, as you said.', 'En heure locale.') : t('How should I store the ferry times?', 'Je range les horaires comment ?');
  $('#open').hidden = !!answer; $('#closed').hidden = !answer; $('#undo').hidden = !left; $('#again').hidden = !done;
  for (const b of $$('[data-answer]')) b.setAttribute('aria-pressed', +b.dataset.answer === picked);
  $('#send').disabled = !picked; $('#hint').textContent = picked ? t('or the other key to change your mind', 'ou l’autre touche pour changer d’avis') : t('Choose first: nothing goes out by accident.', 'Choisissez une réponse : rien ne part par accident.');
  $('#reply').textContent = answer === 2 ? t('Local time, then. I will handle the day the clock changes.', 'Heure locale, alors. Je m’occupe du jour où l’heure change.') : t('UTC it is. I carry on.', 'Va pour l’heure universelle. Je continue.');
  if (left) $('#reply').textContent = answer === 2 ? t('Your answer: in local time', 'Votre réponse : en heure locale') : t('Your answer: in UTC', 'Votre réponse : en heure universelle');
  $('#left').textContent = left ? t(`It goes out in ${left} s.`, `Elle part dans ${left} s.`) : t('The question left the bar, and timetable is back at work.', 'La question a quitté la barre, et timetable s’est remis au travail.');
  keys(); face();
}
function pick(n) { if (answer) return; picked = n; show(); }
function send() {
  if (answer || !picked) return; $('#ask').style.minHeight = $('#ask').offsetHeight + 'px'; answer = picked; // the frame keeps its height
  left = WAIT; show(); $('#undo').focus({ preventScroll: true }); say($('#reply').textContent + '. ' + $('#left').textContent);
  clearInterval(timer); timer = setInterval(() => { left--; if (left) return show(); clearInterval(timer); TT.joy = T + 30; const had = document.activeElement === $('#undo'); show(); if (had) $('#again').focus({ preventScroll: true }); say('timetable: ' + $('#reply').textContent); }, 1000);
}
function reopen(keep) { clearInterval(timer); answer = 0; left = 0; if (!keep) picked = 0; show(); $(picked ? `[data-answer="${picked}"]` : '.answer').focus({ preventScroll: true }); }

for (const b of $$('[data-answer]')) b.addEventListener('click', () => pick(+b.dataset.answer));
$('#send').addEventListener('click', send); $('#undo').addEventListener('click', () => reopen(true)); $('#again').addEventListener('click', () => reopen(false));
$('#ask').addEventListener('keydown', e => {
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  if (!answer && (e.key === '1' || e.key === '2')) { e.preventDefault(); pick(+e.key); $(`[data-answer="${picked}"]`).focus({ preventScroll: true }); }
  else if (!answer && e.key === 'Enter' && picked && e.target.dataset.answer === String(picked)) { e.preventDefault(); send(); }
  else if (left && (e.key === 'u' || e.key === 'U')) { e.preventDefault(); reopen(true); }
});
$('#demo').addEventListener('click', () => { reopen(false); $('#ask').scrollIntoView({ block: 'nearest', behavior: still() ? 'auto' : 'smooth' }); });
addEventListener('focusin', keys); addEventListener('focusout', () => setTimeout(keys));
site.on.lang.push(show); site.on.theme.push(face); site.on.tick.push(f => { if (!f) T++; face(); });
start();
new ResizeObserver(face).observe($('.face'));

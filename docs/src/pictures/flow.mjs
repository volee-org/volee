// Who tells what to whom: the picture of the page "How it works". The page keeps it drawn in
// letters, which GitHub shows; the text under it says the same thing in full.
const WORDS = {
  en: { agents: 'your agents', agent: 'agent', daemon: 'daemon', you: 'you', screen: ['volee, in', 'your terminal'], tells: 'tells', shows: 'shows', answers: 'answers', answer: 'answer', asks: 'asks', git: 'git, and your code host', alt: 'Your agents tell the daemon of volee what happens. The daemon shows it in your terminal, where you answer. Your answer goes back to the agent by the same way. The daemon asks git, and your code host, about the code.' },
  fr: { agents: 'vos agents', agent: 'agent', daemon: 'daemon', you: 'vous', screen: ['volee, dans', 'votre terminal'], tells: 'dit', shows: 'montre', answers: 'répond', answer: 'réponse', asks: 'demande', git: 'git, et votre hébergeur de code', alt: 'Vos agents disent au daemon de volee ce qui se passe. Le daemon le montre dans votre terminal, où vous répondez. Votre réponse revient à l’agent par le même chemin. Pour le code, le daemon demande à git, et à votre hébergeur de code.' },
};
/** Is this block of letters the drawing of that page? */
export const isFlow = (text) => /^\s*(your agents|vos agents)\s+volee\s+(you|vous)\b/.test(text);
export function flow(lang) {
  const w = WORDS[lang], text = (x, y, s, kind = '') => `<text x="${x}" y="${y}" class="${kind}">${s}</text>`, box = (x, y, W, H, kind = '') => `<rect class="${kind}" x="${x}" y="${y}" width="${W}" height="${H}"/>`;
  const line = (d) => `<path class="line" d="${d}" marker-end="url(#there)"/>`;
  return `<figure class="wide-picture not-content" role="img" aria-label="${w.alt}" tabindex="0"><svg class="picture" viewBox="0 0 680 300" width="680" height="300" aria-hidden="true">
<defs><marker id="there" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto"><path class="head" d="M0 0l8 4-8 4z"/></marker></defs>
${text(80, 20, w.agents, 'strong')}${text(326, 20, 'volee', 'strong')}${text(588, 20, w.you, 'strong')}
${[34, 88, 142].map((y) => box(4, y, 152, 42) + text(80, y + 26, w.agent)).join('')}
${box(250, 34, 152, 150, 'chief')}${text(326, 114, w.daemon, 'strong')}${box(500, 34, 176, 150)}${text(588, 106, w.screen[0], 'strong')}${text(588, 124, w.screen[1], 'strong')}
${line('M156 55H250')}${line('M156 109H250')}${line('M250 163H156')}${text(203, 47, w.tells, 'dim')}${text(203, 155, w.answer, 'dim')}
${line('M402 80H500')}${line('M500 140H402')}${text(451, 72, w.shows, 'dim')}${text(451, 132, w.answers, 'dim')}
${line('M326 184V244')}${text(336, 220, w.asks, 'left dim')}${box(206, 244, 240, 42)}${text(326, 270, w.git)}
</svg></figure>`;
}

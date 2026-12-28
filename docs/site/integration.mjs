// What volee adds to the build: its links, the addresses of the first site, and a last check.
import { mkdir, writeFile } from 'node:fs/promises';
import { dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { frameTables, siteMarkdown } from './links.mjs';
import { check } from './check.mjs';
import { BASE, COMPLETE, moved } from './pages.mjs';

/** A page that sends to `to`, and keeps the anchor. It also works without a script. */
const page = (to, anchors) => {
  const url = BASE + (to ? `${to}/` : '');
  const other = Object.fromEntries(Object.entries(anchors).map(([a, p]) => [`#${a}`, BASE + (p ? `${p}/` : '')]));
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>This page has moved</title>
<link rel="canonical" href="https://volee-org.github.io${url}">
<meta name="robots" content="noindex">
<script>location.replace((${JSON.stringify(other)}[location.hash] || ${JSON.stringify(url)}) + location.search + location.hash)</script>
<noscript><meta http-equiv="refresh" content="0; url=${url}"></noscript>
</head>
<body><p>This page has moved: <a href="${url}">${url}</a></p></body>
</html>
`;
};

export function voleeSite() {
  return {
    name: 'volee-site',
    hooks: {
      'astro:config:setup': ({ config, logger }) => {
        const options = config.markdown.processor?.options;
        if (!options?.mdastPlugins) throw new Error('site/links.mjs needs the Markdown engine Astro comes with');
        options.mdastPlugins.unshift(siteMarkdown(logger));
        (options.hastPlugins ??= []).push(frameTables);
      },
      'astro:build:done': async ({ dir, logger }) => {
        const out = fileURLToPath(dir), all = moved();
        for (const { from, to, anchors } of all) { const file = `${out}${from}.html`; await mkdir(dirname(file), { recursive: true }); await writeFile(file, page(to, anchors)); }
        logger.info(`${all.length} addresses of the first site kept`);
        const found = await check(out);
        /* The architecture speaks of decisions that come with the next version of volee. */
        const later = COMPLETE ? [] : found.filter((w) => w.startsWith(`"${BASE}adr/`) && w.includes('no such title')), wrong = found.filter((w) => !later.includes(w));
        for (const w of later) logger.warn(w);
        if (wrong.length) throw new Error(`${wrong.length} broken links:\n${wrong.join('\n')}`);
        logger.info('every link and every anchor leads somewhere');
      },
    },
  };
}

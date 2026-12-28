// In the French menu, a page that is only in English says so before one opens it.
import { defineRouteMiddleware } from '@astrojs/starlight/route-data';
import { BASE, written } from './pages.mjs';

function mark(entries) {
  for (const entry of entries) {
    if (entry.type === 'group') mark(entry.entries);
    else { const slug = entry.href.slice(`${BASE}fr/`.length).replace(/\/$/, ''); if (entry.href.startsWith(`${BASE}fr/`) && !written(`fr/${slug}`)) entry.badge = { text: 'EN', variant: 'note', class: 'only-english' }; }
  }
}
export const onRequest = defineRouteMiddleware((context) => { const { locale, sidebar } = context.locals.starlightRoute; if (locale === 'fr') mark(sidebar); });

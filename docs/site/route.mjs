// The French side leads to the one English page of what is not translated, and says so before
// one opens it. That page names no other language for itself.
import { defineRouteMiddleware } from '@astrojs/starlight/route-data';
import { BASE, englishOnly, pageIn } from './pages.mjs';

/** What stands after the language in an address of the French side. */
const french = (href) => (href.startsWith(`${BASE}fr/`) ? href.slice(`${BASE}fr/`.length).replace(/\/$/, '') : '');

function lead(entries) {
  for (const entry of entries) {
    if (entry.type === 'group') { lead(entry.entries); continue; }
    const slug = french(entry.href);
    if (slug && englishOnly(slug)) { entry.href = pageIn('fr', slug); entry.badge = { text: 'en anglais', variant: 'note', class: 'only-english' }; }
  }
}
export const onRequest = defineRouteMiddleware((context) => {
  const route = context.locals.starlightRoute;
  if (route.locale === 'fr') { lead(route.sidebar); lead([route.pagination.prev, route.pagination.next].filter(Boolean)); }
  /* An English text shown on the French side is not an answer to a search in French. */
  if (route.isFallback) route.entry = { ...route.entry, data: { ...route.entry.data, pagefind: false } };
  if (englishOnly(route.id)) route.head = route.head.filter(({ attrs }) => !attrs?.hreflang);
});

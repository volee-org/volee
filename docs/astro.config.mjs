// The site of volee: https://volee-org.github.io/volee/. See site/pages.mjs for its menu.
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import { voleeSite } from './site/integration.mjs';
import { BASE, REPO, sidebar } from './site/pages.mjs';

export default defineConfig({
  site: 'https://volee-org.github.io',
  base: BASE,
  trailingSlash: 'always',
  integrations: [
    starlight({
      title: 'volee',
      description: 'See which of your coding agents needs you, from your terminal.',
      defaultLocale: 'root',
      locales: { root: { label: 'English', lang: 'en' }, fr: { label: 'Français', lang: 'fr' } },
      social: [{ icon: 'github', label: 'GitHub', href: REPO }],
      editLink: { baseUrl: `${REPO}/edit/main/docs/` },
      sidebar: sidebar(),
    }),
    voleeSite(),
  ],
});

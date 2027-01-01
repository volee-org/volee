// The site of volee: https://volee-org.github.io/volee/. See site/pages.mjs for its menu.
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import { frenchSpaces } from './site/french.mjs';
import { oneEnglishPage, voleeSite } from './site/integration.mjs';
import { BASE, REPO, sidebar } from './site/pages.mjs';

export default defineConfig({
  site: 'https://volee-org.github.io',
  base: BASE,
  trailingSlash: 'always',
  integrations: [
    oneEnglishPage(), // before the search is made
    frenchSpaces(), // before the search too: it reads the words as the reader sees them
    starlight({
      title: 'volee',
      description: 'volee, the control tower for your coding agents: a coding agent orchestrator that shows who needs you, and checks before it merges.',
      defaultLocale: 'root',
      locales: { root: { label: 'English', lang: 'en' }, fr: { label: 'Français', lang: 'fr' } },
      social: [{ icon: 'github', label: 'GitHub', href: REPO }],
      editLink: { baseUrl: `${REPO}/edit/main/docs/` },
      sidebar: sidebar(),
      customCss: ['./src/styles/tokens.css', './src/styles/docs.css', './src/styles/pictures.css'],
      expressiveCode: { defaultProps: { frame: 'none', wrap: true, hangingIndent: 2 }, styleOverrides: { borderRadius: '0', borderColor: 'var(--line)', codeBackground: 'var(--code)' } },
      disable404Route: true,
      routeMiddleware: './site/route.mjs',
      markdown: { processedDirs: ['./src/architecture', './src/adr'] },
      components: {
        Head: './src/components/Head.astro',
        PageTitle: './src/components/PageTitle.astro',
        LanguageSelect: './src/components/Languages.astro',
        SiteTitle: './src/components/SiteTitle.astro',
        ThemeProvider: './src/components/ThemeScript.astro',
        ThemeSelect: './src/components/ThemeButton.astro',
      },
    }),
    voleeSite(),
  ],
});

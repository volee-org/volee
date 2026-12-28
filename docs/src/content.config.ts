import { defineCollection } from 'astro:content';
import { docsSchema } from '@astrojs/starlight/schema';
import { siteLoader } from '../site/loader.mjs';

export const collections = { docs: defineCollection({ loader: siteLoader(), schema: docsSchema() }) };

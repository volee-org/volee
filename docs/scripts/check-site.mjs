// The site once built: its files, its addresses, and a server that answers as
// GitHub Pages does.

import { createServer } from "node:http";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { extname, join } from "node:path";
import { gzipSync } from "node:zlib";

import { docs } from "./check-pages.mjs";

export const ORIGIN = "https://volee-org.github.io";
export const BASE = "/volee/";
export const dist = process.env.VOLEE_SITE ?? join(docs, "dist");

/** The file an address leads to, as on GitHub Pages; `null` when there is none. */
export function fileOf(path) {
  if (!path.startsWith(BASE)) return path === BASE.slice(0, -1) ? "index.html" : null;
  const inside = decodeURIComponent(path.slice(BASE.length));
  const is = (name) => existsSync(join(dist, name)) && statSync(join(dist, name)).isFile();
  if (inside === "" || inside.endsWith("/")) return is(`${inside}index.html`) ? `${inside}index.html` : null;
  return [inside, `${inside}.html`, `${inside}/index.html`].find(is) ?? null;
}

/** The address of a file: what the reader sees. */
export const addressOf = (file) => BASE + file.replace(/(^|\/)index\.html$/, "$1");

/** Every page of the site, `api/` left out: cargo writes it. */
export function builtPages() {
  if (!existsSync(join(dist, "index.html"))) {
    console.error("The site is not built: run `npm run build` first.");
    process.exit(2);
  }
  return readdirSync(dist, { recursive: true })
    .map((name) => name.replaceAll("\\", "/"))
    .filter((name) => name.endsWith(".html") && !name.startsWith("api/"))
    .sort();
}

const decoded = (text) => text
  .replace(/&#x([0-9a-f]+);/gi, (_, hex) => String.fromCodePoint(Number.parseInt(hex, 16)))
  .replace(/&#(\d+);/g, (_, number) => String.fromCodePoint(Number(number)))
  .replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&lt;/g, "<").replace(/&gt;/g, ">")
  .replace(/&nbsp;/g, " ").replace(/&amp;/g, "&");

/** One page: its anchors, what it links to, where it sends on, and its words. */
export function readPage(file) {
  const html = readFileSync(join(dist, file), "utf8");
  const bare = html.replace(/<!--[^]*?-->/g, "").replace(/(<(script|style)\b[^>]*>)[^]*?<\/\2>/g, "$1</$2>");
  const anchors = new Set();
  const links = [];
  for (const [tag] of bare.matchAll(/<[a-z][^\s>/]*(?:\s+[^\s=>]+(?:=(?:"[^"]*"|'[^']*'|[^\s>]+))?)*\s*\/?>/gi)) {
    const attribute = (name) => {
      const found = tag.match(new RegExp(`\\s${name}=(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`, "i"));
      return found ? decoded(found[1] ?? found[2] ?? found[3]) : null;
    };
    const id = attribute("id");
    if (id) anchors.add(id);
    if (/^<a\b/i.test(tag) && attribute("name")) anchors.add(attribute("name"));
    if (/^<link\b/i.test(tag) && /preconnect|dns-prefetch/.test(attribute("rel") ?? "")) continue;
    for (const name of ["href", "src", "poster"]) {
      const to = attribute(name);
      if (to !== null) links.push({ to, tag: tag.match(/^<([\w-]+)/)[1] });
    }
    for (const one of (attribute("srcset") ?? "").split(",")) {
      if (one.trim()) links.push({ to: one.trim().split(/\s+/)[0], tag: "srcset" });
    }
  }
  const onward = bare.match(/<meta[^>]*http-equiv=["']?refresh["']?[^>]*content=["']\d+;\s*url=([^"']+)["']/i);
  const main = bare.match(/<main\b[^]*<\/main>/i)?.[0] ?? bare.match(/<body\b[^]*<\/body>/i)?.[0] ?? "";
  const text = decoded(main.replace(/<[^>]+>/g, " ")).replace(/\s+/g, " ").trim();
  const everything = decoded(bare.replace(/<[^>]+>/g, " ")).replace(/\s+/g, " ").trim();
  return { file, html, anchors, links, onward: onward ? decoded(onward[1]) : null, text, everything };
}

const TYPES = {
  ".html": "text/html; charset=utf-8", ".css": "text/css", ".js": "text/javascript",
  ".mjs": "text/javascript", ".json": "application/json", ".svg": "image/svg+xml", ".png": "image/png",
  ".webp": "image/webp", ".avif": "image/avif", ".gif": "image/gif", ".jpg": "image/jpeg",
  ".woff2": "font/woff2", ".wasm": "application/wasm", ".xml": "application/xml", ".txt": "text/plain",
  ".ico": "image/x-icon", ".webm": "video/webm", ".mp4": "video/mp4",
};

export function serve(port) {
  const server = createServer((request, response) => {
    const { pathname } = new URL(request.url, "http://localhost");
    const file = fileOf(pathname);
    const folder = file?.endsWith("/index.html") && !pathname.endsWith("/") && !pathname.endsWith(".html");
    if (folder) {
      response.writeHead(301, { location: `${pathname}/` }).end();
      return;
    }
    const found = file ?? (existsSync(join(dist, "404.html")) ? "404.html" : null);
    const type = TYPES[extname(found ?? "")] ?? "application/octet-stream";
    const headers = { "content-type": type, vary: "accept-encoding" };
    const body = found ? readFileSync(join(dist, found)) : "";
    // Texts travel packed, as on GitHub Pages: a page weighs what a reader gets.
    if (/text|javascript|json|xml/.test(type) && /\bgzip\b/.test(request.headers["accept-encoding"] ?? "")) {
      response.writeHead(file ? 200 : 404, { ...headers, "content-encoding": "gzip" }).end(gzipSync(body));
      return;
    }
    // A part of a file, as a browser asks for a film.
    const [, from, to] = /^bytes=(\d+)-(\d*)$/.exec(request.headers.range ?? "") ?? [];
    if (file && from !== undefined && Number(from) < body.length) {
      const part = body.subarray(Number(from), to ? Number(to) + 1 : undefined);
      response.writeHead(206, { ...headers, "accept-ranges": "bytes", "content-range": `bytes ${from}-${Number(from) + part.length - 1}/${body.length}` }).end(part);
      return;
    }
    response.writeHead(file ? 200 : 404, headers).end(body);
  });
  return new Promise((ready) => server.listen(port, "127.0.0.1", () => ready(server)));
}

if (process.argv[1] === import.meta.filename) {
  const port = Number(process.env.PORT ?? 4329);
  await serve(port);
  console.log(`http://127.0.0.1:${port}${BASE}`);
}

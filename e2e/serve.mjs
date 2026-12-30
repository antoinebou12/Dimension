// Static file server for the tests and for development, without dependencies.
// Usage: node serve.mjs <folder> <port>
//        node serve.mjs site <port>
//
// `site` serves the whole website straight from the source folders, so a changed page shows up on
// reload, without `just website-build`. The WASM of a demo still has to be built once.

import { createReadStream, readFileSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { SIGN } from "./folder.cjs";

const TYPES = {
  ".css": "text/css; charset=utf-8",
  ".html": "text/html; charset=utf-8",
  ".jpg": "image/jpeg",
  ".js": "text/javascript; charset=utf-8",
  ".json": "application/json",
  ".mjs": "text/javascript; charset=utf-8",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".wasm": "application/wasm",
  ".webp": "image/webp",
};

const [folder = ".", port = "3000"] = process.argv.slice(2);
const isFolder = (path) => statSync(path, { throwIfNoEntry: false })?.isDirectory() ?? false;

/** Folders to look in, with the start of the address that each one answers. */
function roots() {
  if (folder !== "site") return [["/", resolve(folder)]];
  const repository = fileURLToPath(new URL("..", import.meta.url));
  const names = readFileSync(join(repository, ".github/website-demos.txt"), "utf8");
  const demos = names.split(/\r?\n/).filter((name) => /^\w/.test(name));
  const sources = demos.flatMap((name) =>
    ["demo/wasm-demo", "wasm-demo"].map((part) => [`/${name}/`, join(repository, name, part)]));
  // The hub, and pages that only exist in website/.
  return [...sources.filter(([, path]) => isFolder(path)), ["/", join(repository, "website")]];
}
const ROOTS = roots();
/** Old addresses of the algorithm pages. The website has a copy of website/moved.html at each one. */
const MOVED = folder === "site" ? /^\/learn(?=\/)/ : null;
/** Pages that became two or three. The same file leads to the one that took their place. */
const SPLIT = folder === "site" ? /^\/(demos|learn)\/(wind-suction|text-tools)(\/(index\.html)?)?$/ : null;

/** Path of the file to send, or null. Folders send their index.html, or website/<name>-index.html. */
function find(path) {
  if (SPLIT?.test(path)) return join(ROOTS.at(-1)[1], "moved.html");
  if (MOVED?.test(path)) {
    const page = find(path.replace(MOVED, "/demos"));
    return page?.endsWith(`${sep}index.html`) ? join(ROOTS.at(-1)[1], "moved.html") : null;
  }
  const [, name] = path.match(/^\/(\w+)\/$/) ?? [];
  const page = name && join(ROOTS.at(-1)[1], `${name}-index.html`);
  if (page && statSync(page, { throwIfNoEntry: false })) return page;
  for (const [start, root] of ROOTS) {
    if (!`${path}/`.startsWith(start)) continue;
    const full = resolve(join(root, path.slice(start.length)));
    if (full !== root && !full.startsWith(root + sep)) continue;
    const file = isFolder(full) ? join(full, "index.html") : full;
    if (statSync(file, { throwIfNoEntry: false })?.isFile()) return file;
  }
  return null;
}

createServer((request, response) => {
  let path;
  try {
    path = decodeURIComponent(new URL(request.url, "http://localhost").pathname);
  } catch {
    response.writeHead(400).end();
    return;
  }
  if (folder === "site" && path === SIGN) {
    response.writeHead(200).end();
    return;
  }
  const file = find(path);
  if (!file) {
    response.writeHead(404, { "content-type": "text/plain" }).end("Not found");
    return;
  }
  if (!path.endsWith("/") && file.endsWith(`${sep}index.html`) && !path.endsWith("index.html")) {
    // Without the slash, relative links of the page would point to the wrong folder.
    response.writeHead(301, { location: `${path}/` }).end();
    return;
  }
  response.writeHead(200, {
    "content-type": TYPES[extname(file)] ?? "application/octet-stream",
    "cache-control": "no-store",
  });
  createReadStream(file).pipe(response);
})
  .on("error", (error) => {
    const taken = error.code === "EADDRINUSE";
    console.error(taken ? `Port ${port} is in use. Add another one, for example: node e2e/serve.mjs ${folder} ${Number(port) + 1}. For the tests, set E2E_PORT.` : error);
    process.exit(1);
  })
  .listen(Number(port), "127.0.0.1", () => console.log(`Serving ${folder} on http://localhost:${port}`));

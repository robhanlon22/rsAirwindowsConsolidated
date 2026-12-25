// Check the exact files Pages will serve, including the API links in the suite guide.
import assert from 'node:assert/strict';
import { copyFileSync, cpSync, mkdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const target = process.env.CARGO_TARGET_DIR || 'target';
const pages = join(target, 'pages');
mkdirSync(pages, { recursive: true });
copyFileSync('site/index.html', join(pages, 'index.html'));
cpSync(join(target, 'doc'), join(pages, 'api'), { recursive: true });

const entry = readFileSync(join(pages, 'index.html'), 'utf8');
const guide = 'https://robhanlon22.github.io/rsAirwindows/consolidated/';
assert(entry.includes(`rel="canonical" href="${guide}"`), 'Wrong canonical guide');
assert(entry.includes(`http-equiv="refresh" content="0; url=${guide}"`), 'Wrong redirect');
assert(entry.includes(`<a href="${guide}"`), 'Missing manual link');
assert(entry.includes('<a href="api/rs_consolidated/"'), 'Missing Rust API link');

const api = pathToFileURL(join(pages, 'api') + '/');
for (const [path, title] of [
  ['rs_consolidated/index.html', 'rs_consolidated'],
  ['rs_consolidated_editor/index.html', 'rs_consolidated_editor'],
  ['rs_consolidated/struct.Session.html', 'Session in rs_consolidated'],
  ['rs_consolidated/struct.Block.html', 'Block in rs_consolidated'],
  ['rs_consolidated/trait.Parameters.html', 'Parameters in rs_consolidated'],
]) {
  const page = new URL(path, api);
  const html = readFileSync(page, 'utf8');
  assert(html.includes(`<title>${title} - Rust</title>`), `Wrong API page at ${path}`);
  const styles = [...html.matchAll(/<link rel="stylesheet" href="([^"]+)"/g)];
  const scripts = [...html.matchAll(/<script\b[^>]*\bsrc="([^"]+)"/g)];
  assert(styles.length && scripts.length, `Missing Rustdoc resources in ${path}`);
  for (const [, src] of [...styles, ...scripts]) {
    const asset = new URL(src, page);
    assert(asset.href.startsWith(api.href), `Nonlocal resource in ${path}`);
    const file = statSync(asset);
    assert(file.isFile() && file.size > 0, `Invalid resource ${src} in ${path}`);
  }
}
console.log('Verified the Consolidated guide entry, developer links and Rustdoc resources.');

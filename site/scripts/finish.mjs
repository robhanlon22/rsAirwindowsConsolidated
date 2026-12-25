import { cpSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import { ELEMENT_NODE, parse, walkSync } from 'ultrahtml';

const escapeText = (text) =>
  text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
const catalog = JSON.parse(readFileSync('.cache/catalog.json', 'utf8'));
for (const {
  slug,
  name,
  plugin,
  revision,
  module,
  console: desk,
  signalPath,
  changes,
  parent,
  auStart,
} of catalog) {
  const html = readFileSync('dist/plugins/' + slug + '/index.html', 'utf8');
  assert(html.includes(plugin), 'Missing ' + plugin);
  assert(
    html.includes('CLAP / VST3') &&
      html.includes('cargo run --locked --release -p rs-consolidated-app -- --effect ' + name),
    'Missing native formats or build command for ' + plugin
  );
  assert.equal(
    html.includes('Differences from ' + (parent ?? 'Airwindows')),
    changes.length > 0,
    'Comparison section does not match the notes for ' + plugin
  );
  assert(html.includes(escapeText(signalPath)), 'Missing signal path for ' + plugin);
  for (const preset of [
    'presets/' + plugin + '.aupreset',
    'presets/auv3/' + plugin + '-AUv3.aupreset',
  ]) {
    assert.equal(html.includes(preset), Boolean(auStart), 'Check the link to ' + preset);
    if (auStart) assert(existsSync('dist/' + preset), 'Missing ' + preset);
  }
  if (auStart) {
    assert(html.includes(escapeText(auStart)), 'Missing AU settings for ' + plugin);
  }
  for (const note of changes) {
    assert(html.includes(escapeText(note)), 'Missing comparison text for ' + plugin);
  }
  if (desk) {
    const image = 'screens/' + name + '.png';
    assert(
      html.includes(image) && existsSync('dist/' + image),
      'Missing console preview for ' + name
    );
  }
  const source = 'plugins/' + module + '/src/lib.rs';
  assert(
    html.includes('https://github.com/robhanlon22/rsAirwindows/blob/' + revision + '/' + source),
    'Missing Rust source link for ' + plugin
  );
  assert(
    html.includes('data-pagefind-body') && html.includes('data-slug="' + slug + '"'),
    'Missing search metadata for ' + plugin
  );
}
assert(existsSync('dist/pagefind/pagefind.js'));
assert(
  existsSync('../target/doc/rs_consolidated/index.html') &&
    existsSync('../target/doc/rs_consolidated_catalog/struct.Entry.html'),
  'Run cargo doc first, as described in site/README.md'
);
cpSync('../target/doc', 'dist/api', { recursive: true });
cpSync('../LICENSE', 'dist/LICENSE.txt');
cpSync('node_modules/@fontsource-variable/inter/LICENSE', 'dist/Inter-LICENSE.txt');
cpSync('node_modules/@lucide/astro/LICENSE', 'dist/Lucide-LICENSE.txt');
writeFileSync(
  'dist/api/index.html',
  '<!doctype html><html lang="en"><meta charset="utf-8"><title>Rust API</title><meta http-equiv="refresh" content="0;url=rs_consolidated/"><a href="rs_consolidated/">rsAirwindowsConsolidated library</a></html>'
);
console.log('Verified', catalog.length, 'effect pages and bundled the Rust API reference.');

// Check the HTML that Pages will serve, including links into the Rust reference.
// Reading every generated effect page also catches a moved public asset or slug.
const root = new URL('/rsAirwindowsConsolidated/', 'https://robhanlon22.github.io');
const files = [
  'index.html',
  '404.html',
  'start/index.html',
  'developers/index.html',
  'changelog/index.html',
  'rack/index.html',
  ...catalog.map(({ slug }) => 'plugins/' + slug + '/index.html'),
];
// Inspect actual elements, including external script sources. Text embedded
// in a script or style is not part of the page's links or visible prose.
const pages = new Map();
function inspect(path) {
  if (pages.has(path)) return pages.get(path);
  const html = readFileSync(path, 'utf8');
  const links = [];
  const anchors = new Set();
  walkSync(parse(html), (node) => {
    if (node.type !== ELEMENT_NODE) return;
    const { id, src, href } = node.attributes;
    if (id) anchors.add(id);
    if (src) links.push(src);
    if (href) links.push(href);
    if (node.name !== 'p' && node.name !== 'li') return;
    // A newline across an inline Astro tag can remove the only space between words.
    const paragraph = html.slice(node.loc[0].end, node.loc[1].start);
    const glued = paragraph.match(
      /.{0,16}(?:[\p{L}\d]<(?:a |strong>|code>|em>)|<\/(?:a|strong|code|em)>[\p{L}\d]).{0,32}/u
    );
    assert(!glued, 'Check spacing in ' + path + ' near ' + glued?.[0]);
  });
  const info = { anchors, links };
  pages.set(path, info);
  return info;
}

let checked = 0;
for (const file of files) {
  const page = new URL(file, root);
  for (const attr of inspect('dist/' + file).links) {
    const link = new URL(attr.replaceAll('&amp;', '&'), page);
    if (link.origin !== root.origin || !link.pathname.startsWith(root.pathname)) continue;
    let target = 'dist/' + decodeURIComponent(link.pathname.slice(root.pathname.length));
    if (target.endsWith('/')) target += 'index.html';
    assert(existsSync(target), file + ' links to missing ' + target);
    if (link.hash && target.endsWith('.html')) {
      assert(
        inspect(target).anchors.has(decodeURIComponent(link.hash.slice(1))),
        file + ' has a broken anchor ' + attr
      );
    }
    checked++;
  }
}
console.log('Checked', checked, 'internal links across', files.length, 'manual pages.');

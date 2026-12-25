import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';

process.chdir(fileURLToPath(new URL('..', import.meta.url)));
const read = (file) => readFileSync(file, 'utf8').replaceAll('\r', '');
const effects = JSON.parse(
  execFileSync(
    'cargo',
    ['run', '--locked', '-q', '-p', 'rs-consolidated-catalog', '--bin', 'export_catalog'],
    { encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 }
  )
);
assert.equal(effects.filter((e) => e.console).length, 13, 'Check console previews');
assert.equal(effects.filter((e) => e.recommended).length, 134, 'Check Recommended');
assert.equal(effects.filter((e) => e.latest).length, 311, 'Check Latest');
assert.equal(effects.filter((e) => e.basic).length, 39, 'Check Basic');
const names = new Set(effects.map((e) => e.name));
const slugs = new Set(effects.map((e) => e.name.toLowerCase()));
assert.equal(slugs.size, effects.length, 'Each effect needs a unique URL');

function editorial(file) {
  const data = JSON.parse(read('src/data/' + file + '.json'));
  for (const name of Object.keys(data)) assert(names.has(name), 'Unknown ' + file + ' key ' + name);
  return data;
}

const posts = editorial('posts');
const descriptions = editorial('descriptions');
const guides = editorial('guides');
const technical = editorial('technical');
const auStarts = editorial('au-starts');
// A ledger row can cover a whole family, or several unrelated fixes can
// affect one processor. Keep the listening notes explicit for each member.
const differences = new Map(effects.map(({ name }) => [name, []]));
const ledger = new Set(
  [...read('../validation/rsAirwindows-provenance.csv').matchAll(/^([UI]\d+),/gm)].map(
    (match) => match[1]
  )
);
for (const { records, effects: targets, note } of JSON.parse(read('src/data/differences.json'))) {
  assert(targets.length && note.trim(), 'Empty upstream comparison');
  for (const id of records) assert(ledger.has(id), 'Unknown provenance record: ' + id);
  for (const name of targets) {
    const notes = differences.get(name);
    assert(notes, 'Unknown effect in upstream comparisons: ' + name);
    assert(!notes.includes(note), 'Duplicate upstream comparison for ' + name);
    notes.push(note);
  }
}
const pins = new Set(
  [...read('../Cargo.toml').matchAll(/rsAirwindows", rev = "([0-9a-f]{40})"/g)].map((m) => m[1])
);
assert.equal(pins.size, 1, 'Pin suite dependencies to one revision');
const [revision] = pins;

const plugins = new Set(effects.map((e) => e.plugin));
const catalog = effects.map((effect) => {
  const { name, mono, parent } = effect;
  const base = parent ?? (mono ? name.replace(/mono$/i, '') : name);
  const { category } = effect;
  const post = posts[name] ?? posts[base];
  const guide = guides[name] ?? (mono ? guides[base] : null);
  const summary = descriptions[name];
  const signalPath = technical[name];
  const changes = differences.get(name);
  if (parent) assert(changes.length, 'Missing fork comparison: ' + name);
  assert(category && names.has(base), 'Missing category or parent: ' + name);
  assert(summary?.trim(), 'Missing description: ' + name);
  assert(guide?.trim(), 'Missing listening notes: ' + name);
  assert(signalPath?.trim(), 'Missing signal path: ' + name);
  for (const mention of guide.match(/\brs[A-Za-z0-9]+\b/g) ?? []) {
    assert(plugins.has(mention), 'Unknown plug-in in ' + name + ' guide: ' + mention);
  }
  if (post) {
    assert(
      new URL(post.url).origin === 'https://www.airwindows.com' && post.title,
      'Check ' + name
    );
  }
  return {
    ...effect,
    category,
    post,
    guide,
    signalPath,
    auStart: auStarts[name],
    changes,
    summary,
    base,
    slug: name.toLowerCase(),
    revision,
  };
});
catalog.sort((a, b) => a.name.localeCompare(b.name, 'en', { numeric: true }));
mkdirSync('.cache', { recursive: true });
writeFileSync('.cache/catalog.json', JSON.stringify(catalog));
console.log(
  catalog.length,
  'effects,',
  new Set(catalog.map((e) => e.category)).size,
  'categories,',
  Object.keys(posts).length,
  'blog matches'
);

import { favorites } from './commands';
import { getSaved } from './saved';

function element<T extends HTMLElement = HTMLElement>(id: string) {
  const item = document.getElementById(id);
  if (!item) throw new Error('Missing #' + id);
  return item as T;
}

const query = element<HTMLInputElement>('query');
const filter = element<HTMLSelectElement>('filter');
const sort = element<HTMLSelectElement>('sort');
const notes = element<HTMLInputElement>('notes');
const catalog = element('catalog');
const clear = element('clear');
const message = element('message');
const filters = document.querySelectorAll<HTMLButtonElement>('[data-filter]');
const buildList = element('build-list');
const normalize = (term: string) => term.toLowerCase().replace(/[^a-z0-9]+/g, '');
const entries = Array.from(catalog.querySelectorAll('li'), (row) => {
  const d = row.dataset;
  return {
    row,
    name: d.name!,
    slug: d.slug!,
    category: d.category!,
    recommended: row.hasAttribute('data-recommended'),
    basic: row.hasAttribute('data-basic'),
    latest: row.hasAttribute('data-latest'),
    desk: row.hasAttribute('data-desk'),
    variant: row.hasAttribute('data-variant'),
    controls: Number(d.controls),
    latency: Number(d.latency),
    terms: normalize([d.name, d.category, d.terms, row.querySelector('p')!.textContent].join(' ')),
  };
});

let ordered = entries;
function arrange() {
  ordered = [...entries];
  const key = sort.value;
  if (key === 'reverse') ordered.reverse();
  if (key === 'latency' || key === 'controls') ordered.sort((a, b) => a[key] - b[key]);
  const latency = key === 'latency';
  element('metric').textContent = latency ? 'Samples' : 'Controls';
  for (const e of ordered) {
    const value = e.row.querySelector('.number')!;
    value.textContent = String(latency ? e.latency : e.controls);
    const unit = document.createElement('span');
    unit.className = 'sr';
    unit.textContent = latency ? ' samples of reported latency at 48 kHz' : ' controls';
    value.append(unit);
  }
  catalog.append(...ordered.map((e) => e.row));
}

type Pagefind = {
  filters(): Promise<unknown>;
  search(q: string): Promise<{ filters: { plugin?: Record<string, number> } }>;
};
let searchEngine: Promise<Pagefind> | undefined;
async function findNotes(q: string) {
  const base = document.querySelector<HTMLElement>('[data-base]')!.dataset.base!;
  const script = base + 'pagefind/pagefind.js';
  searchEngine ??= import(/* @vite-ignore */ script).then(async (engine: Pagefind) => {
    await engine.filters();
    return engine;
  });
  // Use the filter counts to find every match without downloading an excerpt for each plug-in.
  const { filters } = await (await searchEngine).search(q);
  return new Set(
    Object.entries(filters.plugin ?? {})
      .filter(([, matches]) => matches > 0)
      .map(([slug]) => slug)
  );
}

let revision = 0;
let timeout: number;
function update(writeURL = true) {
  const current = ++revision;
  clearTimeout(timeout);
  const q = query.value.trim();
  const selected = filter.value;
  const saved = getSaved();
  const savedNames = entries.filter((e) => saved.has(e.name)).map((e) => e.name);
  const terms = q.toLowerCase().split(/\s+/).map(normalize).filter(Boolean);
  if (writeURL) {
    const url = new URL(location.href);
    const params = {
      q,
      category: selected,
      sort: sort.value === 'name' ? '' : sort.value,
      notes: notes.checked ? '1' : '',
    };
    for (const [key, value] of Object.entries(params)) {
      if (value) url.searchParams.set(key, value);
      else url.searchParams.delete(key);
    }
    history.replaceState(null, '', url);
  }
  clear.hidden = !query.value;
  document.querySelector('kbd')!.hidden = !!query.value;
  query.placeholder = notes.checked ? 'Effect or listening note' : 'Name, sound or control';
  for (const button of filters) {
    button.setAttribute('aria-pressed', String(button.dataset.filter === selected));
    if (button.dataset.filter === 'saved')
      button.querySelector('span')!.textContent = String(savedNames.length);
  }
  const collection = element('collection');
  const context = [
    selected === 'recommended' ? 'Chris Johnson’s picks from the Airwindows catalog.' : '',
    selected === 'basic'
      ? 'A small selection of essentials from the original Consolidated browser.'
      : '',
    selected === 'latest'
      ? 'The Latest collection in the original Consolidated release used for this port.'
      : '',
    selected === 'desks'
      ? 'These effects open the same console editor as their individual rsAirwindows plug-ins.'
      : '',
    selected === 'variants'
      ? 'Three alternative takes on ClipOnly3, Mackity and Slew4. The original ports are also available.'
      : '',
    sort.value === 'latency' ? 'Reported latency in samples at 48 kHz with default settings.' : '',
  ]
    .filter(Boolean)
    .join(' ');
  collection.textContent = context;
  collection.hidden = !context;
  buildList.hidden = selected !== 'saved' || savedNames.length === 0;
  if (!buildList.hidden) buildList.querySelector('code')!.textContent = favorites(savedNames);

  function render(matches = new Set<string>()) {
    let count = 0;
    for (const e of ordered) {
      const included =
        selected === '' ||
        selected === e.category ||
        (selected === 'basic' && e.basic) ||
        (selected === 'latest' && e.latest) ||
        (selected === 'desks' && e.desk) ||
        (selected === 'variants' && e.variant) ||
        (selected === 'recommended' && e.recommended) ||
        (selected === 'saved' && saved.has(e.name));
      const found = terms.every((term) => e.terms.includes(term)) || matches.has(e.slug);
      e.row.hidden = !included || !found;
      if (!e.row.hidden) count++;
    }
    const emptySaved = selected === 'saved' && !savedNames.length;
    const label = filter.selectedOptions[0].text;
    element('count').textContent = selected
      ? label + ' (' + count + ')'
      : count + ' effect' + (count === 1 ? '' : 's');
    element('labels').hidden = count === 0;
    const empty = element('empty');
    empty.hidden = count > 0;
    empty.querySelector('h2')!.textContent = emptySaved ? 'Your list is empty' : 'No matches';
    empty.querySelector('p')!.textContent = emptySaved
      ? 'Bookmark an effect to save it in this browser and copy it to Favorites.'
      : 'Try a different effect, control or category.';
  }
  render();
  message.hidden = true;
  if (!notes.checked || !q) return;
  message.hidden = false;
  message.textContent = 'Searching listening notes…';
  timeout = window.setTimeout(async () => {
    try {
      const matches = await findNotes(q);
      if (current !== revision) return;
      message.hidden = true;
      render(matches);
    } catch {
      if (current !== revision) return;
      searchEngine = undefined;
      message.textContent = 'Notes search is unavailable. Showing directory matches only.';
    }
  }, 200);
}

function restore() {
  const params = new URLSearchParams(location.search);
  query.value = params.get('q') || '';
  filter.value = params.get('category') || '';
  sort.value = params.get('sort') || 'name';
  for (const select of [sort, filter]) if (select.selectedIndex < 0) select.selectedIndex = 0;
  notes.checked = params.get('notes') === '1';
  arrange();
  update(false);
}
query.oninput = () => update();
clear.onclick = () => {
  query.value = '';
  query.focus();
  update();
};
notes.onchange = filter.onchange = () => update();
sort.onchange = () => {
  arrange();
  update();
};
element('reset').onclick = () => {
  query.value = '';
  filter.value = '';
  notes.checked = false;
  update();
  query.focus();
};
filters.forEach(
  (button) =>
    (button.onclick = () => {
      filter.value = button.dataset.filter!;
      const top = query.getBoundingClientRect().top;
      if (top < 0) window.scrollBy(0, top - 22);
      update();
    })
);
window.addEventListener('keydown', (e) => {
  if (
    e.key === '/' &&
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    !['INPUT', 'SELECT', 'TEXTAREA'].includes(document.activeElement?.tagName ?? '')
  ) {
    e.preventDefault();
    query.focus();
  }
  if (e.key === 'Escape' && document.activeElement === query) clear.click();
});
window.addEventListener('rs-saved', () => update(false));
window.addEventListener('pageshow', (e) => {
  if (e.persisted) update(false);
});
window.addEventListener('popstate', restore);
restore();

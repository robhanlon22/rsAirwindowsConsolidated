const key = 'rsaw-saved';
let memory: Set<string> | undefined;
export function getSaved(): Set<string> {
  if (memory) return memory;
  try {
    const values = JSON.parse(localStorage.getItem(key) ?? '[]');
    return new Set(Array.isArray(values) ? values : []);
  } catch {
    return new Set();
  }
}
export function toggleSaved(value: string) {
  const values = getSaved();
  if (!values.delete(value)) values.add(value);
  try {
    localStorage.setItem(key, JSON.stringify([...values]));
  } catch {
    memory = values;
  }
  window.dispatchEvent(new Event('rs-saved'));
}
window.addEventListener('storage', (e) => {
  if (e.key === key || e.key === null) window.dispatchEvent(new Event('rs-saved'));
});

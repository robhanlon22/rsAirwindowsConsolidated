export const launch = (name: string) =>
  'cargo run --locked --release -p rs-consolidated-app -- --effect ' + name;

export const favorites = (names: string[]) =>
  names.map((name) => 'favorite=' + name.replace(/^rs/, '')).join('\n');

# rsAirwindowsConsolidated manual

The [manual](https://robhanlon22.github.io/rsAirwindowsConsolidated/)
uses the Astro layout, type, navigation, light and dark themes, effect
directory, saved list and Pagefind search from the rsAirwindows suite.
Run these commands from the workspace root with the pinned Rust toolchain,
Node.js 26 and npm.

```sh
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --all-features --no-deps
cd site
npm ci --ignore-scripts
npm run build
npm run preview
```

Open `/rsAirwindowsConsolidated/` on the preview server. For a quick
layout change use `npm run dev`. A full build adds the Pagefind index,
Rust API and license files and checks the generated links.

## How the directory is built

- [catalog.mjs](scripts/catalog.mjs) runs the workspace’s
  [Rust exporter](../catalog/src/bin/export_catalog.rs). Host order,
  display units, choices, defaults and latency come from the same
  metadata as the DAW plug-ins.
- The [editorial data](src/data) and [processor ledger](../validation/rsAirwindows-provenance.csv)
  follow the rsAirwindows revision in [Cargo.toml](../Cargo.toml). Keep
  the listening notes, signal paths, differences, original article links
  and AU starts in sync with that checkout. The native editor embeds the
  same summaries, guides and signal paths.
- [Get started](src/pages/start.astro) covers installation, the standalone
  player, browser, favorites, notes and Console8 routing. The Rack page
  uses [the module guide](../rack/README.md). The changelog reads the
  root [CHANGELOG.md](../CHANGELOG.md).
- [finish.mjs](scripts/finish.mjs) checks effect names and pages,
  comparisons, source links, commands, AUv2 and AUv3 presets and desk images.
  It also checks local links and anchors in the generated pages.

## Refresh screenshots and presets

On macOS with a Metal display, run from the repository root.

```sh
cargo test --locked -p rs-consolidated-editor previews -- --ignored
cargo run --locked -p rs-consolidated --example au_starts -- --check
```

Inspect `target/previews/` at normal size. Check label spacing, meter
scales, search, menus and the guide. Copy Galactic and the 13 Console
images to [public/screens](public/screens) when the display changes.
The AU presets in [public/presets](public/presets) use Consolidated’s
component ID and state. Omit `--check` to regenerate after reviewing
an intentional change.

Check the built directory on desktop and phone widths, including a
320-pixel viewport. Try the keyboard menu, search in notes, a saved
effect, clipboard commands, both themes and a preset download. The
[workflow](../.github/workflows/rust.yml) publishes `site/dist/` through
GitHub Pages after Linux checks pass on a push to main.

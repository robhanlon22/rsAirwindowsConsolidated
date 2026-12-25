# Consolidated documentation

The [suite manual](https://robhanlon22.github.io/rsAirwindows/consolidated/)
contains the effect directory, listening notes, setup instructions,
Rack guide, Console examples and Audio Unit presets. Its
[site sources](https://github.com/robhanlon22/rsAirwindows/tree/main/site)
also serve the individual effects and rsMeter. The app, plug-ins and
Rack module read the same effect descriptions from
[airwindows-manual](https://robhanlon22.github.io/rsAirwindows/api/airwindows_manual/)
offline.

This repository publishes the [Rust API](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/)
and the [manual entry point](index.html). The [Rust workflow](../.github/workflows/rust.yml)
checks the guide redirect, the developer guide’s engine and editor
links, and the styles and scripts on those Rustdoc pages. Run the same
check from the repository root with Node.js 26. It uses only built-in
modules. Open `target/pages/api/rs_consolidated/index.html` to read the
staged reference.

```sh
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --all-features --no-deps
node site/scripts/finish.mjs
```

## Update examples

Render the editor previews on a Mac with a Metal display.

```sh
cargo test --locked -p rs-consolidated-editor previews -- --ignored
```

Inspect Galactic and all 13 Console desks in `target/previews/` at normal
size. Check label spacing, meter scales, search, menus and the guide.
Submit changed images to the suite’s
[screenshot directory](https://github.com/robhanlon22/rsAirwindows/tree/main/site/public/consolidated/screens).

The [preset generator](../engine/examples/au_starts.rs) creates
Consolidated sessions from eight sets of normalized controls. It writes
one AUv2 and one AUv3 file per effect under `target/presets/`.
With `--check` it compares the generated sessions against the
[downloads](https://github.com/robhanlon22/rsAirwindows/tree/main/site/public/consolidated/presets)
embedded in the pinned manual for tests.

```sh
cargo run --locked -p rs-consolidated --example au_starts -- --check
```

Omit `--check` to generate new files after an intentional change.
Verify the downloads in both [Audio Unit hosts](../validation/README.md)
and update the [changelog](../CHANGELOG.md).

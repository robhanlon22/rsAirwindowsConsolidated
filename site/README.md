# Document Consolidated

The [Consolidated guide](https://robhanlon22.github.io/rsAirwindows/consolidated/)
is part of the shared rsAirwindows manual. Edit the guide in
[docs/manual](../docs/manual/). The manual picks up the text, screenshots,
and Audio Unit presets from the next numbered source release.

This folder publishes the
[Rust API](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/)
and [routes readers to the shared guide](index.html).

| Change | Where to edit |
| --- | --- |
| App, browser, and plug-in setup | [Get started](../docs/manual/start.md) |
| How the processor works and how to test it | [Developers](../docs/manual/developers.md) |
| First Rack patch, browser, and CV controls | [Rack](../docs/manual/rack.md) |
| Effect descriptions, listening exercises, and signal paths | [`airwindows-manual`](https://github.com/robhanlon22/rsAirwindows/tree/main/manual) supplies the shared catalog. Update the [pinned revision](../CONTRIBUTING.md#sync-with-airwindows) to ship changes in the offline browser. |
| Engine behavior, parameters, or host examples | [Engine Rustdoc](../engine/src/lib.rs), [engine guide](../engine/README.md), and [porting notes](../PORTING.md) |
| Editor images and Audio Unit downloads | [Screenshots](../docs/manual/screens/) and [presets](../docs/manual/presets/) |

Keep the heading IDs and standalone HTML comments in the Markdown.
The manual uses the sections between `<!-- downloads -->` and
`<h2 id="install">` in `start.md` for the editor guide. Installation
starts at that heading. Shared instructions fill in the build commands
and plug-in folders. Use `sh` code fences for commands readers
can copy. To preview the complete manual, follow the
[rsAirwindowsDocs instructions](https://github.com/robhanlon22/rsAirwindowsDocs).

## Preview the Rust API

Run these commands at the workspace root with Rust and Node.js 26.
The [staging script](scripts/finish.mjs) uses built-in Node modules.

```sh
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --all-features --no-deps
node site/scripts/finish.mjs
```

Open `target/pages/api/rs_consolidated/index.html`. If you set
`CARGO_TARGET_DIR`, use that folder in place of `target/`. The script
checks the canonical manual URL, redirect, and fallback links. It
checks the engine and editor landing pages, `Session`, `Block`, and
`Parameters`, including their local styles and scripts. The
[Rust workflow](../.github/workflows/rust.yml) runs the same checks.

## Update examples

On a Mac with a Metal display, render the [editor scenes](../editor/src/tests.rs)
from the build you want readers to see. The footer displays its build
number. A numbered source release gives you the corresponding number.

```sh
cargo test --locked -p rs-consolidated-editor previews -- --ignored
```

The renderer feeds a deterministic stereo signal to each processor at
48 kHz. It writes light and dark images to `target/previews/` under
the source root. Check Galactic’s controls and guide at 1,200 × 500,
the offline warnings on DCVoltage and DitherFloat, and all 13 Console
desks at 1,200 × 750. Check label spacing, values, meters, and the
build number. Try live menus and search separately in the app.

Copy the dark Galactic controls and 13 desk images to
[screens](../docs/manual/screens/) with their existing names.
Copy `Galactic-light.png` to [editor](../editor/)
for the light README preview.

## Audio Unit presets

The [generator](../engine/examples/au_starts.rs) builds eight sessions
from [normalized control values](../validation/src/au_presets.rs).
Each has an AUv2 file and an AUv3 file because their subtypes differ.
Compare the generated property lists with all 16 [manual downloads](../docs/manual/presets/)
without changing any files.

```sh
cargo run --locked -p rs-consolidated --example au_starts -- --check
```

For an intentional change, omit `--check` to write files under the
workspace’s `target/presets/`. For example, Biquad produces
`rsBiquad.aupreset` and `auv3/rsBiquad-AUv3.aupreset`. Review the
changes and copy the updated files into `docs/manual/presets/`, keeping
the `auv3/` subdirectory. Run `--check` again, test the same files with
the [Audio Unit hosts](../validation/README.md#check-audio-units), and
update the [changelog](../CHANGELOG.md).

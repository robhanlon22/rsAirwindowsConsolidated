# Consolidated for developers

The app and the CLAP, VST3, AUv2, AUv3, and LV2 plug-ins share a
[Rust processing library](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/).
Follow one adjustment from the editor to the samples, then check the
same signal through the packaged plug-ins.

<h2 id="signal-path">Follow the gain control</h2>

1. Choose [PurestGain](https://robhanlon22.github.io/rsAirwindows/plugins/purestgain/?product=consolidated).
   Its [catalog entry](https://robhanlon22.github.io/rsAirwindows/api/airwindows_manual/struct.Entry.html)
   joins the original browser position to the
   [rsAirwindows control declaration](https://github.com/robhanlon22/rsAirwindows/blob/main/plugins/purest_gain/src/metadata.rs).
   **Gain** spans −40 to +40 dB. **Slow Fade** has its own slot.
2. Type **−6** on the first dial. The
   [editor](https://github.com/robhanlon22/rsAirwindowsConsolidated/blob/main/editor/src/input.rs)
   uses the [display parser](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/trait.Parameters.html)
   to turn the text into 0.425 of the control’s travel. The host
   receives a begin, value, and end gesture for slot 0.
3. Each host callback borrows a
   [Block](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/struct.Block.html)
   from the [Session](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/struct.Session.html).
   It applies the input trim, runs the
   [selected processor](https://github.com/robhanlon22/rsAirwindows/blob/main/plugins/purest_gain/src/lib.rs),
   folds stereo to mono if requested, and applies the output trim. The
   [gain processor](https://github.com/robhanlon22/rsAirwindows/blob/main/dsp/src/purest.rs)
   smooths the multiplier separately from Slow Fade.
4. Change to Galactic. The control thread prepares the reverb and
   publishes its settings together. The audio thread picks it up at a
   buffer boundary. The first slot now controls **Replace**. The four
   global controls keep their positions.

<h2 id="local-checks">Check a change</h2>

Follow [Get started](https://robhanlon22.github.io/rsAirwindows/consolidated/start/#build)
to set up your computer. The library tests exercise both precisions
without opening an audio device.

```sh
cargo test --locked -p rs-consolidated
```

From a full Git clone, check formatting, Clippy, the original registry,
AU presets, and workspace tests. The
[comparison guide](https://github.com/robhanlon22/rsAirwindowsConsolidated/blob/main/validation/README.md)
explains how to run the reference checks.

```sh
cargo xtask check
cargo xtask test
```

<h2 id="host">Test the packaged plug-ins</h2>

Package the app and plug-ins, then load the actual binaries in the test
hosts. They read from `dist/`. On macOS they register AUv2 for that
process. Leave off `--gui` to skip the window checks.

```sh
cargo xtask package
cargo xtask verify --gui
```

The [validation record](https://github.com/robhanlon22/rsAirwindowsConsolidated/blob/main/VALIDATION.md)
lists signals, sample rates and limits of each comparison. The
[porting notes](https://github.com/robhanlon22/rsAirwindowsConsolidated/blob/main/PORTING.md)
cover the original Consolidated host behavior. See the
[processor ledger](https://github.com/robhanlon22/rsAirwindows/blob/main/validation/PROVENANCE.md)
for audio corrections.

### Check the other hosts

On macOS, load the experimental AUv3 controller and check the preset
list, the manual’s AUv3 presets, document recall, scheduled changes,
and native window. Add `-- --headless` to skip the window.

```sh
cargo run --locked -p rs-consolidated-auv3 --example auv3_host
```

On Linux, install Lilv’s command-line tools and run
`cargo xtask verify --lv2-info`. It checks the X11 editor and state
declarations, port order, latency port, and every factory preset
against the shared catalog. A native build also checks the app’s
`--list` and `--version` output. For a 32-bit x86 host on Windows or
Linux, add `--i686` to both the package and verification commands.

For [VCV Rack](https://robhanlon22.github.io/rsAirwindows/consolidated/rack/),
the [Rust routing code](https://github.com/robhanlon22/rsAirwindows/blob/main/rack/core/src/routing.rs)
collects each stereo voice in a small block and sends normalized knob
and CV values to the same processor. The SDK bridge handles Rack’s
widgets, cables, and patch keys. The
[Rack host check](https://github.com/robhanlon22/rsAirwindowsConsolidated/blob/main/validation/rack.cpp)
loads the staged module without adding it to your plug-in folder.

<h2 id="contributing">Contribute</h2>

- Use the [contributing guide](https://github.com/robhanlon22/rsAirwindowsConsolidated/blob/main/CONTRIBUTING.md)
  to update the catalog and preserve saved sessions.
- Use the [upstream sync guide](https://github.com/robhanlon22/rsAirwindowsConsolidated/blob/main/.agents/skills/airwindows-consolidated-sync/SKILL.md)
  to review changes in airwin2rack and the shared rsAirwindows crates.
- See the [editor reference](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated_editor/)
  for the host window and standalone transport.
- Follow the [manual build instructions](https://github.com/robhanlon22/rsAirwindowsDocs)
  to edit a page or preview the site locally.

<h2 id="credits">Sources and credits</h2>

Chris Johnson wrote [Airwindows](https://github.com/airwindows/airwindows),
the [Airwindopedia](https://www.airwindows.com/wp-content/uploads/Airwindopedia.txt)
and the original [plug-in articles](https://www.airwindows.com/).
Paul Walker created [Airwindows Consolidated](https://github.com/baconpaul/airwin2rack).
The browser and directory use its
[collections and categories](https://github.com/robhanlon22/rsAirwindows/blob/main/manual/registry.tsv).
The [Rust catalog exporter](https://github.com/robhanlon22/rsAirwindows/blob/main/manual/src/bin/export_catalog.rs)
supplies the same controls, defaults, and latency as the plug-ins.

See the [MIT license](https://github.com/robhanlon22/rsAirwindowsConsolidated/blob/main/LICENSE)
and [third-party notices](https://github.com/robhanlon22/rsAirwindowsConsolidated/blob/main/THIRD_PARTY.md)
for the plug-ins. The site uses [Inter](https://robhanlon22.github.io/rsAirwindows/Inter-LICENSE.txt)
and [Lucide icons](https://robhanlon22.github.io/rsAirwindows/Lucide-LICENSE.txt).

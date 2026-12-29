# Compare a change

The engine tests run the effects directly. Use them to check a change
to the sound or control values. If a problem appears only in one host,
build and load that plug-in format next. See
[validation results and limits](../VALIDATION.md) for the pass criteria.

| What changed | Start here |
| --- | --- |
| Selection, state, or processing | `cargo test --locked -p rs-consolidated` |
| Rates outside 44.1–192 kHz | `cargo test --locked -p rs-consolidated --test host_rates` |
| Editor or preferences | `cargo test --locked -p rs-consolidated-editor` |
| WAV playback or export | `cargo test --locked -p rs-consolidated-app` |
| Rack routing | `cargo test --locked -p rs-consolidated-rack` |
| Native plug-in | [Load the packaged binaries](#test-the-packaged-binaries) |

Run commands at the [workspace root](../CONTRIBUTING.md). The Rust tests
work in a source release. Only the comparisons with the original source
need the full Git history.

## Compare the original registry and callback

Use a full clone on macOS or Linux with Python 3.11 or later and a
C++17 compiler. Set `CXX` to select the compiler. Both checks read
[the pinned original](../PORTING.md) with `git show` without switching
branches.

```sh
cargo test --locked -p rs-consolidated --test registry registry_matches_upstream -- --exact --ignored
python3 -B validation/original.py
```

The first check [extracts the registry](registry.py) from C++ registration
calls and compares every row with the one embedded in `airwindows-manual`.
A mismatch points to the name, order, category, collection, or mono flag.

The [second driver](original.py) extracts the original base class, six
processors, templated callback, and cubic gain code into a temporary
directory. [The C++ harness](original.cpp) supplies small buffer, bus,
and parameter interfaces. It writes deterministic inputs, settings, and
expected output at the host precision. [The Rust comparison](../engine/examples/original.rs)
checks each sample before the temporary files disappear. Expect
**960 matching renders**.

## Test the packaged binaries

Rebuild the full desktop set so each format comes from the same source.
The [test host](src/main.rs) opens trusted local binaries by path and
uses synthetic audio. It never opens an audio device.

```sh
cargo xtask package
cargo xtask verify --gui
```

To include the five optional effects, replace `cargo xtask` with
`cargo xtask-plus` for both packaging and verification. Use the same
catalog for the plug-ins and the test host.

Omit `--gui` for headless checks. Add `--debug` to both commands for
`dist/debug/`. To check [32-bit x86 plug-ins](../CONTRIBUTING.md#32-bit-hosts)
on Windows or Linux, add `--i686` to both commands. The test host must
report **Testing 32-bit x86 plug-ins**.

The CLAP check deliberately supplies a truncated state stream. The
next save must still describe the original selection. On Windows, the
GUI test repeats the CLAP and VST3 sequence four times on the same
thread. Each format must release its DLL before the next one loads.

For the separate 1 MiB stack check, package the optimized CLAP and VST3
plug-ins first. This test runs without windows.

```sh
cargo test --locked -p rs-consolidated-validation desktop_checks_fit_a_one_mib_thread -- --ignored
```

### Check Audio Units

On macOS, `cargo xtask verify --gui` registers AUv2 in the test process
and loads the eight [AUv2 downloads](../docs/manual/presets/). Run
the [AudioToolbox host](../auv3/examples/auv3_host.rs) separately for
the experimental AUv3 extension.

```sh
cargo run --locked -p rs-consolidated-auv3 --example auv3_host
cargo run --locked -p rs-consolidated-auv3 --features plus --example auv3_host
```

Append `-- --headless` to skip the AppKit window. The host creates the
principal class in process, compares every factory render, and checks
the [AUv3 downloads](../docs/manual/presets/auv3/). Loading an AUv2
preset into AUv3 must leave the current state unchanged. Check both
sets against the [session generator](../site/README.md#audio-unit-presets)
on any platform.

### Check LV2 and editor gestures

Install the [Linux test tools](../CONTRIBUTING.md#linux-build-dependencies).
After packaging, validate the generated Turtle files and ask Lilv to
inspect only this build.

```sh
lv2_validate dist/rsAirwindowsConsolidated.lv2/*.ttl
cargo xtask verify --lv2-info
```

The [discovery check](../xtask/src/lv2.rs) verifies release metadata,
ports, latency, state, X11 support, and all preset names. On a
native build it also checks the app’s `--version` and `--list`. For
x86, use `dist/i686/rsAirwindowsConsolidated.lv2/*.ttl` and add
`--i686` to `verify`.

Use a **private Xvfb display** for the following check. It moves the
pointer and changes focus on the selected display. The `-noreset` flag
keeps the server alive between editors.

```sh
RSAIRWINDOWS_XVFB_DRAG=1 xvfb-run -a -s "-noreset -screen 0 1280x800x24" \
  cargo xtask verify --gui --lv2-info
```

The host checks the first drag, loss of focus, and closing CLAP during
a drag. Add `--i686` to the final command for a 32-bit host.

## Compare Rack routing

Follow the [Rack build instructions](../rack/README.md#build). Keep
`RACK_DIR` set to the matching SDK. The [SDK host](rack.cpp) can load
the staged module without a full clone.

```sh
cargo xtask package rack
cargo xtask verify rack
```

With a full clone, also run the original callbacks.

```sh
python3 -B validation/rack_reference.py
```

The [driver](rack_reference.py) extracts the original port and mode
IDs, block buffers, routing switch, and two process functions.
[The comparison](rack_reference.cpp) feeds identical voltages, trims,
and CV to both implementations. Expect **720 matching cases**. A failure
identifies the rate, mode, block size, CV layout, sample, port, and
channel.

For a [guide preview](rack_guide.cpp), set `RACK_GUIDE_FONT` to a local
TrueType file and rerun the host in a graphical session. For example,
on Ubuntu with the fonts above, run the following command.

```sh
RACK_GUIDE_FONT=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf \
  xvfb-run -a cargo xtask verify rack
```

The SDK’s NanoVG renderer checks line lengths and vertical positions
for every guide. Inspect `rack/build/guide.png` for Galactic.
The module uses Rack’s own font at runtime.

## Trace an effect

Reproduce a sound difference with the same effect, settings, layout,
rate, precision, block size, and starting history.

1. Check the [processor ledger](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/validation/provenance.csv)
   and its [guide](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/validation/PROVENANCE.md)
   for calibration or intentional changes.
2. Compare the direct processor with the [Consolidated session](../engine/README.md).
   If the first difference occurs here, inspect trims, mono folding,
   bypass, and latency before changing the processor.
3. Compare the session with the packaged format. If only one format
   differs, inspect its precision, buffer mapping, and event offsets.
   Include the first differing frame in your [report](../CONTRIBUTING.md#submit-a-pull-request).

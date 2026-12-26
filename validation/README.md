# Compare a change

Use a full Git clone. The original source is read with `git show` at the
[reference revision](../PORTING.md). Neither command checks out another
branch or edits a plug-in folder.

```sh
cargo test --locked -p rs-consolidated --test registry registry_matches_upstream -- --exact --ignored
python3 -B validation/original.py
```

The first command runs [the independent extractor](registry.py) against
the C++ registration calls and compares every row with the registry
embedded in the pinned `airwindows-manual` crate. It also checks the
ordering, collections and mono flags.

The second command copies the original base class, six processor pairs,
the full templated callback body and the cubic gain code into a temporary
directory. [original.cpp](original.cpp) supplies the small buffer, bus
and parameter interfaces the callback uses. It writes deterministic
inputs, settings and expected samples at the host precision. The
[Rust comparison](../engine/examples/original.rs) checks every output
sample before the temporary directory is released. Set `CXX` to select
another C++17 compiler.

The direct Rust tests require neither Git history nor C++ fixtures.

```sh
cargo test --locked -p rs-consolidated
cargo test --locked -p rs-consolidated-editor
cargo test --locked -p rs-consolidated-rack
```

## Test the packaged binaries

```sh
cargo xtask package
cargo xtask verify --gui
```

Add `--debug` to both commands to test the packages in `dist/debug/`.
The [host](src/main.rs) loads local binaries by path. It uses
synthetic inputs and opens no audio device. On macOS the Audio Unit is
registered in that process. Omit `--gui` to skip native windows. The
CLAP rejection check deliberately supplies a truncated state stream.
The following save must still describe the original selection.
On Windows, `--gui` runs four CLAP and VST3 passes on the same UI
thread. Each pass opens each editor twice and checks that the DLL
loads and unloads before the next format starts.

To check the host on a 1 MiB stack, run this after packaging. It runs
the same CLAP and VST3 comparisons without opening windows.

```sh
cargo test --locked -p rs-consolidated-validation desktop_checks_fit_a_one_mib_thread -- --ignored
```

For the experimental AUv3, run the [AudioToolbox host](../auv3/examples/auv3_host.rs)
on macOS. It creates the principal class in the current process, loads
the manual’s AUv3 presets, rejects the matching AUv2 files and compares
all 568 factory renders with the engine. Add `-- --headless` to skip the AppKit window.

```sh
cargo run --locked -p rs-consolidated-auv3 --example auv3_host
```

On Linux, install `lilv-utils` and add `--lv2-info`. The [metadata
check](../xtask/src/lv2.rs) uses a temporary LV2 search path. It checks
the release, ports, latency, state and X11 UI, then compares every preset
name with the manual. For native builds it also checks the standalone
app’s `--version` and `--list` output. The audio test also opens the
plug-in without a URI mapper. It checks every sample against the engine,
checks for `LV2_STATE_ERR_NO_FEATURE` on unmapped state calls, then
supplies a mapper only during save and restore.

CI also checks the project, port and preset definitions with
`lv2_validate dist/rsAirwindowsConsolidated.lv2/*.ttl`. On Debian and
Ubuntu, install `lv2-dev` and `sordi` for this check. For the x86 build
use `dist/i686/rsAirwindowsConsolidated.lv2/*.ttl`.

For [32-bit x86 plug-ins](../README.md#32-bit-windows-and-linux-hosts),
run `cargo xtask package --i686` and `cargo xtask verify --i686 --gui`.
The validation program runs as a 32-bit process. Use `cargo xtask archive
--i686` to package the verified plug-ins and notices from `dist/i686/`.

Use X11 or Xvfb for Linux editor checks. Test the first drag, focus
loss and closing a CLAP editor mid-drag on a **private Xvfb display**.
The opt-in flag sends pointer events to the display. Add `--i686` to
check the 32-bit build.

```sh
RSAIRWINDOWS_XVFB_DRAG=1 xvfb-run -a -s "-noreset -screen 0 1280x800x24" cargo xtask verify --gui --lv2-info
```

With a matching Rack SDK, run the [separate host](rack.cpp) using
`cargo xtask package rack` followed by `cargo xtask verify rack`.
See [the Rack guide](../rack/README.md#build) for prerequisites.

To run the host with the original Rack callbacks as well, use a full
clone and keep `RACK_DIR` set. This is the check used by the Rack jobs.

```sh
cargo xtask package rack
python3 -B validation/rack_reference.py
```

The [driver](rack_reference.py) extracts the original port and mode IDs,
block buffers, routing switch and two process functions. The
[comparison](rack_reference.cpp) feeds the original and the staged
module identical voltages, trims and CV. A mismatch reports the rate,
mode, block size, CV layout, sample, port and channel. The original
sources live in a temporary directory and stay out of the archive.

For the optional [guide preview](rack_guide.cpp) run the same check with
a local TrueType font in a graphical session. On Linux you can also use
Xvfb with software OpenGL.

```sh
RACK_GUIDE_FONT=/path/to/font.ttf cargo xtask verify rack
```

It uses the SDK’s NanoVG renderer to check line lengths and vertical
positions for every article. Inspect `rack/build/guide.png` for the
Galactic example. The module uses Rack’s own font at runtime.

## Trace an effect

See the [shared processor ledger](https://github.com/robhanlon22/rsAirwindows/blob/aa7fed630459ddf105f5b4fe6f0e39a7ecf6d5d8/validation/provenance.csv)
and its [guide](https://github.com/robhanlon22/rsAirwindows/blob/aa7fed630459ddf105f5b4fe6f0e39a7ecf6d5d8/validation/PROVENANCE.md).
The manual checks each referenced record when it builds. To investigate
a sound difference, start with the same effect, parameters, sample rate,
precision, block size and starting history. Compare a direct processor
with the session before comparing two native wrappers.

See [VALIDATION.md](../VALIDATION.md) for the coverage of each check and
[PORTING.md](../PORTING.md) for intentional differences.

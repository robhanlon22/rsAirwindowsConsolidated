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

To check the host on a 1 MiB stack, run this after packaging. It runs
the same CLAP and VST3 comparisons without opening windows.

```sh
cargo test --locked -p rs-consolidated-validation desktop_checks_fit_a_one_mib_thread -- --ignored
```

For the experimental AUv3, run the [AudioToolbox host](../auv3/examples/auv3_host.rs)
on macOS. It creates the principal class in the current process, loads
the manual’s AUv3 downloads and compares the public render block with
the engine. Add `-- --headless` to skip the AppKit window.

```sh
cargo run --locked -p rs-consolidated-auv3 --example auv3_host
```

On Linux, install `lilv-utils` and run `python3 -B validation/lv2.py`.
It creates a temporary LV2 search path and matches the presets reported
by Lilv with the current app’s `--list` output. Use X11 or Xvfb for
the editor checks.

```sh
xvfb-run -a -s "-screen 0 1280x800x24" cargo xtask verify --gui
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

See the [shared processor ledger](https://github.com/robhanlon22/rsAirwindows/blob/3640dbe0fb2d6bd034cf4fe7f1a3cb56424c16f7/validation/provenance.csv)
and its [guide](https://github.com/robhanlon22/rsAirwindows/blob/3640dbe0fb2d6bd034cf4fe7f1a3cb56424c16f7/validation/PROVENANCE.md).
The manual checks each referenced record when it builds. To investigate
a sound difference, start with the same effect, parameters, sample rate,
precision, block size and starting history. Compare a direct processor
with the session before comparing two native wrappers.

See [VALIDATION.md](../VALIDATION.md) for the coverage of each check and
[PORTING.md](../PORTING.md) for intentional differences.

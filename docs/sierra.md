# Build Consolidated for macOS Sierra

This one-off port targets **VST3 and AUv2 in a 64-bit Intel DAW on macOS
10.12**. Build 431 passed audio, state and editor checks under Rosetta on
a newer Mac. A run on Sierra itself is still unconfirmed.

Work in a fresh directory on a recent Mac with Xcode. Keep the normal
release build, plug-in IDs, parameter order, state format and DSP intact.
The key change is how the editor draws. Setting `MACOSX_DEPLOYMENT_TARGET`
alone leaves calls to APIs that Sierra lacks.

## Start from the matching sources

Download `rsAirwindowsConsolidated-431.tar.gz` from
[release 431](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v431).
It carries the build number used by Cargo and the Audio Unit. GitHub's
automatic source archive reports build 0. Use Rust 1.101.0 with
`rustup target add x86_64-apple-darwin --toolchain 1.101.0`.

If you have the separate `rsAirwindowsConsolidated-431-Sierra-build-kit.zip`,
follow `port/README.md` with Python 3.12 or later. Its `prepare.py` checks the
two input archives and applies the changes below. Its `package.py` stages
and signs the bundles. The kit is local to the original build. The
following notes describe how to make the changes without it.

For another release, use its own numbered archive, Rust toolchain,
rsAirwindows revision from `Cargo.toml` and Baseview version from
`Cargo.lock`. Review the changed editor and validation code before
adapting the recipe. Check new archive digests against their publishers.

## Replace the drawing backend in the scratch build

1. **Use AppKit's drawing cycle.** Unpack a private copy of
   [Baseview 0.4.2](https://crates.io/crates/baseview/0.4.2) and use
   it as a path dependency of the local editor crate. In Baseview's
   `src/platform/macos/{view,context,waker}.rs`, route
   redraw requests through `setNeedsDisplay(true)`. Call `trigger_frame`
   inside `draw_rect`. If another redraw was requested during painting,
   schedule it for the next pass. Remove display link setup, callbacks
   and teardown, including the selector registration in
   `src/wrappers/appkit/view/implementation.rs`. Sierra has no
   `NSView.displayLinkWithTarget:`.
2. **Keep the existing child view.** Take the scene driver from
   [the pinned rsAirwindows bridge](https://github.com/robhanlon22/rsAirwindows/blob/664f5762c80217279059a587407a2b4ff2d9a60c/gpui/src/lib.rs).
   Keep the host's event loop, input, focus, resize callbacks and 33 ms
   timer. Retain the timer handle. Hide the child itself and suspend
   drawing while hidden. Guard appearance matching with
   `@available(macOS 10.14, *)` and avoid linking the newer
   `NSAppearanceNameDarkAqua` constant. On Sierra, check for vibrant
   dark and otherwise use the light palette.
3. **Reuse the console desks.** In a local editor crate, keep the
   [desk, layout, meter and unit code](https://github.com/robhanlon22/rsAirwindows/tree/664f5762c80217279059a587407a2b4ff2d9a60c/editor/src)
   and the original palette. Keep `airwindows-dsp` and `airwindows-panel`
   on the same revision as the engine. Implement the canvas primitives
   with Core Graphics and cache labels as Core Text lines. Borrow the current
   `CGContext` only inside `drawRect:`. Save and restore its state,
   scale by the layout scale divided by the backing scale, clip nested
   desks and flip the text matrix for the flipped view. Compile the
   Objective-C drawing code with `-fobjc-arc` and
   `-Werror=unguarded-availability`. Link AppKit, Core Graphics,
   Core Text and Foundation.
4. **Connect the browser.** In `editor/Cargo.toml`, point
   `airwindows-editor` at the local crate and drop the direct
   `airwindows-gpui` dependency. Re-export the patched Baseview so
   `editor/src/input.rs` and `window.rs` use the same event types.
   Have `paint.rs` draw directly into that canvas. Leave the engine
   and both native adapters untouched.

## Build and package

From the extracted Consolidated root, use a fresh target directory.
Allow Cargo to record the local path dependencies in this scratch copy.

```sh
export CARGO_TARGET_DIR="$PWD/target"
export MACOSX_DEPLOYMENT_TARGET=10.12
export CARGO_TARGET_X86_64_APPLE_DARWIN_RUSTFLAGS="-C target-cpu=core2 -C link-arg=-Wl,-no_fixup_chains"
cargo build --release --target x86_64-apple-darwin \
  -p rs-consolidated-vst3 -p rs-consolidated-au
```

Stage the two libraries from `$CARGO_TARGET_DIR/x86_64-apple-darwin/release`
under `dist/`. Inside each bundle, copy the library to
`Contents/MacOS/rsAirwindowsConsolidated` and write `Contents/Info.plist`.

| Library | Bundle | Bundle ID |
| --- | --- | --- |
| `librs_consolidated_vst3.dylib` | `rsAirwindowsConsolidated.vst3` | `rsAirwindows.Consolidated.vst3` |
| `librs_consolidated_au.dylib` | `rsAirwindowsConsolidated.component` | `rsAirwindows.Consolidated.au` |

Use the release's [product constants](../product/src/lib.rs) and
[Mac metadata](../xtask/src/macos.rs). The [shared packager](https://github.com/robhanlon22/rsAirwindows/blob/664f5762c80217279059a587407a2b4ff2d9a60c/packaging/core/src/macos/desktop.rs)
writes a minimum of `14.0`. Set `LSMinimumSystemVersion` to `10.12`
in both plists before signing. For AUv2 preserve `aufx / Z3OG / rsAw`,
`rsAirwindowsConsolidatedFactory` and the build number shifted left
16 bits. Include the licenses and dependency notices in `Contents/Resources`.

## Check the result

Run these commands on the staged copies. Changing the install name
invalidates any existing signature, so sign the finished bundles last.

```sh
for ext in vst3 component; do
  bundle="rsAirwindowsConsolidated.$ext"
  exe="dist/$bundle/Contents/MacOS/rsAirwindowsConsolidated"
  chmod +x "$exe"
  install_name_tool -id "@rpath/$bundle/Contents/MacOS/rsAirwindowsConsolidated" "$exe"
  plutil -lint "dist/$bundle/Contents/Info.plist"
  plutil -extract LSMinimumSystemVersion raw -o - "dist/$bundle/Contents/Info.plist"
  lipo -archs "$exe"
  vtool -show-build "$exe"
  nm -um "$exe"
  codesign --force --sign - --timestamp=none "dist/$bundle"
  codesign --verify --strict "dist/$bundle"
done
```

Expect `x86_64` and `LC_VERSION_MIN_MACOSX` with version `10.12`. The SDK
version can be newer. Check required imports against the 10.12 SDK.
Review Objective-C selectors in the source too. They can pass these
checks and still crash an older host when it opens the editor.

In the scratch [test host](../validation/src/main.rs), replace the
full desktop bundle check and `desktop(&root, gui)?` with
`vst::check(&native(&root, "vst3"), gui)?;`. Keep the existing
`au::check` call. The normal host also expects CLAP and the app.

```sh
cargo build --locked --release --target x86_64-apple-darwin \
  -p rs-consolidated-validation
"$CARGO_TARGET_DIR/x86_64-apple-darwin/release/rs-consolidated-validation" --gui
```

On the destination Mac, scan each format in a 64-bit DAW. Play audio,
drag a control, resize and reopen the editor, then save and reload the
session. To exercise a console, select **All effects** and search for
**ConsoleX3**. From **Recommended**, the first Return can widen the
search and the second selects the effect. Record the OS, DAW and formats
actually tested.

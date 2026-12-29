# Process audio with the Consolidated engine

The Consolidated engine runs one Airwindows effect at a time in a Rust
program. You can change the effect as the audio plays.

A [`Session`](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/struct.Session.html)
owns one effect’s controls, history, meters, and editor size. Clone its
handle to connect a view to the same sound. Create a new session for a
second track. If you only need to search the catalog, use
[`rs_consolidated::catalog`](src/catalog.rs) without allocating a processor.
Use `entries()` or `find(name)` to get an effect compiled into the current
build. Enable `--features plus` to add the five rsAirwindowsPlus effects.
If a saved key is absent, `restore` leaves the session intact.

## Use the engine

The engine is the `rs-consolidated` package in this workspace. Use the
same [pinned dependencies](../Cargo.toml) for `airwindows-dsp` and
`airwindows-manual` so the entry and precision types match.

The [Rust example](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/#change-the-reverb-mix-halfway-through-a-block)
changes Galactic’s reverb mix halfway through a block. Run it with
`cargo test --locked -p rs-consolidated --doc`. The
[`Parameters` trait](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/trait.Parameters.html)
parses displayed units. Slot `4` in Rust is control `5` on the
[command line](../app/README.md#enter-control-values).

## Set up the session

On a control thread, call `Session::activate` with a rate from 44.1 to
192 kHz and a [layout](src/lib.rs). A successful activation prepares a
fresh history and returns the initial latency in host frames. `None`
means the rate was rejected. The previous activation stays intact.

| Layout | Input | Output |
| --- | --- | --- |
| `Stereo` | Left and right | Both processed channels |
| `MonoToStereo` | Left copied to both sides | Both processed channels |
| `Mono` | Left copied to both sides | Left or the mean of both, in the left buffer |

Call `select` to change effects. It resets the effect controls to their
defaults and keeps the instance controls. Use `state` to save a session
and `restore` to apply it. These operations can lock or allocate. Keep
them, display parsing, and the last handle’s destruction off the audio
thread.

## Render a block

Borrow one [`Block`](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/struct.Block.html)
per callback. `Session::block` returns `None` before activation or while
another block is live. A host should handle that case immediately, for
example by clearing its outputs. The block keeps its own effect even
if the editor selects another one during the callback.

Supply equal-length `f64` slices, including a right scratch buffer for
mono. `Precision::Single` selects the processor’s single-precision path
with widened storage. `Precision::Double` keeps double precision.

- **One segment.** Call `render` with `0` as the final argument.
- **Timed controls.** Call `automate` with sorted triples of zero-based
  frame offset, slot, and normalized value. At a given frame, the last
  valid value for each slot wins. A zero-frame flush applies edits
  without advancing the effect.
- **Separate segments.** Use `set` on the block between calls to `render`.
  Pass the number of frames still to come in the **whole callback**.
  Splitting 64 frames into 16, 32, and 16 means passing 48, 16, and 0.
  The processor can then finish a block-relative ramp at the right time.

Dropping the block returns its prepared processor to the session.
A later callback can pick up a replacement prepared by the control thread.

## Report latency

Recheck `Session::latency` after a selection or a setup control changes.
Hosts compensate in samples at the project rate. CLAP uses
`activate_with_conversion` to accept 1 kHz to 1 MHz and
[convert rates outside the native range](../PORTING.md#clap-sample-rates-and-delay).

If compensation must stay fixed until reactivation, call
`Block::hold_latency` on every callback and request a restart when
`Session::latency_changed` is true. Two different processor delays can
round to the same host frame. Comparing only the reported numbers misses
that case. While a change is pending, the engine sends dry audio at the
negotiated delay.

[API reference](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/) ·
[Session format](../PORTING.md#saved-sessions-and-automation) ·
[Engine tests](tests/engine.rs)

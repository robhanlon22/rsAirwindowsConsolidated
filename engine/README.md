# The Consolidated engine

Use [airwindows-manual](https://robhanlon22.github.io/rsAirwindows/api/airwindows_manual/) to browse without
instantiating any effects. A [Session](src/lib.rs) owns the selection,
normalized controls, meter feed and editor size. Each instance processes
one effect at a time.

```rust
use airwindows_dsp::Precision;
use rs_consolidated::{Layout, Parameters, Session};
use airwindows_manual::find;

let gain = find("PurestGain").expect("catalog entry");
let session = Session::new(gain);
session.set(0, gain.parse(0, "-6").expect("gain in dB"));
let delay = session.activate(48_000., Layout::Stereo).expect("supported rate");
assert_eq!(delay, 0);

let mut left = [0.25; 64];
let mut right = [-0.25; 64];
{
    let mut block = session.block().expect("one audio thread");
    block.render(Precision::Double, &mut left, &mut right, 0);
}
session.select(find("Galactic").expect("reverb"));
```

Use the workspace dependencies in [Cargo.toml](../Cargo.toml) to keep
the suite types consistent. Clone a session to share its controls with
the editor. Create separate sessions for independent histories. Prepare,
select, save, restore and release the last handle off the audio thread.

## Render a block

Use `Session::activate` for native rates of 44.1–192 kHz. CLAP uses
`Session::activate_with_conversion` for 1 kHz to 1 MHz. It preserves
the native path and [converts other rates](../PORTING.md#clap-sample-rates-and-delay).
Offsets and delay are always in host samples.

Use equal-length left and right buffers even for mono. The right buffer
is scratch space for a mono output.
`Precision::Single` selects the processor’s single-precision path with
widened storage. `Precision::Double` keeps the double path.

Acquire one block for a callback. Pass zero remaining frames when
rendering the whole callback. For segmented input, pass the number
of frames following each segment. Alternatively use `Block::automate`
with sorted `(sample_offset, slot, normalized_value)` tuples. A block
pins the effect and controls while the UI prepares a replacement.

Read `Session::latency` after a selection or setup change. The host
owns compensation. For a format that needs reactivation, call
`Block::hold_latency` on each callback and request a restart when
`Session::latency_changed` returns true. This includes changes to the
processor delay that round to the same host sample.
Keep the audio thread free of display parsing and host
queries. [Porting notes](../PORTING.md) describe the control map and
saved state. The [direct tests](tests/engine.rs) provide more examples.

# Validation

Consolidated combines the original browser’s collections with the
rsAirwindows processors. The tests compare each part with the project
that supplies it. To repeat a check, use the
[comparison guide](validation/README.md).

| Question | Reference |
| --- | --- |
| Does the browser preserve the original collections? | The registration calls in airwin2rack at `3117e4a` |
| Does Consolidated route and scale the signal as before? | The original C++ callback with deterministic inputs |
| Does each selection run the right processor? | A separately activated Rust processor from the pinned suite or Plus |
| Does the host get the expected audio and state? | A fresh session outside the packaged plug-in |

The [porting notes](PORTING.md) describe intentional differences. The
[suite’s validation record](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/VALIDATION.md)
covers comparisons of the individual processors with Chris Johnson’s
originals.

## Reference renders

### Browser and engine

[Registry tests](engine/tests/registry.rs) compare all 537 original
registrations by name, category, order, mono flag, and collection.
The default catalog has 565 entries, including 13 Console desks. Plus
appends 11 entries for a total of 576. The tests check their order
and look for duplicate session keys and AUv3 preset numbers. Search
covers a category, a control name, a prefixed name, and an empty
favorites list.

The [C++ comparison](validation/original.cpp) covers 960 renders of
23 frames each. It uses different left and right patterns so a swapped
channel cannot pass by coincidence. Every sample must match at the host
precision. Both Clang on macOS and GCC on Linux have matched.

| Dimension | Cases |
| --- | --- |
| 6 effects | BitShiftGain, BitShiftPan, LeftoMono, RightoMono, DCVoltage, PurestGain |
| 4 rates | 44.1, 48, 96, and 192 kHz |
| 2 precisions | Single and double |
| 4 channel choices | Stereo, mono to stereo, mono left, and mono average |
| 5 settings | Unity, inside the unity region, nonzero trims, output silence, and bypass |

The harness substitutes small buffer and bus interfaces for JUCE.
It exercises the original callback. To check every selection, the
[Rust engine test](engine/tests/engine.rs) runs a 63-frame factory
block through every linked processor at the four rates in both
precisions. It checks identical output against the direct Rust kernel,
finite samples, reported latency, and zero measured heap activity.

The Plus tests also run both texture filters past their analysis delay
with nonzero gain changes. [Recall tests](engine/tests/recall.rs) load
v437 states for the three moved effects. They check the saved controls
and delay with Plus and verify that a missing key leaves the session
unchanged in the default build. A six-control SpectralRuin state
recalls Restore at 62.5% and Link at 87.5%. Both builds reject the old
four-control state without changing the session or its generation.
With Restore at zero, 64× drive, 187.5 Hz tuning, 0% Ruin and fully
wet output, the test checks the first sample and the level of a 375 Hz
tone after the 256-sample window fills at 48 kHz in both precisions.

[Session tests](engine/src/lib.rs) cover a change during rendering and
a paused write to a recycled bank. The current callback keeps its effect.
An obsolete edit must fail even if the replacement control has the same
value. Malformed or truncated state must preserve the current selection.
Other cases cover grouped automation, bypass, and latency changes.

### WAV playback and export

The [export tests](app/tests/offline.rs) and [WAV reader tests](app/src/wave.rs)
use mono and stereo files, including 24-bit PCM at 96 kHz. They compare
displayed and normalized controls, account for the reported delay and
tail, and verify that failed reads leave no partial file. Reusing an
output name must leave the existing file intact.

The [playback tests](app/src/audio.rs) use a 317-frame stereo loop with
different channel levels. They cover 44.1 kHz playback without conversion,
44.1 → 48 and 96 kHz, 96 → 44.1 and 48 kHz, and 32 → 192 kHz. After
the converter settles, the last 4,096 frames of a 16,384-frame capture
must retain both levels within 0.001. A paused callback consumes no
frames. Disconnecting the consumer must let the worker exit.

## Native plug-ins

The [desktop test host](validation/src/main.rs) loads local binaries by
path. It uses [asymmetric synthetic input](validation/src/input.rs) and
a [separate reference](validation/src/reference.rs). The 2,051-frame
test buffers live on the heap before processing begins. The eight native
rates are 44.1, 47.952048, 48, 88.2, 96, 132.3, 176.4, and 192 kHz.
The small-stack check runs CLAP and VST3 without windows on a thread
with a 1 MiB stack.

| Format | What must work |
| --- | --- |
| [CLAP](validation/src/clap.rs) | Catalog state and parameters, three bus layouts, both precisions, timed edits, truncated streams, restart, and delayed dry audio |
| [VST3](validation/src/vst.rs) | Component and controller, per-effect state round trips and parameter displays, short reads, stepped bypass, interpolated trims, repeated endpoints, invalid queue entries, and editor sizing |
| [AUv2](validation/src/au.rs) | Process-local registration, parameter and property queries, single and double precision, preset loads, render callbacks on both scopes, and Cocoa view sizing |
| [LV2](validation/src/lv2.rs) | State round trips for all entries, invalid state, crossed channels, and a resize before the first idle callback |

The Plus CLAP host turns down Texture on both detectors and drives
SpectralRuin at 64×. It compares each sample with a fresh engine through
automation, bypass, and precision changes. It then resets SpectralRuin
and sends Restore to zero at the first frame. The original 375 Hz
test must still pass with Link at 87.5%. Switching from SpectralRuin
to Galactic at 48 kHz must keep the dry signal undelayed until the host
restarts to compensate for Galactic.

The AUv2 host also pulls PurestGain at unity with `AudioUnitRender`.
At 48 kHz a silent block of 128 frames precedes two stereo ramps with
opposite polarity. The host checks every sample and the silence flag,
then replaces the input callback on global scope and repeats the test.
With `--gui`, measuring a spare view must leave the session size alone.
The host attaches a second view, resizes it and checks the next opening.

Gestures have separate checks for retries across selection and document
changes. The [LV2 metadata check](xtask/src/lv2.rs) uses Lilv to discover
46 ports, state, the X11 UI, and a named preset for each effect.
The audio host also runs without a URI mapper. Unmapped state calls must return
`LV2_STATE_ERR_NO_FEATURE`. Providing the mapper at creation or only
during save and restore must work.

### Windows and Linux

A 32-bit test host loads the x86 binaries in `dist/i686/` and repeats
the audio and state comparisons. The packager checks the PE or ELF
architecture and VST3 path. The host derives paths independently.
CI also runs the catalog-wide engine and allocation tests inside a
32-bit process.

On Windows, the GUI check loads CLAP and VST3 in turn, opens each
editor twice, and verifies that the DLL leaves the process before the next
format loads. Four passes exercise this sequence on one UI thread.

Linux jobs check each Turtle file with `lv2_validate` and run both
architectures on private Xvfb displays. They inspect pixels, resize,
and reopen each editor. The [pointer check](validation/src/gesture.rs)
holds the first press across keyboard focus transfer. It drags Galactic’s
**Replace** dial in CLAP and VST3 and a ConsoleX3 fader in LV2.

The editor tests drag each of the 13 reflowed desks with and without the
browser, at fractional display scales. A scene built without GPU textures
checks that reflow during painting ends a drag exactly once and preserves
the current value. The X3 engine test uses both precisions and both
variants to verify the pre-fader tape lamp follows the input and drive
and clears when tape drive returns to zero. The CLAP host checks the
same scale factor twice, destroys and recreates the editor at that scale,
then returns to unity on Windows and Linux.

Releasing the mouse must end the gesture. On reopen, losing focus must
end it before release. Destroying the CLAP editor mid-drag must end the
gesture and unregister the timer without another tick.

### macOS and AUv3

The host reads five bundle property lists with `plutil`. It independently
checks identifiers, version fields, Audio Unit subtypes and factories,
and the AUv3 principal class.

The [session generator](engine/examples/au_starts.rs) checks the
[16 manual presets](docs/manual/presets/) against sessions built from
normalized controls. The AUv2 host loads all eight AUv2 files through
`ClassInfo`, reads the saved state, and checks the selected effect.

The [AUv3 host](auv3/examples/auv3_host.rs) creates the principal class
in process.
It compares all factory parameter trees and stereo renders at 48 kHz.
It checks retained controls, document recall, eight AUv3 presets, and
rejection of the eight AUv2 counterparts. The Plus build also checks
latency notifications when Madoggy’s oversampling changes.

Galactic runs in three planar `f32` layouts at eight rates. The host checks
borrowed and supplied buffers, crossed inputs, bypass, and zero measured
Rust heap activity. A scheduled trim ramp crosses two callbacks. The
provider must report the destination while the saved session contains
the last rendered value. The test allows AudioToolbox’s cached getter
to refresh without rendering another sample. Ramps on menus and switches
must leave their values unchanged.

The AppKit check attaches, resizes, detaches, and reopens the editor.
System extension discovery and out-of-process hosting require separate
checks in an actual host.

### VCV Rack 2

The [original Rack comparison](validation/rack_reference.cpp) runs
DCVoltage and BitShiftPan through six modes, five block sizes, three CV
layouts, and four rates. All 720 cases must match the original output
voltages and channel counts. Each spans four blocks with changing audio
and trims. CV returns to the same value at each block boundary to isolate
when the module samples it from how the processor smooths a change.
MixMaster cases use two full input cables.

[Rust tests](rack/src/tests.rs) compare all selections at 48 kHz,
including the 15 samples of buffering for a 16-frame block. They check
changing CV targets, all 16 pair counts, short and odd cables, mono CV
fan-out, per-channel CV, gain, and allocations during voice replacement.

The [SDK host](validation/rack.cpp) checks registration, patch recall,
16 channels, four rates, malformed routing and block sizes, and the last
faders of ConsoleX3 and ConsoleXPre. When a name is missing, the host
checks for silence and a round-trip of the original selection. The optional
[NanoVG preview](validation/rack_guide.cpp) checks all guide layouts with
a supplied font. Testing Rack’s window, scrolling, and cable gestures
requires Rack itself.

## Independent validators

[clap-validator 0.4.1](https://github.com/free-audio/clap-validator/tree/0.4.1)
ran 44 checks on the macOS CLAP bundle. **36 passed** with no warnings
or failures. The other eight skipped optional preset discovery, note
ports, port activation, and configurable audio ports. The varying-rate
test used one instance across 13 clocks, including 8 kHz, 768 kHz, and
1,234.5678 Hz.

The CLAP host independently checks tone timing, exact dry samples, and
a return to the native rate. The [clock tests](engine/tests/host_rates.rs)
cover both precisions, one-frame callbacks, filter rejection, reset,
and edits on every frame without heap activity. They check a two-millisecond
ramp with and without bypass at 8, 32, 384, and 768 kHz. A latency test
distinguishes processor delays that round to the same project sample.

[pluginval](https://github.com/Tracktion/pluginval) at strictness 10
exercises the macOS VST3 editor lifecycle, layouts, resizing, one-sample
buffers, automation, and parameter fuzzing. To repeat these checks
with both validators on your path, use a fresh `cargo xtask package`.

```sh
cargo test --locked -p rs-consolidated --test host_rates
clap-validator validate "$PWD/dist/rsAirwindowsConsolidated.clap"
pluginval --strictness-level 10 --validate "$PWD/dist/rsAirwindowsConsolidated.vst3"
```

## Editor and manual

[Editor tests](editor/src/tests.rs) cover search, menu navigation, text
conversion, drag cancellation, favorites across windows, and locked or
malformed preferences. Each of the 13 desks gets a keyboard pass and
fader drags at two aspect ratios, including release outside the desk and
loss of focus. The [Metal preview](site/README.md#update-examples)
renders real scenes for visual inspection.

The [suite manual](https://robhanlon22.github.io/rsAirwindows/consolidated/)
has its own checks for 565 pages, provenance, comparisons, signal paths,
presets, app commands, desk images, and links. Browser checks cover 320,
390, 768, 1,024, and 1,440 pixel widths, both themes, search, collections,
saved effects, clipboard, and preset downloads.

## Limits

The short factory renders cover the whole catalog at default settings.
Long feedback histories, extreme settings, and interactions with host
automation need targeted tests. The local hosts use synthetic audio
and temporary windows. They leave installed plug-ins and user projects
alone. Cross-compilation alone cannot check a window or a DLL unload.
These results do not establish compatibility with every DAW, scanner,
audio device, or screen reader. Listen in a real session before relying
on a particular setup.

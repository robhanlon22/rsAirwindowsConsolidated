# Porting Airwindows Consolidated

Consolidated lets a musician switch among 565 effects while the host
keeps one plug-in loaded. Each effect uses the same bank of control
slots. A lane that automated gain can control reverb after a switch.
The audio thread finishes the current block with the old effect before
the new effect can take over.

[Signal path](#from-one-callback-to-the-next) ·
[Automation and state](#saved-sessions-and-automation) ·
[CLAP rates](#clap-sample-rates-and-delay) ·
[WAV playback](#wav-playback-and-export) ·
[Native formats](#native-formats) · [Validation](VALIDATION.md)

## Where the behavior lives

Paul Walker’s [airwin2rack at `3117e4a`](https://github.com/baconpaul/airwin2rack/tree/3117e4ac6f89dea46070b18054a5388c2239dc4f)
defines the original host behavior. The
[pinned rsAirwindows revision](https://github.com/robhanlon22/rsAirwindows/tree/6da85f225110ce2d00a058fedb3419006828b638)
supplies the Rust processors, editors, and shared adapters. The
[comparison tools](validation/README.md) read the original C++ directly
from Git. Desktop builds use the locked Cargo sources.

| Reference | Implementation | Responsibility |
| --- | --- | --- |
| [ModuleAdd.h](https://github.com/baconpaul/airwin2rack/blob/3117e4ac6f89dea46070b18054a5388c2239dc4f/src/ModuleAdd.h) | [Registry](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/manual/registry.tsv), [catalog builder](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/manual/build.rs) | Collections, mono flags, original order, names, and guides |
| [AirwinRegistry.cpp](https://github.com/baconpaul/airwin2rack/blob/3117e4ac6f89dea46070b18054a5388c2239dc4f/src/AirwinRegistry.cpp) | [Browser](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/manual/src/browser.rs) | Filtering, ordering and wrapping within a list |
| [AWConsolidatedProcessor.h](https://github.com/baconpaul/airwin2rack/blob/3117e4ac6f89dea46070b18054a5388c2239dc4f/src-juce/AWConsolidatedProcessor.h) | [Controls](engine/src/controls.rs) | Names, menus, text entry, bipolar controls, and cubic trims |
| [AWConsolidatedProcessor.cpp](https://github.com/baconpaul/airwin2rack/blob/3117e4ac6f89dea46070b18054a5388c2239dc4f/src-juce/AWConsolidatedProcessor.cpp) | [Session](engine/src/lib.rs), [rendering](engine/src/render.rs), [automation](engine/src/automation.rs) | Selection, gain staging, channel layout, bypass, and sample offsets |
| [DAW interface](https://github.com/baconpaul/airwin2rack/blob/3117e4ac6f89dea46070b18054a5388c2239dc4f/doc/manualdaw.md) | [Editor](editor/README.md), [app](app/src/standalone.rs) | GPUI scene, controls, help, user notes, and transport |
| [Module.cpp](https://github.com/baconpaul/airwin2rack/blob/3117e4ac6f89dea46070b18054a5388c2239dc4f/src-rack/Module.cpp) | [Rack selection](rack/src/lib.rs), [voice banks](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/rack/core/src/lib.rs), [routing](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/rack/core/src/routing.rs), [SDK bridge](rack/src/bridge.cpp) | CV, voltage scaling, block buffering, and polyphony |

## Catalog and sound

All 537 names from the original registry are present. The full suite
adds 28 entries. The **Recommended**, **Basic**, and **Latest**
collections retain their original membership. Within a category,
**Chris’s order** follows the registry ranking. For uncategorized
entries the directory uses the family or a category from the suite
manual. The [browser](editor/README.md) adds favorites, Console desks,
and a mono filter.

The [processor ledger](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/validation/PROVENANCE.md)
records calibration, numerical fixes, and deliberate changes to each
suite effect. Consolidated preserves the suite’s single and double paths
without adding noise.

The [compiled catalog](engine/src/catalog.rs) pairs each manual page
with the processor at the same position and checks its key. The `plus`
feature appends ClipOnly3Mod, Madoggy, Slew4Mod, TexturePhase,
TextureKalman, SpectralRuin, Spit, Friction, Beating, Fray, and Afterimage.
The first three retain their previous keys. Sessions use stable keys
to recall effects across builds. An unknown key leaves the running
session intact. Rack keeps an unavailable name in the patch and silences
the module until an effect is available.

## From one callback to the next

`Session::select` prepares a fresh processor, control values, delay
storage, and a meter connection on the control thread. A three-slot
exchange separates the processor in use, a pending selection, and the
slot available to the writer. If the user clicks three effects before
the next block, the audio thread can go straight to the latest one.

The [engine](engine/README.md) takes one `Block` for the whole callback.
The block owns the prepared processor until it drops. It returns the
processor to its slot. A control thread reclaims the old processor when
it reuses the slot. The callback never waits for the writer, allocates
a replacement, or destroys the old effect.

Each output sample follows one of two paths.

| Mode | Signal path |
| --- | --- |
| Processing | Input → input trim → selected effect → optional mono fold → output trim |
| Bypass | Input → dry delay at the reported latency |

A mono input feeds both sides of the stereo processor. With a mono
output, the host receives the left side by default or the arithmetic
mean of both. Stereo and mono-to-stereo layouts keep both sides.
The trims use the original cubic gain curve with a small region around
unity and a maximum of +18 dB. The exact normalized unity setting is
`UNITY` (about 0.5011872). A value of 0.5 is slightly quieter.

**Bypass** selects the delayed dry signal and skips both trims.
It freezes the processor history. Switching effects discards that
history, so use separate instances for independent tails.

## Saved sessions and automation

The same 41 normalized slots serve every effect. For example,
Galactic’s **Brightness** and Galactic2’s **Sustain** both use slot 1.
A change of effect resets slots 0–36 to the new defaults. The other
four stay with the instance.

| Slot in the engine | Meaning |
| --- | --- |
| 0–36 | Effect controls in manual order. Unused slots store zero. |
| 37, 38 | Input and output trim |
| 39 | Bypass |
| 40 | Mono output. Zero selects left and one selects the mean. |

[Timed changes](engine/src/automation.rs) split a callback at frame
offsets. The last valid value for a slot at an offset wins. A repeated
value leaves the segment intact. Each segment passes on the number of
frames left in the original block so a ramp keeps its intended length.

Two counters separate changes of **selection** from a new **generation**
of the same processor. A new sample rate or layout changes the
generation and keeps the current selection. Loading a preset changes
both. A retained control can still edit after a rate change, but it
cannot write into a different selection. Each atomic control word pairs
the value bits with the low 32 bits of the publication counter. If a
writer pauses and its slot gets recycled, a matching knob value alone
cannot make the stale write succeed.

### Session bytes

The [state decoder](engine/src/state.rs) accepts exactly 188 bytes.
All multibyte numbers use little-endian order. Byte offsets start at
zero. CLAP and VST3 streams, Audio Unit property lists, and LV2 state
carry this payload. Rack saves its own patch data.

| Bytes | Contents |
| --- | --- |
| 0–3 | ASCII `RSC1` |
| 4–11 | Eight-byte effect key. Catalog positions can change between builds. |
| 12–15 | Unsigned 32-bit count of the selected effect’s controls |
| 16–23 | Unsigned 64-bit editor size. Width occupies the high 32 bits, height the low 32. |
| 24–187 | 41 IEEE 754 binary32 values in slot order |

A load checks the key, count, and dimensions before preparing a new
processor. Width must be 800–3,840 and height 500–2,400 in host units.
Values must be finite and in the unit interval. Switches require zero
or one and unused slots must be zero. Rejection leaves the current
selection intact. History, favorites, startup choices, and personal
notes stay outside the project.

## CLAP sample rates and delay

At 44.1–192 kHz the processor runs at the negotiated rate. CLAP also
accepts projects from 1 kHz to 1 MHz. The [converter](engine/src/rate.rs)
chooses the smallest whole multiplier or divisor that puts the effect
inside its native range. Fractional project rates keep that relationship
and partial groups carry over to the next callback.

Each [linear-phase filter](engine/src/rate/filter.rs) adds 64 samples at
the slower clock. Let `D` be the effect’s latency in processor samples.
The host sees an integer number of project frames.

| Project rate | Processor rate | Reported delay in project frames |
| --- | --- | --- |
| 8 kHz | 48 kHz, six processor steps per frame | `128 + ceil(D / 6)` |
| 48 kHz | 48 kHz, direct | `D` |
| 768 kHz | 192 kHz, one step per four frames | `(128 + D) × 4` |

At 8 kHz, BitShiftGain reports 128 samples and ClipOnly reports 129.
The wet path is band-limited to the slower clock. The dry delay keeps
the original samples at full bandwidth. A change that requires a host
restart sends dry audio at the previous delay until reactivation.

The host sees a control edit immediately. The processor receives it
with the associated audio on the first available tick after the input
filter delay. Bypass changes at the requested host sample and freezes
both filters. Reset and reactivation clear filter histories and pending
edits.

## WAV playback and export

When you [loop a WAV](app/README.md#compare-two-effects), the output
device sets the processing rate. A [worker](app/src/audio.rs) reads
the file and supplies stereo frames through a ring buffer. If the rates
differ, the worker uses a separate FFT resampler for each channel. This
keeps the two channels’ sample buffers independent even when a 96 kHz
file feeds a 48 kHz device.

The output callback holds one `Block` while it works through the
device buffer in chunks of up to 512 frames. It feeds silence to the
effect if the ring buffer runs dry. Pausing leaves both the queued
frames and the effect history in place. The callback limits samples
to ±1 before sending them to the device.

The [offline renderer](app/src/wave.rs) runs at the file’s own rate.
It skips the reported delay, processes any requested tail, and writes
32-bit float samples. Peaks above ±1 survive export. Lower the output
trim if you hear clipping during playback.

## Native formats

The [product identities](product/src/lib.rs) let the original Consolidated,
the individual plug-ins, and this port coexist. The app and DAW plug-ins
share resizable GPUI controls and 13 Console desks. The original JUCE
skins and native screen-reader hierarchy belong to the original
implementation. See [keyboard controls](editor/README.md#keyboard).
The shared desks reflow within Consolidated's existing editor body;
Consolidated retains its 800 × 500 minimum window and browser chrome.
Reflow may finish an automation gesture during painting. The editor
queues that end and delivers it after releasing its view borrow.
Calibrated desk readouts do not change the host parameter descriptors.

### Audio Units

AUv2 uses the host bypass property and indexed parameters for menus.
It accepts a render callback or connection on input or global scope for
bus zero. A host requesting unit-owned output can leave the buffer headers
empty. The [Cocoa view](au/src/view.rs) fits a new window to the visible
screen in points and records the size when the view joins a window.

AUv3 publishes a new parameter tree after selection or recall, seeds it
from the session, and ignores edits from retired trees. Parameter
addresses stay stable. Rate and layout changes reuse the tree. The
two subtypes need [separate presets](site/README.md#audio-unit-presets).

The suite’s [AUv3 adapter](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/auv3/core/src/lib.rs)
reads the SDK’s four-byte-aligned event lists.
[Consolidated](auv3/src/parameters.rs) keeps setup edits on the control
thread. Menus and switches accept steps and ignore ramps. A continuous
ramp can span callbacks and stops on an effect change. AudioToolbox
caches the destination of a scheduled ramp. Audio and saved state follow
the value reached at the last rendered sample.

### LV2 and host architectures

[LV2](lv2/src/lib.rs) keeps fixed port names. Ports 0–3 carry stereo
audio, slots 0–40 map to ports 4–44, and port 45 reports latency.
Consolidated owns effect selection, slot mapping, and preset data.
The suite supplies feature lookup, stereo scratch buffers, and the
X11 parent window. The UI needs instance access. Audio works without
a URI mapper. State and preset recall require one.

The [32-bit builds](CONTRIBUTING.md#32-bit-hosts) use the same state
bytes and control IDs as their 64-bit counterparts. Separate VST3
bundles place x86 modules in `Contents/x86-win/` or `Contents/i686-linux/`.
CLAP and LV2 keep the same filenames at both widths.

### VCV Rack 2

Rack uses its own module slug, patch format, and native widgets.
The first ten controls have CV inputs and depth knobs. Extra controls
use sliders. The original level controls, six routing modes, and block
sizes remain. Interleaved routing counts pairs on each cable, up to
16 channels per cable.

The [Rack processor](rack/src/lib.rs) samples CV on the last frame of
each block, as the original callback does. Changed targets follow the
suite processor’s own smoothing. For a block of `N` frames the first
result is ready at frame `N − 1`. The [Rack guide](https://robhanlon22.github.io/rsAirwindows/consolidated/rack/)
shows the layouts and delays. See [the first patch](docs/manual/rack.md#first-patch)
for a local example.

## Unsafe boundaries

The core session and render loop forbid unsafe code. Native adapters
check layouts, precision, buffer lengths, and state before handing
slices to the engine. Raw pointers, lifetime conversions, and platform
registration stay at the boundaries. The AUv2 view uses a small
Objective-C factory. The [AUv3 extension](auv3/src/lib.rs) uses Rust
bindings for AudioToolbox, CoreAudioKit, and AppKit. Rack requires a C++
module subclass.

The suite shares CLAP gestures and editor lifetime management, the
VST3 factory, parent handles and interpolation, and Audio Unit stream
descriptions and callbacks. Consolidated chooses the visible controls,
which parameters step or ramp, and when a latency change takes effect.
The [test host](validation/src/main.rs) supplies its own event queues,
buffers, and expected identities. See [the validation record](VALIDATION.md)
for the scope of each comparison.

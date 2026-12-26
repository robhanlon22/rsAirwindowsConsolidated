# Porting Airwindows Consolidated

The host reference is Paul Walker’s
[airwin2rack at `3117e4a`](https://github.com/baconpaul/airwin2rack/tree/3117e4ac6f89dea46070b18054a5388c2239dc4f).
The processor and editor reference is
[the pinned rsAirwindows revision](https://github.com/robhanlon22/rsAirwindows/tree/aa7fed630459ddf105f5b4fe6f0e39a7ecf6d5d8).
The production targets build from the Rust workspace and its locked
dependencies. The [original comparison](validation/README.md) reads the
C++ processors from Git only when running that test.

## Where the behavior lives

| Reference | Implementation | Responsibility |
| --- | --- | --- |
| [ModuleAdd.h](https://github.com/baconpaul/airwin2rack/blob/3117e4ac6f89dea46070b18054a5388c2239dc4f/src/ModuleAdd.h) | [Registry](https://github.com/robhanlon22/rsAirwindows/blob/aa7fed630459ddf105f5b4fe6f0e39a7ecf6d5d8/manual/registry.tsv), [catalog builder](https://github.com/robhanlon22/rsAirwindows/blob/aa7fed630459ddf105f5b4fe6f0e39a7ecf6d5d8/manual/build.rs) | Collections, mono flags, original order, names and guides |
| [AirwinRegistry.cpp](https://github.com/baconpaul/airwin2rack/blob/3117e4ac6f89dea46070b18054a5388c2239dc4f/src/AirwinRegistry.cpp) | [Browser](https://github.com/robhanlon22/rsAirwindows/blob/aa7fed630459ddf105f5b4fe6f0e39a7ecf6d5d8/manual/src/browser.rs) | Filtering, ordering and wrapping within a list |
| [AWConsolidatedProcessor.h](https://github.com/baconpaul/airwin2rack/blob/3117e4ac6f89dea46070b18054a5388c2239dc4f/src-juce/AWConsolidatedProcessor.h) | [Controls](engine/src/controls.rs) | Names, menus, text entry, bipolar controls and cubic trims |
| [AWConsolidatedProcessor.cpp](https://github.com/baconpaul/airwin2rack/blob/3117e4ac6f89dea46070b18054a5388c2239dc4f/src-juce/AWConsolidatedProcessor.cpp) | [Session](engine/src/lib.rs), [rendering](engine/src/render.rs), [automation](engine/src/automation.rs) | Selection, gain staging, channel layout, bypass and sample offsets |
| [DAW interface](https://github.com/baconpaul/airwin2rack/blob/3117e4ac6f89dea46070b18054a5388c2239dc4f/doc/manualdaw.md) | [Editor](editor/README.md), [app](app/src/standalone.rs) | GPUI scene, controls, help, user notes and transport |
| [Module.cpp](https://github.com/baconpaul/airwin2rack/blob/3117e4ac6f89dea46070b18054a5388c2239dc4f/src-rack/Module.cpp) | [Rack selection](rack/src/lib.rs), [voice banks](https://github.com/robhanlon22/rsAirwindows/blob/aa7fed630459ddf105f5b4fe6f0e39a7ecf6d5d8/rack/core/src/lib.rs), [routing](https://github.com/robhanlon22/rsAirwindows/blob/aa7fed630459ddf105f5b4fe6f0e39a7ecf6d5d8/rack/core/src/routing.rs), [SDK bridge](rack/src/bridge.cpp) | CV, voltage scaling, block buffering and polyphony |

## Catalog and sound

All 537 names in the registry are present. The other 31 entries come
from the full rsAirwindows catalog. The original Recommended, Basic and
Latest memberships remain separate from the full list. Effects without
a category use their family or a category from the suite manual.
The airwin2rack menu order stays within its category. Favorites, Console
desks and the mono filter add other ways to narrow the list.

Use the [processor ledger](https://github.com/robhanlon22/rsAirwindows/blob/aa7fed630459ddf105f5b4fe6f0e39a7ecf6d5d8/validation/PROVENANCE.md)
for the sample-rate calibration, numerical fixes and intentional changes
to each effect. At 44.1–192 kHz Consolidated runs the processor directly
at the negotiated clock. It preserves the suite’s single and double paths
without adding noise. ClipOnly3Mod, Madoggy and Slew4Mod have distinct
keys and their own comparison notes.

## CLAP sample rates and delay

CLAP also accepts slower and faster projects, from 1 kHz to 1 MHz.
The [converter](engine/src/rate.rs) uses the smallest whole multiplier
or divisor that puts the processor in its native range. An 8 kHz project
runs six processor samples per frame at 48 kHz. A 768 kHz project runs
one per four frames at 192 kHz. Fractional project rates keep the same
integer relationship. A partial group carries over to the next callback.

Each [linear-phase filter](engine/src/rate/filter.rs) adds 64 samples
at the slower clock. The wet signal is band-limited to that clock. CLAP
adds the processor delay and aligns the result to a whole project sample.
For example, at 8 kHz BitShiftGain reports 128 samples and ClipOnly
reports 129. The dry delay holds the original samples at full bandwidth.

The host sees control edits immediately. The processor receives them
with the corresponding audio, on the first available tick after the
input filter delay. Bypass switches at the requested host sample and
freezes the effect and both filters. Reactivation and reset clear the
filter histories and pending edits.

## From one callback to the next

1. A control thread prepares a new effect, its controls, dry delay and
   meter feed. A three-slot exchange publishes the completed bank. Rapid
   choices can replace a pending selection before it becomes audible.
2. The render thread acquires one bank for a callback. A later selection
   cannot change its processor or control meanings mid-block. Old
   processors are reclaimed when the control thread reuses a slot. Each
   control stores its value and a publication counter in one atomic word.
   If the host suspends an edit during a preset change, the resumed write
   fails when the bank has been reused, even at an identical knob position.
3. A mono input feeds both sides of the stereo engine. Input trim precedes
   processing. Mono output uses left by default or the arithmetic mean
   of left and right. Output trim comes last. Each trim has a cubic
   amplitude curve, a small unity region and a maximum of +18 dB.
4. Bypass freezes the effect’s history and skips both trims. The dry
   delay tracks the reported latency. For a CLAP change that needs a
   restart, dry audio follows the previous delay until reactivation.
   Inserting an effect with a new delay can interrupt tails.
5. Timed control changes split a callback at sample boundaries. The
   remaining frame count preserves block-relative ramps. The last valid
   value for a slot at a given sample wins. Duplicate echoes do not
   create a segment.

## Saved sessions and automation

The new plug-in IDs are separate from JUCE Consolidated and all
single-effect builds. An old project continues to need its original
plug-in. The [state format](engine/src/state.rs) records the effect key,
control count, editor size and 41 normalized values. Invalid states are
rejected before changing the live selection. Histories, favorites, the
startup choice and personal notes stay outside the project.

| Zero-based slot | Meaning |
| --- | --- |
| 0–36 | Selected effect, in the order shown in the manual. Unused slots store zero. |
| 37, 38 | Input and output trim |
| 39 | Bypass. AUv2 uses the host bypass property. |
| 40 | Mono output selection |

The binary payload starts with `RSC1`, then the eight-byte effect key,
a little-endian 32-bit count, the packed 64-bit window size and 41
little-endian binary32 values. A payload is 188 bytes. The AU property
list, CLAP stream, VST3 stream and LV2 state each carry this payload.
Host menus can use integer indices, including AUv2 indexed parameters.
AUv3 builds a new parameter tree after each selection or recall. It
seeds the tree with the restored values and ignores edits from retired
trees. The addresses stay fixed. A rate or layout change reuses the
current tree. Scheduled ramps can span multiple buffers and stop on
an effect change. The two Audio Units have separate subtypes, so the
manual provides a preset for each one. The suite’s [AUv3 adapter](https://github.com/robhanlon22/rsAirwindows/blob/aa7fed630459ddf105f5b4fe6f0e39a7ecf6d5d8/auv3/core/src/lib.rs)
reads the SDK’s four-byte-aligned event lists. [Consolidated](auv3/src/parameters.rs)
keeps setup controls off the render thread. Menus and switches accept
steps and ignore ramps. AudioToolbox caches one provider result per
scheduled event, so the host sees a ramp’s destination. The audio and
saved session follow its progress sample by sample.

LV2 keeps fixed port titles, adds four audio ports before these slots
and reports latency at port 45. Consolidated owns the effect selection,
slot mapping and preset data. The suite supplies the LV2 host feature
lookup, stereo scratch buffers and X11 parent window. The editor and
processor share a session through the host’s instance-access feature.

The Windows and Linux x86 builds use the same state bytes and control
IDs as their 64-bit counterparts. The build tool puts x86 VST3 modules
in `Contents/x86-win/` or `Contents/i686-linux/` inside a separate
bundle. CLAP and LV2 use the same file names at both widths.

## Editor and Rack differences

The DAW editor uses the suite’s graphite controls, 13 custom desks,
keyboard shortcuts and inline help. The original JUCE skins and its
native screen-reader hierarchy are specific to that implementation.
See the [keyboard guide](editor/README.md#keyboard) for the controls
available here.

Rack has its own patch format and slug. The original ten CV positions,
depth controls, level controls, six modes and block sizes remain.
Additional parameters are available as native sliders. Interleaved
routing counts pairs on each cable and bounds each cable to 16 channels.
The original Rack callback reads CV on the last frame of each block.
Consolidated samples at the same point. When a target changes, the
shared processor applies its own smoothing, just as in rsAirwindows.
The [Rack guide](rack/README.md) lists the layouts and delays. Rack’s
native host supplies the widgets. The DSP, cable routing, parameter
formatting and catalog are Rust.

## Unsafe boundaries

The catalog, session and render loop forbid unsafe code. The native
adapters validate layout, precision, buffer lengths and state before
handing storage to the engine. Keep raw pointers, lifetime conversions
and platform registration at these boundaries. The macOS AUv2 view uses
a small Objective-C factory. The [AUv3 app extension](auv3/src/lib.rs)
uses Rust bindings for AudioToolbox, CoreAudioKit and AppKit.
Rack requires a C++ module subclass.

The suite supplies the shared CLAP gesture and editor lifecycle,
VST3 factory, parent handles and interpolation, and Audio Unit stream
descriptions and callbacks. Consolidated chooses the visible controls,
which parameters step or ramp, and when a latency change takes effect.
The [test host](validation/src/main.rs) loads the packaged formats
and supplies its own queues, audio buffers and expected identities.

[Validation](VALIDATION.md) exercises the built plug-ins independently
of the direct engine comparisons.

# Changelog

For a numbered build, use the `rsAirwindowsConsolidated-N.tar.gz` source
file on the [release page](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases)
and [build locally](README.md#build). The earlier 0.1.0 entry uses the
version number from that checkout.

## [v444](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v444) — 2027-01-01

- The optional [Plus build](README.md#include-plus) includes the
  [Plus v9](https://github.com/robhanlon22/rsAirwindowsPlus/releases/tag/v9)
  listening guides for all eleven effects. Choose **Guide** or press
  F7 to read each one offline. The audio and controls are unchanged.
- The [Plus walkthrough](https://robhanlon22.github.io/rsAirwindows/consolidated/#plus)
  explains how to hear the notes of a chord in a snare hit.

## [v443](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v443) — 2027-01-01

- The [Plus build](README.md#include-plus) now includes
  [rsAirwindowsPlus v8](https://github.com/robhanlon22/rsAirwindowsPlus/releases/tag/v8).
  **Spit** distorts the start of a hit. **Friction** brings out the
  distortion two sounds make together. **Beating** follows the pulse
  between close pitches.
- **Fray** spreads a rough edge across the stereo field. **Afterimage**
  lets a drum hit ring with the notes of an earlier chord.
- Choose from 576 effects with Plus or 565 in the default build.

## [v442](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v442) — 2026-12-30

- In the [Plus build](README.md#include-plus), SpectralRuin now has
  **Restore** and **Link**. Restore starts at 100% to bring back bass
  notes. Raise Link from 36% to let more noise through between hits.
- Four-control SpectralRuin presets won’t load. To recover the original
  sound, enter the four settings and turn Restore down to 0%.
  The standard build still has 565 effects.

## [v440](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v440) — 2026-12-30

- The [optional Plus build](README.md#include-plus) adds **SpectralRuin**,
  a spectral clipper with no lookahead. Raise Drive to crush sustained
  sounds and sweep Tune to change which harmonics recede.
- Consolidated now offers 571 effects with Plus enabled. The default
  build keeps its 565 effects.

## [v439](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v439) — 2026-12-30

- The [optional Plus build](README.md#include-plus) now uses
  [TexturePhase from Plus v4](https://github.com/robhanlon22/rsAirwindowsPlus/blob/d29c521ae59a429e8e75b0d6cab934971c16e245/texture/README.md).
  It reduces whistles in cymbal tails and keeps steady bass notes in Body.
  Saved projects with different Body and Texture gains can sound different
  and use more CPU. The controls and delay stay the same.
- The default build still contains the same 565 effects.

## [v438](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v438) — 2026-12-29

- The default build now contains the 565 effects from rsAirwindows.
  **Before opening projects that use ClipOnly3Mod, Madoggy, or Slew4Mod**,
  [build with Plus](README.md#include-plus). Those effects keep their
  original settings and IDs in the Plus build.
- Plus also includes TexturePhase and TextureKalman. They share an
  attack detector and use different methods to separate sustained
  sound from texture.
- Rack shows an unavailable effect by name and keeps the module silent.
  Saving the patch preserves the missing selection.

## [v437](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v437) — 2026-12-29

- Updated the processors and offline Guide to
  [rsAirwindows `3b91bee`](https://github.com/robhanlon22/rsAirwindows/blob/3b91bee336742b02b5a9b268f1a25dfe84544dbc/validation/PROVENANCE.md#restoring-documented-behavior).
  The update restores timing, control response and dynamics in 89 effects.
  Saved sessions can sound different, especially at higher sample rates.
  Let your host refresh delay compensation before playback.
- Biquad now shows Frequency as a percentage of Nyquist. The control
  keeps its saved value and the cutoff follows the project sample rate.

## [v435](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v435) — 2026-12-28

- New windows open at 1,200 × 500. The 16 Audio Unit starting presets
  use this height and keep the same sound settings. Sessions remember
  their own window sizes.
- Choose **Guide** or press F7 to read personal notes, listening
  exercises, Airwindopedia and the signal path offline. Escape returns
  to the controls. DCVoltage and DitherFloat keep their warnings visible.

## [v434](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v434) — 2026-12-28

- The editor skips redraws when the highlighted control, meter bars,
  and clip indicators stay the same. The console histories keep moving.

## [v433](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v433) — 2026-12-27

- AUv2 accepts input callbacks and connections on global or input scope.
  The first editor window fits the screen. Smaller windows keep text
  larger by showing fewer browser rows and wrapping long summaries.

## [v431](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v431) — 2026-12-27

- Clicking an effect leaves the list in place. Keyboard navigation
  scrolls only far enough to show the selection.

## [v430](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v430) — 2026-12-27

- The smaller toolbar leaves more room for the effect list and notes.
  Use the sidebar button to hide the browser or click the effect name
  to search. [Keyboard navigation](editor/README.md#keyboard) includes
  the toolbar, menus, trims and console controls.
- The editor and meters follow the window appearance. The macOS app
  supplies its own stacked icon to the shared packager in
  [`664f576`](https://github.com/robhanlon22/rsAirwindows/tree/664f5762c80217279059a587407a2b4ff2d9a60c).

## [v427](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v427) — 2026-12-27

- The 13 Console desks reflow as the browser window changes shape. Their
  shared readouts and keyboard entry use dB, Hz and milliseconds where
  calibrated. The X3 tape lamp reads the signal entering the tape
  stage. A resize finishes an active gesture without changing its value.
  CLAP monitor scaling preserves the chosen window shape. The suite pin
  advances to [`818fbac`](https://github.com/robhanlon22/rsAirwindows/tree/818fbac928eff22cbb0f095c6d0578d62406f2ca).
  The original processor controls, host IDs and catalog are unchanged.

## [v426](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v426) — 2026-12-26

- Consolidated uses the shared rsAirwindows crates from
  [`ae64d1b4`](https://github.com/robhanlon22/rsAirwindows/tree/ae64d1b445b6cfdbfb3b369db180bd3d69662daa).
  Its offline guide uses the same text as the web manual. Consolidated
  keeps its own presets and setup instructions.
  Effect kernels, registry, plug-in IDs and control mappings are unchanged.

## [v422](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v422) — 2026-12-26

- Fixed a crash when looping a stereo WAV through a device at a lower
  sample rate, for example a 96 kHz file on a 48 kHz output. The
  [playback worker](PORTING.md#wav-playback-and-export) now resamples
  each channel separately. Offline exports still use the file’s rate.

## [v421](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v421) — 2026-12-26

- During a scheduled AUv3 ramp, the host sees the destination and the
  saved session captures the value the audio has reached. Menus and
  switches ignore ramp events.
- The AUv3 adapter now handles the SDK’s four-byte-aligned event lists.
  The Rack module uses the shared engine for polyphonic routing, CV,
  and processor changes. Both paths have [factory checks](VALIDATION.md)
  covering all 568 effects.

## [v420](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v420) — 2026-12-26

- All 568 effects run in [32-bit x86 hosts](CONTRIBUTING.md#32-bit-hosts)
  through CLAP and VST3 on Windows and Linux, plus LV2 on Linux.
- Windows editors use Vulkan or Direct3D 12. Hosts can unload a plug-in
  and open the next format on the same thread.
- The first drag stays active when an X11 editor gains keyboard focus.
  Releasing the mouse or switching windows ends the automation gesture.
  Closing the editor waits for its X11 thread to finish.
- LV2 processes audio without a URI mapper in hosts such as `lv2apply`.
  Presets and session recall use a mapper supplied by the host.

## [v419](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v419) — 2026-12-26

- CLAP accepts project rates from 1 kHz to 1 MHz, including 8 kHz voice
  recordings. Outside 44.1–192 kHz it converts the signal, reports the
  [delay in project samples](PORTING.md#clap-sample-rates-and-delay),
  and keeps the original bandwidth during bypass.

## [v418](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/tag/v418) — 2026-12-25

- The [suite manual](https://robhanlon22.github.io/rsAirwindows/consolidated/)
  brings Consolidated, the individual effects, and rsMeter together.
  The app, plug-ins, and Rack module read the same effect descriptions,
  listening notes, and Airwindopedia articles offline.
- Consolidated shares the suite’s VST3 factory, CLAP editor and gesture
  handling, and AUv2 buffer and callback code. It retains its own
  sessions, automation slots, and audio comparisons.
- Each source release carries a build number. The app and desktop
  plug-ins display it. See [numbered builds](CONTRIBUTING.md#numbered-builds)
  for the version fields.

## 0.1.0

First Rust port of [Airwindows Consolidated](https://github.com/baconpaul/airwin2rack/tree/3117e4ac6f89dea46070b18054a5388c2239dc4f),
using the 568 processors in [rsAirwindows 0.10.1](https://github.com/robhanlon22/rsAirwindows/tree/1d22e6ed4c83d2e1be429f2c5ff2c39a8cb1d663).

### The browser

- New instances start on Galactic or a chosen startup effect. Projects
  restore the saved effect.
- Search by effect or control, step through a category alphabetically
  or in Chris’s order, and star favorites. **Recommended**, **Basic**,
  and **Latest** follow the original registry.
- The 13 custom Console desks include signal displays on ConsoleH, X,
  X2, and X3. The guide includes listening notes, signal paths, the
  Airwindopedia, and a place for personal notes.

### Processing and automation

- Switching at a buffer boundary resets the effect controls and retains
  input and output trims, mono mode, and bypass. The 37 effect slots
  serve the whole catalog.
- Mono, mono-to-stereo, and stereo processing run from 44.1 to 192 kHz.
  The dry path follows the reported latency.
- The port includes the [rsAirwindows audio corrections](https://github.com/robhanlon22/rsAirwindows/blob/1d22e6ed4c83d2e1be429f2c5ff2c39a8cb1d663/validation/PROVENANCE.md)
  and three fork variants. The [porting notes](PORTING.md) explain
  differences from the original.

### Host behavior

- CLAP and VST3 run on macOS, Windows, and Linux. macOS also has AUv2
  and an experimental AUv3 extension. Linux adds LV2 with an X11 editor
  for hosts with instance access and 568 factory presets. Separate
  identities let the originals and individual effects coexist.
- The standalone app shares the resizable GPUI editor. It loops WAVs,
  monitors the default input, and renders stereo WAVs offline.
- The VCV Rack 2 module has ten CV inputs, six routing modes, and up to
  16 stereo voices.
- The manual provides eight original Airwindows starting settings with
  separate AUv2 and AUv3 downloads.

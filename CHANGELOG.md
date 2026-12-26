# Changelog

## Numbered releases

- Show the destination of a scheduled AUv3 ramp in the host and save the value reached by the audio. Ignore ramps on switches and menus.
- Use the suite’s Rack engine for polyphonic routing, control voltage and processor changes.
- Run all 568 effects in 32-bit x86 hosts with CLAP and VST3 on Windows and Linux, and LV2 on Linux. Build them with `cargo xtask package --i686`.
- Use Vulkan or Direct3D 12 for Windows editors so hosts can unload a plug-in and open the next format in the same process.
- Keep the first drag active when an X11 editor takes keyboard focus. Releasing the mouse or switching to another window ends the automation gesture.
- Process audio in LV2 hosts such as `lv2apply` that supply no URI mapper. Presets and session recall use the mapper when the host provides it.
- Run CLAP in projects from 1 kHz to 1 MHz, including 8 kHz voice recordings. The plug-in reports the delay in project samples and keeps bypass at the original bandwidth.
- Browse Consolidated, the individual effects and rsMeter in the [suite manual](https://robhanlon22.github.io/rsAirwindows/consolidated/). The editor and Rack read the same effect descriptions, listening notes and Airwindopedia articles offline.
- Use the suite’s VST3 factory, CLAP editor and gesture handling, and AUv2 buffer and callback code. Consolidated keeps its own sessions, automation slots and audio tests.
- Build each [release](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases) from `rsAirwindowsConsolidated-N.tar.gz`. The app and plug-ins display the release number.

## 0.1.0

First Rust port of [Airwindows Consolidated](https://github.com/baconpaul/airwin2rack/tree/3117e4ac6f89dea46070b18054a5388c2239dc4f), using the 568 processors in [rsAirwindows 0.10.1](https://github.com/robhanlon22/rsAirwindows/tree/1d22e6ed4c83d2e1be429f2c5ff2c39a8cb1d663).

### The browser

- Start with Galactic, choose a different startup effect or restore the one saved in a DAW session.
- Search by effect or control, step through a category in alphabetical order or Chris’s order, and star favorites. Recommended, Basic and Latest follow the original registry.
- Open the 13 custom Console desks, including the signal displays on ConsoleH, X, X2 and X3.
- Read listening notes, signal paths and the bundled Airwindopedia. Add personal notes for any effect.

### Processing and automation

- Switch processors at a buffer boundary. The effect controls reset on selection. Input, output, mono mode and bypass stay with the instance.
- Reuse 37 effect slots across the catalog. Record separate instances when two effects need different automation.
- Support mono, mono to stereo and stereo from 44.1 to 192 kHz. The dry path follows the reported latency.
- Keep the [rsAirwindows audio corrections](https://github.com/robhanlon22/rsAirwindows/blob/1d22e6ed4c83d2e1be429f2c5ff2c39a8cb1d663/validation/PROVENANCE.md) and its three fork variants. See the [porting notes](PORTING.md) for differences from the original.

### Host behavior

- Add CLAP and VST3 for macOS, Windows and Linux, AUv2 and an experimental AUv3 app extension for macOS and LV2 for Linux. Separate identities allow the original Consolidated and individual effects to remain installed.
- Share a resizable GPUI editor with the standalone app. Loop a WAV, monitor the default input or render a new stereo WAV from the command line.
- Provide all 568 effects as LV2 factory presets and an X11 editor for hosts with instance access.
- Add an optional VCV Rack 2 module with ten CV inputs, six routing modes and up to 16 stereo voices.
- Offer eight original Airwindows starting settings in the manual, with separate AUv2 and AUv3 downloads.

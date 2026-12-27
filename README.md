# rsAirwindows Consolidated

rsAirwindowsConsolidated puts **568 Airwindows effects in one plug-in**.
Loop a phrase and search for `Reverb` to try different spaces on the
same recording. Read the listening notes and Chris Johnson’s Airwindopedia
beside the controls. Star the effects you want to hear again.

Each instance runs one effect. Insert it on a track, open a WAV in
the standalone app, render a new file from the command line, or patch
the module into VCV Rack 2.

This is an experimental, independent Rust port of Paul Walker’s
[Airwindows Consolidated](https://github.com/baconpaul/airwin2rack).
Chris Johnson created [Airwindows](https://www.airwindows.com/).
[Support Chris on Patreon](https://www.patreon.com/airwindows).

[Manual](https://robhanlon22.github.io/rsAirwindows/consolidated/) ·
[Get started](https://robhanlon22.github.io/rsAirwindows/consolidated/start/) ·
[Rust API](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/) ·
[Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="editor/Galactic-light.png">
  <img alt="Galactic selected in the browser, with five reverb controls above listening notes and the Airwindopedia article" src="docs/manual/screens/Galactic.png">
</picture>

## Build

Download `rsAirwindowsConsolidated-N.tar.gz` from the
[latest source release](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/latest)
and extract it, or clone the repository. `N` is the build number.
A Git checkout or GitHub’s automatic source archive reports build `0`.

Install [rustup](https://rustup.rs/) and the tools for your platform.
[The toolchain file](rust-toolchain.toml) selects Rust 1.101.0.

- **macOS 14 or later** — [Xcode Command Line Tools](https://developer.apple.com/documentation/xcode/installing-the-command-line-tools/).
- **Windows** — Visual Studio Build Tools with **Desktop development with C++**
  and the Windows SDK.
- **Linux** — a C++ compiler and the [Linux build dependencies](CONTRIBUTING.md#linux-build-dependencies).

From the folder containing `Cargo.toml`, build the standalone app.

```sh
cargo xtask package app
```

The first build fetches the locked dependencies, including the pinned
[rsAirwindows](https://github.com/robhanlon22/rsAirwindows) crates.
It writes to `dist/` and leaves your plug-in folders alone.

## Run the app

1. Open `dist/rsAirwindowsConsolidated.app` on macOS,
   `dist/rsAirwindowsConsolidated.exe` on Windows, or
   `dist/rsAirwindowsConsolidated` on Linux.
2. Drop a mono or stereo WAV onto the window or choose **Open WAV**
   (⌘O on macOS, Ctrl+O elsewhere).
3. Turn down your monitors and choose **Loop WAV**. Press **Pause**
   to hold your place or **Stop** to return to the beginning.

For live monitoring, use headphones and set the default input and
output devices to the same sample rate before choosing **Monitor input**.

## Choose an effect

1. Choose **All effects**, press **/** and type `Slow Fade`. The browser
   searches control names as well as effect names and categories.
2. Highlight **PurestGain** with the arrow keys and press Enter.
   Leave **Slow Fade**, its second control, at 100%.
3. Click the value under **Gain**, type `-6` and press Enter. Toggle
   **Bypass** to hear the original level. The processed signal should
   settle 6 dB below it. Double-click the dial to reset it.

To [render the same gain change](app/README.md#enter-control-values)
without opening an audio device, use `1=-6` for the first control. The
renderer writes a new stereo 32-bit float WAV at the input sample rate.

Choose **Console desks** for the [13 custom editors](editor/README.md#console-desks).
Click the sidebar button at the top left to give the desk more room.
Resize the window to rearrange the controls. Use calibrated readouts
where available.

![ConsoleX3 with filters, EQ, dynamics, and output meters arranged as a mixing desk](docs/manual/screens/ConsoleX3.png)

## Install a plug-in

Run `cargo xtask package` to build the app and all desktop plug-ins for
your platform. To build just one, see the [build commands](CONTRIBUTING.md#build-a-format).
[INSTALL.txt](INSTALL.txt) lists the files to copy and where they go.

| Platform | Desktop plug-ins |
| --- | --- |
| macOS 14 or later | CLAP, VST3, AUv2, and experimental AUv3 |
| Windows | CLAP and VST3 |
| Linux | CLAP, VST3, and LV2 |

For a **32-bit x86 host** on Windows or Linux, use the
[i686 build](CONTRIBUTING.md#32-bit-hosts). Match the host process even
when a 64-bit host uses 32-bit samples.

For [VCV Rack 2](https://robhanlon22.github.io/rsAirwindows/consolidated/rack/)
on Apple silicon or x86-64 Linux, [build and patch the Rack module](rack/README.md)
separately.

In a DAW, look for **rsAirwindowsConsolidated** under **rsAirwindows**.
Changing effects resets the effect controls and cuts off any tail.
The trims, bypass, mono output choice, and automation lanes stay with
the instance. A lane for **Gain** on PurestGain will control **Replace**
if you switch to Galactic. Use separate instances to keep both sounds
and their automation.

## Verify and contribute

The [Rust engine](engine/README.md) runs the same processors as
[rsAirwindows](https://github.com/robhanlon22/rsAirwindows), which also
offers each effect as a separate plug-in. The app and DAW plug-ins
share a [resizable editor](editor/README.md) built with [GPUI](https://gpui.rs).
[rsMeter](https://github.com/robhanlon22/rsMeter) is the companion analyzer.

See the [porting notes](PORTING.md) for sample rates, automation, and
saved state. The [validation record](VALIDATION.md) explains the
comparisons with the original C++. The [contributor guide](CONTRIBUTING.md)
covers tests and native host checks.

## Credits

Chris Johnson created the effects and wrote the Airwindopedia.
Paul Walker brought them together in one plug-in and in VCV Rack.

[Airwindows](https://www.airwindows.com/) ·
[YouTube](https://www.youtube.com/user/airwindows) ·
[Bluesky](https://bsky.app/profile/airwindows.com) ·
[GitHub](https://github.com/airwindows) ·
[Bandcamp](https://airwindows.bandcamp.com/)

[MIT license](LICENSE) · [Credits](THIRD_PARTY.md) ·
[Dependency notices](DEPENDENCIES.txt)

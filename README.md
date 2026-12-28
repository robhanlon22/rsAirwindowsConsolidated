# rsAirwindows Consolidated

rsAirwindows Consolidated is a plug-in that puts 568 Airwindows audio
effects in one window. You can try different reverbs, compressors, or
tape sounds on the same track without replacing the plug-in. The
standalone app lets you hear the same effects on a WAV file or live
input without opening your recording software.

Each copy of Consolidated runs one effect at a time. To hear several in
a row, insert another copy on the track or use the
[individual plug-ins](https://github.com/robhanlon22/rsAirwindows).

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
  <img alt="Galactic selected in the Recommended collection with five reverb controls and input and output meters" src="docs/manual/screens/Galactic.png">
</picture>

## Build

Consolidated ships as source code. Build the app to listen to a file,
or use the [plug-in build](#install-a-plug-in) to work on a track.
Both use the same tools.

Download `rsAirwindowsConsolidated-N.tar.gz` from the
[latest source release](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/latest)
and extract it. `N` is the build number. You can also clone the repository.
A clone or GitHub’s automatic source archive reports build `0`.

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

Cargo downloads the dependencies on the first build. The finished app
is in `dist/`. You can open it there.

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

Keep **DCVoltage** and **DitherFloat** offline. Before selecting either,
stop playback and input monitoring in the app. In a recording program,
disconnect the test track from the master, sends, and hardware outputs.
Use the [offline renderer](app/README.md) and inspect the samples
without playing the file.

The browser on the left lists the effects in the selected collection.
Choosing a different effect loads its default settings and cuts off the
previous sound, including any reverb tail. To reset the current effect,
choose **Reset effect controls** in the three-dot menu.

Click the star to save a favorite. Choose **Guide** or press F7 for
listening notes and Chris Johnson’s Airwindopedia, even offline.

To hear exactly what a control changes, try a level adjustment.

1. Choose **All effects**, press **/**, and type `Slow Fade`. The browser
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
Resize the window to rearrange the controls.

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

Look for **rsAirwindowsConsolidated** under **rsAirwindows** in your
recording software. It remembers your input and output levels, bypass,
and mono output choice when you switch effects.

If you’ve recorded automation, insert a second copy to try a different
effect. Your recording software remembers the control’s position in the
list. The first control is **Gain** in PurestGain and **Replace** in
Galactic, so the same automation would change the reverb.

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

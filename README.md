# rsAirwindowsConsolidated

> [!IMPORTANT]
> **rsAirwindowsConsolidated is an experimental, independent Rust port of [Airwindows Consolidated](https://github.com/baconpaul/airwin2rack).**
>
> Chris Johnson created Airwindows. Paul Walker brought the effects
> together in one plug-in and in VCV Rack. All credit for the originals
> goes to them.
> **[Support Chris on Patreon](https://www.patreon.com/airwindows)** to
> help him keep developing and sharing Airwindows.
>
> [Airwindows](https://www.airwindows.com/) · [YouTube](https://www.youtube.com/user/airwindows) ·
> [Bluesky](https://bsky.app/profile/airwindows.com) · [GitHub](https://github.com/airwindows) ·
> [Bandcamp](https://airwindows.bandcamp.com/)

Choose from **568 Airwindows effects in one plug-in**. Search by effect,
category or control, save favorites and read Chris’s notes beside the
controls. Open a WAV in the standalone app, load the plug-in in your DAW
or patch the [VCV Rack module](rack/README.md).

[Manual](https://robhanlon22.github.io/rsAirwindows/consolidated/) ·
[Get started](https://robhanlon22.github.io/rsAirwindows/consolidated/start/) ·
[Rust API](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/) ·
[Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

![Galactic in the Recommended collection with listening notes and the Airwindopedia](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/Galactic.png)

The [Rust engine](engine/README.md) uses the same processors, control
units and timing corrections as [rsAirwindows](https://github.com/robhanlon22/rsAirwindows).
The app and DAW plug-ins share a resizable [GPUI](https://gpui.rs)
editor, native windows and meters with the suite. Like
[rsMeter](https://github.com/robhanlon22/rsMeter), Consolidated builds on
its own. A sibling checkout, JUCE and submodules are unnecessary.

## Choose an effect

Open **Recommended** for 134 starting points or **All effects** for the
whole directory. Press **/** or **⌘F** (**Ctrl+F** on Windows and Linux).
Type `Slow Fade`, use the arrows to find **PurestGain**, then press Enter.
Set **Gain** to −6 dB and toggle **Bypass** to check the difference.
Double-click a dial to restore its default.

Each instance runs one effect. Input and Output trims, bypass and the mono
output choice stay with the instance. Changing effects resets the effect
controls and starts a fresh history. The DAW reuses the same automation
slots. Put effects on separate instances to keep their automation or let
a reverb tail continue.

Choose **Console desks** for [13 custom editors](editor/README.md).
Hide the browser with the three-line button for more space.

![ConsoleX3 with its channel strip, EQ, dynamics, filters and output meters](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleX3.png)

## Build

Open the [latest release](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/latest)
and download `rsAirwindowsConsolidated-N.tar.gz` to build version `N`.
Extract it and run `cargo xtask package` in the source directory.
Git clones and GitHub’s automatic source downloads report version 0.

For prebuilt files, sign in to GitHub and open a successful manually dispatched
[Rust build](https://github.com/robhanlon22/rsAirwindowsConsolidated/actions/workflows/rust.yml?query=event%3Aworkflow_dispatch).
Look under **Artifacts**. Builds expire after seven days. Extract the
whole archive and follow [INSTALL.txt](INSTALL.txt).

For a local build, install Git, [rustup](https://rustup.rs/) and the
native tools for your platform. This workspace selects Rust 1.101.0.
Use Xcode Command Line Tools on macOS or the MSVC C++ build tools and
Windows SDK on Windows. On Ubuntu, see the packages in the
[Linux build step](.github/workflows/rust.yml).

To build the current development version, clone the repository.

```sh
git clone https://github.com/robhanlon22/rsAirwindowsConsolidated.git
cd rsAirwindowsConsolidated
cargo xtask package
```

The first build downloads the locked crates and pinned rsAirwindows
source. The command writes to `dist/` and leaves plug-in folders alone.
For one format use `cargo xtask package app`, `clap`, `vst3`, `au` on macOS
or `lv2` on Linux. Add `--debug` for a development build in `dist/debug/`.
The optional [Rack 2 build](rack/README.md#build) uses a matching SDK.

### 32-bit Windows and Linux hosts

For a 32-bit x86 host, choose the archive ending in `-windows-i686.zip`
or `-linux-i686.zip`. Each contains CLAP and VST3 with all 568 effects.
Linux also includes LV2. The standalone app and Rack module stay in
their own builds.

To build locally, add `i686-pc-windows-msvc` on Windows or
`i686-unknown-linux-gnu` on Linux with `rustup target add`. Install
the corresponding x86 MSVC tools or Linux multilib and 32-bit graphics
libraries. The [build workflow](.github/workflows/rust.yml) lists the
Ubuntu packages. Then run these commands on the target system.

```sh
cargo xtask package --i686
cargo xtask verify --i686 --gui
```

The plug-ins go in `dist/i686/`, or `dist/debug/i686/` with `--debug`.
Choose the build that matches the host process. Both builds can process
32-bit floating-point audio.

## Run the app

Open `dist/rsAirwindowsConsolidated.app` on macOS,
`dist/rsAirwindowsConsolidated.exe` on Windows or
`dist/rsAirwindowsConsolidated` on Linux. Drop a mono or stereo WAV onto
the window or choose **Open WAV**. Turn down your monitors and press
**Loop WAV**. For live monitoring, use headphones and set both default
devices to the same sample rate before choosing **Monitor input**.

From the workspace, list the effects, open a desk or render a new file
without opening an audio device.

```sh
cargo run --locked --release -p rs-consolidated-app -- --list
cargo run --locked --release -p rs-consolidated-app -- --effect ConsoleX3
cargo run --locked --release -p rs-consolidated-app -- --render PurestGain input.wav quieter.wav 1=-6
```

The renderer accepts one-based control numbers, displayed values or
normalized travel such as `1=@0.5`. Use `in=-3` and `out=-3` for the
trims. Add `--tail 8` for eight extra seconds. The output is a new
32-bit float stereo WAV with the reported delay removed. The file
appears after the render finishes. An existing file stays untouched.

## Install a plug-in

Quit the host and copy the complete file or bundle to its folder.
Create the folder if needed. If you use both 32-bit and 64-bit hosts,
keep their builds in separate scan folders. The file names are the same.

| Platform | CLAP | VST3 |
| --- | --- | --- |
| macOS | `~/Library/Audio/Plug-Ins/CLAP/` | `~/Library/Audio/Plug-Ins/VST3/` |
| Windows | `%LOCALAPPDATA%\Programs\Common\CLAP\` | `%LOCALAPPDATA%\Programs\Common\VST3\` |
| Linux | `~/.clap/` | `~/.vst3/` |

On macOS, copy `dist/rsAirwindowsConsolidated.component` to
`~/Library/Audio/Plug-Ins/Components/` for AUv2. The app contains a
separate experimental AUv3 extension. Keep it inside the app and open
the app once for discovery. The Mac bundles target macOS 14 or later
and use ad-hoc signatures without notarization.

On Linux, copy `dist/rsAirwindowsConsolidated.lv2` to `~/.lv2/`.
Use X11 or XWayland for the editor. LV2 hosts with state support and a
URI mapper can load any of the 568 factory presets. Audio also works in
hosts without a mapper, including `lv2apply`.

Reopen the host and look for **rsAirwindowsConsolidated** under
**rsAirwindows**. Rescan if needed. Separate plug-in IDs let this build
coexist with the original Consolidated and the individual effects.

CLAP accepts project rates from 1 kHz to 1 MHz. Between 44.1 and
192 kHz the effect runs directly at the project rate. Outside that
range, CLAP converts the audio and reports the added delay to the host.
See [sample rates and delay](PORTING.md#clap-sample-rates-and-delay).

## Verify and contribute

Use `cargo xtask check` and `cargo xtask test` for lint, reference
comparisons and workspace tests. After packaging, run
`cargo xtask verify --gui` to open the plug-ins in a small native host.
The [contributor guide](CONTRIBUTING.md) covers the toolchain and manual.
See [porting notes](PORTING.md) for the original behavior and
[validation](VALIDATION.md) for test coverage and limits.

Released under the [MIT license](LICENSE). See [credits](THIRD_PARTY.md)
and [dependency notices](DEPENDENCIES.txt).

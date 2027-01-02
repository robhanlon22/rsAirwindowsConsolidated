# rsAirwindows Consolidated

Independent Rust port of Paul Walker’s [Airwindows Consolidated](https://github.com/baconpaul/airwin2rack), using [rsAirwindows](https://github.com/robhanlon22/rsAirwindows) DSP. One processor per instance, selected from 565 effects; optional Plus build adds eleven. Searchable catalog, offline Airwindopedia, presets, standalone WAV/live-input app and VCV Rack module.

[Manual](https://robhanlon22.github.io/rsAirwindows/consolidated/) ·
[Get started](https://robhanlon22.github.io/rsAirwindows/consolidated/start/) ·
[Rust API](https://robhanlon22.github.io/rsAirwindowsConsolidated/api/rs_consolidated/) ·
[Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="editor/Galactic-light.png">
  <img alt="Galactic selected in the Recommended collection with five reverb controls and input and output meters" src="docs/manual/screens/Galactic.png">
</picture>

## Build

Download `rsAirwindowsConsolidated-N.tar.gz` from the
[latest source release](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases/latest)
and extract it, or clone the repository. `N` is the build number.
A Git checkout or GitHub’s automatic source archive reports build `0`.

Install [rustup](https://rustup.rs/) and the tools for your platform.
[The toolchain file](rust-toolchain.toml) selects Rust 1.101.0.

| Platform | Build tools | Desktop plug-ins |
| --- | --- | --- |
| macOS 14 or later | [Xcode Command Line Tools](https://developer.apple.com/documentation/xcode/installing-the-command-line-tools/) | CLAP, VST3, AUv2, experimental AUv3 |
| Windows | Visual Studio Build Tools with **Desktop development with C++** and the Windows SDK | CLAP, VST3 |
| Linux | C++ compiler and [Linux build dependencies](CONTRIBUTING.md#linux-build-dependencies) | CLAP, VST3, LV2 |

From the workspace root:

```sh
cargo xtask package app
```

Standalone app in `dist/`; see [WAV playback and rendering](app/README.md).

**DCVoltage** and **DitherFloat** are for offline measurement only. Use the [offline renderer](app/README.md) with playback and monitoring stopped.

## Include Plus

The `plus` Cargo feature adds eleven [rsAirwindowsPlus](https://github.com/robhanlon22/rsAirwindowsPlus) processors to the catalog.

```sh
cargo xtask-plus package
```

Default and Plus builds share plug-in IDs and filenames. Install one.

## Install a plug-in

Run `cargo xtask package` or [build one format](CONTRIBUTING.md#build-a-format).
Install according to [INSTALL.txt](INSTALL.txt). Vendor **rsAirwindows**, name **rsAirwindowsConsolidated**.

- [i686](CONTRIBUTING.md#32-bit-hosts): Windows and Linux 32-bit x86 hosts.
- [VCV Rack 2](rack/README.md): separate Apple silicon and x86-64 Linux build.

[Automation addresses control slots](PORTING.md#saved-sessions-and-automation), not effect-specific parameter identities. Switching effects can change the target of an existing lane.

## Verify and contribute

The app and desktop plug-ins share a [Rust engine](engine/README.md)
and [resizable editor](editor/README.md). See the [porting notes](PORTING.md)
for timing and saved state, the [validation record](VALIDATION.md) for C++ parity, and [Contributing](CONTRIBUTING.md) for host checks.

## Credits

Chris Johnson created the effects and wrote the Airwindopedia.
Paul Walker brought them together in one plug-in and in VCV Rack.

[Airwindows](https://www.airwindows.com/) · [Patreon](https://www.patreon.com/airwindows) ·
[YouTube](https://www.youtube.com/user/airwindows) ·
[Bluesky](https://bsky.app/profile/airwindows.com) ·
[GitHub](https://github.com/airwindows) ·
[Bandcamp](https://airwindows.bandcamp.com/)

[MIT license](LICENSE) · [Credits](THIRD_PARTY.md) ·
[Dependency notices](DEPENDENCIES.txt)

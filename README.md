# rsAirwindows Consolidated

rsAirwindows Consolidated is a plug-in that puts 565 Airwindows audio
effects in one window. You can try different reverbs, compressors, or
tape sounds on the same track without replacing the plug-in. The
standalone app lets you hear the same effects on a WAV file or live
input without opening your recording software.

Search by effect or control name. The built-in **Guide** includes Chris
Johnson’s Airwindopedia and works offline. Each instance runs one effect.
To build a chain, use several copies or the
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

From the folder containing `Cargo.toml`, build the standalone app or
skip to the [plug-in build](#install-a-plug-in).

```sh
cargo xtask package app
```

Open `dist/rsAirwindowsConsolidated.app` on macOS,
`dist/rsAirwindowsConsolidated.exe` on Windows, or
`dist/rsAirwindowsConsolidated` on Linux. See the [app guide](https://robhanlon22.github.io/rsAirwindows/consolidated/#app)
for WAV playback and live monitoring.

Keep **DCVoltage** and **DitherFloat** offline. Stop app playback and
input monitoring. In a recording program, disconnect the test track
from the master, sends, and hardware outputs. Use the
[offline renderer](app/README.md) and inspect the samples without playback.

## Include Plus

The default build includes 565 effects. The `plus` Cargo feature adds
[11 more](https://robhanlon22.github.io/rsAirwindows/?category=plus)
from [rsAirwindowsPlus](https://github.com/robhanlon22/rsAirwindowsPlus).
Run this command to package the standalone app and all desktop plug-ins
for your platform with all 576 effects.

```sh
cargo xtask-plus package
```

Turn down your monitors. In **All effects**, choose **Spit** and loop
a drum break. Raise **Lifetime** from 12 to 48 ms. Listen for the
distortion to spread from the attack into the body of the snare.
Try **Friction** on a bus with bass and drums. On a synth, use
**Beating** to bring out the pulse between two close notes or
**Fray** to spread the upper harmonics.

Send a chord and the drum loop to a stereo return running **Afterimage**.
Set **Dry/Wet** to 100%. Play the chord alone, turn **Hold** on, then
stop the chord. Bring in the drums after the reverb dies away. Listen
for the notes of the chord in the snare.

Turn down your monitors before trying **SpectralRuin**.
Loop a kick and bass line with a snare roll. Leave **Tune** at
187.5 Hz and **Dry/Wet** at 100%. Raise **Drive** slowly, then turn
**Ruin** all the way up. Set **Output** to match the bypass level.

Bring **Restore** down from 100% to 0% and listen for the pitch of
the kick to drop away. Turn it back up. Raise **Link** from 36% to
hear the noise run together between hits. Lower it to separate them.
For the original driven sound, set both **Restore** and **Ruin** to
0%. Earlier four-control SpectralRuin presets won’t load in this build.

For a gentler edit, search for **TexturePhase** or **TextureKalman**.
Try turning **Texture** down 6 dB on the same drum loop in each effect.
They share the attack detector. Listen for how each separates sustained
sound from texture. At 0 dB on all three gains, both pass the input
through with the same delay.

The Plus build also includes **ClipOnly3Mod**, **Madoggy**, and
**Slew4Mod**. Install it before opening projects that use those effects,
including projects saved with earlier versions of Consolidated. Both
builds use the same filenames and plug-in IDs. Install just one.

## Install a plug-in

For a standard build, run `cargo xtask package`. You can also
[build one format](CONTRIBUTING.md#build-a-format).
Copy the files listed in [INSTALL.txt](INSTALL.txt), then rescan for
**rsAirwindowsConsolidated** under **rsAirwindows**.

For a **32-bit x86 host** on Windows or Linux, use the
[i686 build](CONTRIBUTING.md#32-bit-hosts). Match the host’s architecture,
regardless of the audio sample format.

For [VCV Rack 2](https://robhanlon22.github.io/rsAirwindows/consolidated/rack/)
on Apple silicon or x86-64 Linux, [build the Rack package](rack/README.md)
separately.

If a track has automation, try other effects in a second instance.
[Automation follows the control’s position](PORTING.md#saved-sessions-and-automation),
so switching effects can change what a recorded move controls.

## Verify and contribute

The app and desktop plug-ins share a [Rust engine](engine/README.md)
and [resizable editor](editor/README.md). See the [porting notes](PORTING.md)
for timing and saved state, the [validation record](VALIDATION.md) for
comparisons with the original C++, and [Contributing](CONTRIBUTING.md)
for host checks. [rsMeter](https://github.com/robhanlon22/rsMeter) is the
companion analyzer.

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

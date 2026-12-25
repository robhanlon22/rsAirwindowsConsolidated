# Consolidated for VCV Rack 2

See the [Rack guide](https://robhanlon22.github.io/rsAirwindows/consolidated/rack/)
for search, CV, polyphony, MixMaster routing and block latency.

## Install

Download the `.vcvplugin` from a [manual Rust build](https://github.com/robhanlon22/rsAirwindowsConsolidated/actions/workflows/rust.yml?query=event%3Aworkflow_dispatch)
or [build it locally](#build). Choose **Help → Open user folder** in Rack.
Quit Rack and place the file in the folder for your platform. Rack
extracts the module on launch.

| Archive suffix | Folder under the Rack user folder |
| --- | --- |
| `-mac-arm64.vcvplugin` | `plugins-mac-arm64/` |
| `-lin-x64.vcvplugin` | `plugins-lin-x64/` |

## First patch

1. Set the sample rate between 44.1 and 192 kHz. Turn down your monitors.
   The module treats 5 V as digital full scale. Generators and high gain
   settings can produce loud signals.
2. Insert **rsAirwindows → Consolidated**. Patch the left input for mono
   or both inputs for stereo. Connect both outputs to your mixer.
3. Click **Galactic**, type an effect name and press Enter. Turn the
   orange knobs to adjust the sound. Set the blue depth knobs to the
   center to turn off modulation. Use **+ more** for additional controls.
4. Open **Guide** for offline listening notes, the signal path and Chris’s
   Airwindopedia article. Click outside the guide to return to the patch.

## Build

With a matching [Rack 2 SDK](https://vcvrack.com/manual/Building), a C++
compiler, GNU Make, jq, rsync and zstd, run these from the workspace root.

```sh
export RACK_DIR=/path/to/Rack-SDK
cargo xtask package rack
cargo xtask verify rack
```

The build generates `plugin.json` and writes a `.vcvplugin` to `dist/`.
The [Rack manifest](https://vcvrack.com/manual/Manifest) uses the SDK major
version. Consolidated release `N` therefore uses `2.N.0` in the manifest and
archive name. The SDK test host loads the staged binary directly. Both
commands leave your Rack user folder alone.

Chris Johnson created [Airwindows](https://www.airwindows.com/). Paul
Walker designed [Airwin2Rack](https://github.com/baconpaul/airwin2rack).
[Support Chris on Patreon](https://www.patreon.com/airwindows).

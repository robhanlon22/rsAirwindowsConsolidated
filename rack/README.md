# rsAirwindows Consolidated for VCV Rack 2

Consolidated is a VCV Rack 2 module that lets you choose from 565
audio effects without moving your cables. The first ten effect
parameters have a knob, a depth control, and a control voltage (CV) input.

Run `cargo xtask-plus package rack` with the [Rack SDK](#build) for all
576 effects. Use this build to reopen patches that use Plus effects,
including ClipOnly3Mod, Madoggy, and Slew4Mod. The standard build keeps
the name in the patch and silences the module if the effect is missing.

## Install the module

Use the complete `.vcvplugin` file from [your local build](#build).
In Rack, choose **Help → Open user folder**, then quit Rack. Copy the
file into the matching folder and relaunch Rack. Rack unpacks it for you.

| Platform | File ending | Folder inside the Rack user folder |
| --- | --- | --- |
| Apple silicon | `-mac-arm64.vcvplugin` | `plugins-mac-arm64/` |
| x86-64 Linux | `-lin-x64.vcvplugin` | `plugins-lin-x64/` |

## Signal and control limits

- The module runs at 44.1–192 kHz. Other rates silence it.
  At the default input trim, ±5 V corresponds to digital full scale.
  Start at low monitor levels. Generators and high gain settings can
  produce loud signals.
- Switching effects cuts off the old tail. CV cables and depth settings
  stay in place, so check what each cable controls after a switch.
- Keep **DCVoltage** and **DitherFloat** out of live patches. Disconnect
  the outputs before stepping through **All effects** or **Latest**.
  Leave **Include effect when randomizing** off. It can pick any
  effect in the build, even outside the selected collection.
- The default four-frame block adds three samples of delay on top of
  the effect’s own latency.

The [Rack guide](https://robhanlon22.github.io/rsAirwindows/consolidated/rack/#first-patch)
covers the first patch, extra controls, block sizes, polyphonic CV,
and the six routing modes including MixMaster.

## Build

Start in the [source folder](https://github.com/robhanlon22/rsAirwindowsConsolidated#build).
Use the matching [Rack 2 SDK](https://vcvrack.com/manual/Building), a
C++17 compiler, GNU Make, jq, rsync, and zstd. For Ubuntu, see the
[Rack host libraries](https://github.com/robhanlon22/rsAirwindowsConsolidated/blob/main/CONTRIBUTING.md#vcv-rack-2).
Set `RACK_DIR` to the extracted SDK folder containing `plugin.mk`.
With the SDK in `~/Rack-SDK`, run these commands from the workspace root.

```sh
export RACK_DIR="$HOME/Rack-SDK"
cargo xtask package rack
cargo xtask verify rack
```

The build generates `rack/plugin.json` and writes the package to `dist/`.
The [Rack manifest](https://vcvrack.com/manual/Manifest) uses the SDK
major version. Build `N` uses `2.N.0` in the manifest and filename.
Verification checks the archive and loads the staged module with the
SDK. Both commands leave your Rack user folder alone.

Chris Johnson created [Airwindows](https://www.airwindows.com/).
Paul Walker designed [Airwin2Rack](https://github.com/baconpaul/airwin2rack).
[Support Chris on Patreon](https://www.patreon.com/airwindows).

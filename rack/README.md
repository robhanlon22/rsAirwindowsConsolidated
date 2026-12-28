# rsAirwindows Consolidated for VCV Rack 2

Patch one module and switch between 568 effects without repatching
the inputs. Rack supplies its own controls. The first ten effect
parameters have a knob, a depth control, and a control voltage (CV) input.

## Install the module

Use the complete `.vcvplugin` file from [your local build](#build).
In Rack, choose **Help → Open user folder**, then quit Rack. Copy the
file into the matching folder and relaunch Rack. Rack unpacks it for you.

| Platform | File ending | Folder inside the Rack user folder |
| --- | --- | --- |
| Apple silicon | `-mac-arm64.vcvplugin` | `plugins-mac-arm64/` |
| x86-64 Linux | `-lin-x64.vcvplugin` | `plugins-lin-x64/` |

## Patch a reverb

1. Set Rack to 44.1–192 kHz. Turn down your monitors. The module
   treats ±5 V as digital full scale. Generators and high gain settings
   can produce loud signals.
2. Add **rsAirwindows → Consolidated**. Patch a short sound into **IN L**
   and both outputs to a mixer. For a stereo source, connect **IN R** too.
3. Leave **Galactic** selected. Turn the **Dry/Wet** knob down
   to hear the original attack alongside the reverb. Center the small
   depth knob to turn off modulation.
4. Choose **Guide** to read the listening notes, Chris Johnson’s
   Airwindopedia article and the signal path offline. Click outside the
   guide to return.

Click the effect name and type `PurestGain`. Press Enter to load the
first match. Switching cuts off the old tail. For effects with more
than ten controls, click the **+** count near the bottom for additional
sliders. Right-click the panel for **Routing**, **Collection**, and
**Lock effect**.

The default four-frame block adds three samples of delay before any
delay in the effect itself. The [Rack guide](https://robhanlon22.github.io/rsAirwindows/consolidated/rack/)
covers larger blocks, the six routing modes, polyphonic CV, and MixMaster.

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

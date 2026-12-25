# Consolidated for VCV Rack 2

## Install

Download the Rack artifact for your operating system and CPU or use
the `.vcvplugin` from the [local build](#build). In Rack, choose **Help →
Open user folder**. Quit Rack, place the complete file in the matching
folder below and reopen Rack. Rack extracts it on launch. See the
[VCV installation guide](https://vcvrack.com/manual/Installing) and
[user folder reference](https://vcvrack.com/manual/FAQ).

| Archive suffix | Folder under the Rack user folder |
| --- | --- |
| `-mac-arm64.vcvplugin` | `plugins-mac-arm64/` |
| `-lin-x64.vcvplugin` | `plugins-lin-x64/` |

The slug is distinct from Airwin2Rack. Existing patches continue to
request the original. The first ten parameters, depth controls, trims,
CV ports and effect names retain their original positions and patch keys.

## First patch

Insert **rsAirwindows → Consolidated**. Patch the left input for mono or
connect both inputs for stereo. A 5 V signal corresponds to digital full
scale. Begin at low monitoring levels. Switching to a generator or an
extreme gain setting can produce a loud signal.

Click **Galactic** to browse by category. Type a name or control and open
**Search results** to choose among matches. Enter loads the first match.
The arrows step through the current collection. Right-click the face to
change collections or use Chris’s order within each category. **Lock
effect** protects the choice while you randomize controls.

Click **Guide** in the upper right to read the listening notes, signal
path and Chris’s Airwindopedia article. Scroll inside the guide. Click
outside to return to the patch. The same text is available offline in the
standalone app and DAW plug-ins.

The ten orange knobs follow the first ten controls of the effect. Set each
blue depth knob to the center for no modulation. At full depth, +5 V adds
one full turn. Turn left of center to invert. CV is sampled at the end of
each block. A mono CV cable affects all voices. A polyphonic cable sends a
separate value to each. Click **+ more** for longer control banks, including
the ConsoleX desks. Rack uses its native controls and ports on every effect.
The custom GPUI desks appear in the standalone app and DAW plug-ins.

## Routing

| Mode | Inputs | Outputs |
| --- | --- | --- |
| Sum to stereo | Sum each cable. An empty right jack follows the left. | One stereo voice |
| Polyphonic | One voice per channel, left and right cables | Up to 16 stereo voices |
| MixMaster | Interleaved L/R pairs on each cable | Interleaved pairs |
| MixMaster to stereo sum | Sum all left and all right channels separately | One stereo voice |
| MixMaster to polyphonic | Interleaved pairs | Separate left and right cables |
| Polyphonic to MixMaster | Separate left and right cables | Interleaved pairs |

MixMaster places pairs 1–8 on the first cable and 9–16 on the second. Each
voice has its own processor and history. Polyphonic modes prepare all 16
voices. Large delays and reverbs can use substantial memory.

Choose a Rack rate from 44.1 through 192 kHz. Unsupported clocks mute the
module. A block of 4, 8, 16, 32 or 64 samples adds 3, 7, 15, 31 or 63
samples to the effect’s own delay. Start at 4. Larger blocks reduce
callback overhead. **Clear effect history** silences tails without changing
the controls. A new routing mode, effect, rate or block size starts with a
fresh history.

## Build

With a matching [Rack 2 SDK](https://vcvrack.com/manual/Building), a C++
compiler, GNU Make, jq, rsync and zstd, run these from the workspace root.

```sh
export RACK_DIR=/path/to/Rack-SDK
cargo xtask package rack
cargo xtask verify rack
```

The build writes a `.vcvplugin` to `dist/`. The SDK test host loads the
staged binary directly. Neither command changes your Rack user folder.

Chris Johnson created [Airwindows](https://www.airwindows.com/). Paul
Walker designed [Airwin2Rack](https://github.com/baconpaul/airwin2rack).
[Support Chris on Patreon](https://www.patreon.com/airwindows).

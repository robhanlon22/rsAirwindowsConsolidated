# Play and render WAV files

The [standalone app](../README.md#build) runs one Airwindows effect on
a looping WAV or live input. The command-line renderer processes a file
without opening a window or audio device. See [the manual](https://robhanlon22.github.io/rsAirwindows/consolidated/#app)
to try Galactic on a drum loop.

## Compare two effects

**Open WAV** accepts a mono or stereo file and leaves playback stopped.
Drop another file onto the window or press ⌘O on macOS or Ctrl+O on
Windows and Linux to replace it. Start at a low monitor level.

| Control | Playback |
| --- | --- |
| **Loop WAV** | Start or resume. The effect keeps its history across loop boundaries. |
| **Pause** | Hold the playback position and the effect’s history. |
| **Stop** | Close the stream. The next loop starts at the beginning. |

Switching effects cuts off the old tail. Render each effect to a
separate file to compare both tails. The [editor reference](../editor/README.md)
covers search, favorites, and startup choices.

## Monitor the default input

Check the startup effect before monitoring. Keep **DCVoltage** and
**DitherFloat** offline. Use headphones and start at a low level to
avoid microphone feedback.
**Monitor input** requires the default input and output devices to run
at the same rate between 44.1 and 192 kHz. The transport shows the
input device name. **Stop** releases both devices.

The app uses the first two channels, copies a mono input to both sides,
and averages the two outputs for a mono device. Extra output channels
stay silent. WAV playback follows the default output rate. If the rates
differ, the app converts the file before applying the effect.

## Render a file

Use `--render NAME input.wav output.wav` with an existing input file and
a **new** output path. See [the reverb example](https://robhanlon22.github.io/rsAirwindows/consolidated/#render)
for a full command that keeps the tail after the file ends.

Each render starts from factory settings. Supply any edits from the
window as arguments. The renderer processes the file once at its
original rate, removes the reported delay, and writes stereo 32-bit
float samples. A mono source feeds both sides. Peaks can exceed digital
full scale, so start playback at a low level.

**DCVoltage** and **DitherFloat** are offline tests. Stop playback and
input monitoring first. Use the render commands in the
[DCVoltage](https://robhanlon22.github.io/rsAirwindows/plugins/dcvoltage/#consolidated)
and [DitherFloat](https://robhanlon22.github.io/rsAirwindows/plugins/ditherfloat/#consolidated)
guides. Inspect the samples in an offline analyzer. Never play the
output files.

### Enter control values

Count controls from **1** in the order on the
[effect page](https://robhanlon22.github.io/rsAirwindows/plugins/galactic/#controls).
Each control takes one argument. Quote paths or arguments with spaces.

| Argument | Result |
| --- | --- |
| `5=20` | Set Galactic’s fifth control, **Dry/Wet**, to 20%. |
| `5=@0.2` | Set the same value using normalized dial travel from `0` to `1`. |
| `"4=Gain Match"` | Choose **Gain Match** for **Mode**, the fourth control on ADClip7. |
| `in=-3 out=-3` | Reduce the level by 3 dB before the effect and another 3 dB after it. |
| `--tail 8` | Feed the effect eight seconds of silence after the file ends to capture its decay. |

### Input and output limits

- Use a nonempty mono or stereo WAV. The [reader](src/wave.rs) accepts
  integer PCM and 32-bit float. Offline renders require 44.1–192 kHz.
- `--tail` defaults to zero and accepts 0 to 3,600 seconds, including
  fractions. The renderer rounds to the nearest frame. The WAV size
  limit is 536,870,901 stereo frames including the tail.
- Use a writable destination folder. The renderer finishes a temporary
  file there before publishing it under the requested name. If decoding
  fails or another process creates the output first, it leaves the
  destination untouched.

## Command reference

Use the following arguments after `cargo run --locked --release -p rs-consolidated-app --`
or pass them to the built executable. Replace `NAME` with the spelling
from `--list`.

| Arguments | What happens |
| --- | --- |
| No arguments | Open the editor with the saved startup effect, initially Galactic. |
| `input.wav` | Open the editor with a file ready to loop. |
| `--effect ConsoleX3 input.wav` | Open the ConsoleX3 desk. The WAV path is optional. |
| `--render NAME input.wav output.wav` | Render offline without opening a window or audio device. Append settings and a tail as needed. |
| `--list` | Print names, categories, and summaries in 565 tab-separated rows (576 with Plus). |
| `--version` or `-V` | Print the product name and build number. |
| `--help` or `-h` | Show command syntax. |

For the optional effects, build with `cargo xtask-plus package app`.
Turn down your monitors before playing these files.
To hear **Spit** on a snare, render a drum loop with **Drive** at 90%
and **Lifetime** at 12 ms. Change `2=12` to `2=48` and use a second
output name to hear the distortion last longer on each hit.

```sh
rsAirwindowsConsolidated --render Spit input.wav attack.wav 1=90 2=12
```

Try **SpectralRuin** on the same loop. Both renders use 64× drive at
187.5 Hz and a fully wet signal. The first gives you the driven sound.
The second turns up **Ruin** and brings back the pitch of the kick
with **Restore** at 100% and **Link** at 36%.

```sh
rsAirwindowsConsolidated --render SpectralRuin input.wav crush.wav 1=@1 2=187.5 3=0 4=100 5=0 out=-15
rsAirwindowsConsolidated --render SpectralRuin input.wav signed.wav 1=@1 2=187.5 3=100 4=100 5=100 6=36 out=-15
```

The output trim lowers the level by 15 dB after processing. Match the
listening levels before comparing the two files.

Try `--render TexturePhase input.wav phase.wav 4=-6` to turn
**Texture** down 6 dB. Repeat with `TextureKalman` and a new output
path to compare the two detectors. Changing only **Attack** sounds
the same because the two effects share that detector.

If **Stream stopped** appears, check that the selected devices are still
available and that the file is readable. For an **Unknown display value**
error, check the control number and its units. A value from another
effect can be valid for a different slot.

[Build the app](../README.md#build) · [Plug-in installation](../INSTALL.txt) ·
[Audio comparisons](../VALIDATION.md)

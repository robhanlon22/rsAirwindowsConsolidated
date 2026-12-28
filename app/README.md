# Play and render WAV files

The [standalone app](../README.md#run-the-app) lets you listen to one
effect on a WAV file or live input without opening a recording program.
Loop a phrase to compare sounds at the same point in a song.

To save the result, use `--render` and specify the effect and its settings
on the command line. The renderer processes the whole file at its original
sample rate. It starts from the factory settings, so you need to supply
any changes you made in the window.

## Compare two effects

1. Drop a mono or stereo WAV onto the app, or press **⌘O** on macOS or
   **Ctrl+O** on Windows and Linux. Opening a file leaves playback stopped.
2. Turn down your monitors. Choose **Loop WAV**. Use **Pause** to hold
   your place and **Loop WAV** to continue. **Stop** closes the stream.
   The next loop starts at the beginning.
3. Choose **All effects**. Search for `Galactic` and press Enter. Listen
   through the loop boundary to hear the reverb carry into the next pass.
4. Choose **Galactic2** to try a different processor. Switching starts
   a fresh history. To hear both tails, render each to its own file.

Press **⌘O** or **Ctrl+O** again to replace the loaded file. For search,
favorites, and startup choices, see [the editor](../editor/README.md).

## Monitor the default input

Use headphones and begin with a low output level. A microphone close
to a speaker can feed the processed signal back into the input.

1. Set the system’s default input and output to the same sample rate
   between 44.1 and 192 kHz.
2. Choose **Monitor input**. Allow microphone access if prompted.
   Check the device name in the transport.
3. Choose **Stop** to release both devices.

The app uses the first two channels, copies a mono input to both sides,
and averages the two outputs for a mono device. Extra output channels
stay silent. Playback uses the default output rate. If a WAV runs at a
different rate, a worker converts the file before the effect sees it.
Live monitoring requires matching device rates.

## Render a file

From the [workspace root](../README.md#build), use an existing
`input.wav` and a **new** output path. This example feeds eight seconds
of silence through Galactic after the file ends so the reverb can decay.

```sh
cargo run --locked --release -p rs-consolidated-app -- --render Galactic input.wav hall.wav --tail 8
```

A ten-second input produces an eighteen-second file. The renderer
writes stereo 32-bit float samples, removes the latency reported by the
processor, and preserves the input sample rate. A mono source feeds both
sides. Listen with the output low when testing a high-gain setting.
Float files can contain levels above digital full scale.

**DCVoltage** and **DitherFloat** are offline tests. Stop playback and
input monitoring first. Use the render commands in the
[DCVoltage](https://robhanlon22.github.io/rsAirwindows/plugins/dcvoltage/#consolidated)
and [DitherFloat](https://robhanlon22.github.io/rsAirwindows/plugins/ditherfloat/#consolidated)
guides. Inspect the samples in an offline analyzer. Never play the
output files.

### Enter control values

The [manual](https://robhanlon22.github.io/rsAirwindows/consolidated/)
lists each effect’s controls in order. Count from **1** on the command
line. Each setting is one argument. Quote the whole argument when a menu
item or a path contains spaces.

| Argument | Result |
| --- | --- |
| `1=-6` | Set **Gain** on PurestGain to −6 dB. |
| `1=@0.425` | Set the same gain using normalized travel from `0` to `1`. |
| `"4=Gain Match"` | Choose **Gain Match** for **Mode**, the fourth control on ADClip7. |
| `in=-3 out=-3` | Reduce the level by 3 dB before the effect and another 3 dB after it. |
| `--tail 0.25` | Add a quarter second, rounded to the nearest sample frame. |

For example, compare the two gain settings on the same recording.
The output samples should match.

```sh
cargo run --locked --release -p rs-consolidated-app -- --render PurestGain input.wav db.wav 1=-6
cargo run --locked --release -p rs-consolidated-app -- --render PurestGain input.wav dial.wav 1=@0.425
```

### Input and output limits

- Use a nonempty mono or stereo WAV. The [reader](src/wave.rs) accepts
  integer PCM and 32-bit float. Offline renders require 44.1–192 kHz.
- `--tail` defaults to zero and accepts 0 to 3,600 seconds. Include the
  tail when checking the WAV size limit of 536,870,901 stereo frames.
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
| `--list` | Print 568 tab-separated rows with name, category, and summary. |
| `--version` or `-V` | Print the product name and build number. |
| `--help` or `-h` | Show command syntax. |

If **Stream stopped** appears, check that the selected devices are still
available and that the file is readable. For an **Unknown display value**
error, check the control number and its units. A value from another
effect can be valid for a different slot.

[Build the app](../README.md#build) · [Plug-in installation](../INSTALL.txt) ·
[Audio comparisons](../VALIDATION.md)

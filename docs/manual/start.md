# rsAirwindows Consolidated

Consolidated is an audio plug-in that lets you switch between 565
Airwindows effects on a track. You can compare reverbs, compressors,
or tape sounds without replacing the plug-in. The standalone app lets
you [listen to a WAV file](#app) through the same effects.

Each copy runs one effect at a time. To chain effects, add another
copy or use the [individual plug-ins](https://robhanlon22.github.io/rsAirwindows/start/).
The optional [Plus build](#plus) adds eleven more effects.

![Galactic selected in the Recommended collection with five reverb controls and input and output meters](screens/Galactic.png)

<!-- downloads -->

<h2 id="app">Play a drum loop</h2>

Start with a beat that leaves some space between snare hits. In your
recording software, stop playback and mute the track before inserting
Consolidated. Check that the effect above the dials is [Galactic](#browser).
Turn down your monitors, unmute the track, and [try the reverb](#check)
on a loop.

For the standalone app, use a mono or stereo WAV.

1. [Build the app](https://robhanlon22.github.io/rsAirwindows/consolidated/start/#build),
   then open `dist/rsAirwindowsConsolidated.app` on macOS,
   `dist/rsAirwindowsConsolidated.exe` on Windows, or
   `dist/rsAirwindowsConsolidated` on Linux.
2. Drop the file onto the window or choose **Open WAV**
   (<kbd>⌘O</kbd> on macOS, <kbd>Ctrl+O</kbd> elsewhere).
3. Check the name above the dials. If you changed the startup effect,
   [choose Galactic](#browser). Turn down your monitors and choose
   **Loop WAV**.

**Pause** holds your place. Choose **Loop WAV** to resume or **Stop**
to start the next loop at the beginning. Playback follows the default
output device. For a microphone or instrument, see
[Monitor live input](#monitor).

<h2 id="check">Keep the snap of the snare</h2>

[Galactic](https://robhanlon22.github.io/rsAirwindows/plugins/galactic/),
the default effect, starts with **Dry/Wet** at 100%. You hear only
the stereo reverb. Listen for the tail of the last hit as the loop
comes back around.

Click the value under **Dry/Wet**, type `20`, and press Enter.
The crack of the snare comes back, with the reverb still spreading
out between hits. At 20%, Galactic gives the original sound and the
reverb nearly equal weight. Click **Bypass** to hear the beat alone,
then **Bypassed** to bring the reverb back.

<h3 id="render">Render a WAV with the reverb tail</h3>

Put a mono or stereo `input.wav` at 44.1–192 kHz in the source folder.
Run this command there. Choose a different name if `hall.wav` already
exists. Each render starts from factory settings, so include any
changes you made in the window.

```sh
cargo run --locked --release -p rs-consolidated-app -- --render Galactic input.wav hall.wav 5=20 --tail 8
```

`5=20` sets **Dry/Wet**, the fifth control, to 20%. The renderer
processes the file once. `--tail 8` feeds Galactic eight seconds of
silence after the last sample. A ten-second loop gives you an
eighteen-second `hall.wav`.

The renderer opens no audio device. It removes the reported delay and
writes a stereo 32-bit float WAV at the input rate. See the
[command reference](https://github.com/robhanlon22/rsAirwindowsConsolidated/blob/main/app/README.md#enter-control-values)
for normalized values, input and output trims, and file limits.

<h2 id="browser">Choose an effect</h2>

The browser on the left lists effects. The right side shows the
selected effect’s controls. Switching loads the new effect’s defaults
and cuts off the previous reverb or echoes. To compare tails, render
each effect to its own file. If you’ve recorded automation,
[check what the lanes control](#automation) before you switch.

Keep [DCVoltage](https://robhanlon22.github.io/rsAirwindows/plugins/dcvoltage/)
and [DitherFloat](https://robhanlon22.github.io/rsAirwindows/plugins/ditherfloat/)
for offline tests. In a recording program, disconnect the test track
from the master, sends, and hardware outputs before selecting either
one. In the app, stop playback and input monitoring. Use the
[offline renderer](#render) and inspect the samples without listening
to the file.

Click the collection name, initially **Recommended**, to change
collections. Choose **All effects** for the full [directory](https://robhanlon22.github.io/rsAirwindows/),
[Basic](https://robhanlon22.github.io/rsAirwindows/?category=basic)
for a short list, or
[Console desks](https://robhanlon22.github.io/rsAirwindows/?category=desks)
for the custom editors. [Latest](https://robhanlon22.github.io/rsAirwindows/?category=latest)
uses the selection from the original Airwindows collection. If a name
is missing from **All effects**, check the **Mono-compatible only**
filter in the three-dot menu.

Search for `Galactic` in **All effects**. Under **Reverb**, choose
**Galactic**. The first match can be **GalacticVibe**, a different
effect. To compare reverbs, try
[Galactic2](https://robhanlon22.github.io/rsAirwindows/plugins/galactic2/)
on the same loop.

Use the sidebar button at the top left to hide the browser. Click the
current effect name to open it again and search.

- Press <kbd>/</kbd> or <kbd>⌘F</kbd> (<kbd>Ctrl+F</kbd> on Windows and
  Linux). Type an effect, category, or control name. Use ↑ and ↓ to move
  and Enter to load. Escape clears the search.
- Choose a category, then use the arrows beside the effect name
  to step through the list. Click **A–Z** to switch to Chris’s order
  within each category.
- Choose **Start with** in the three-dot menu to change the effect that
  opens in a new instance. A saved DAW session remembers its own choice.

Press F4 for collections, F6 for categories and F10 for options. Use the
arrows and Enter to choose a menu item. If your DAW uses these keys,
click the matching control in the editor.

<h2 id="plus">Try the Plus effects</h2>

The [Plus build](https://robhanlon22.github.io/rsAirwindows/plus/#consolidated)
adds [eleven effects](https://robhanlon22.github.io/rsAirwindows/?category=plus)
to **All effects**. Use this build to reopen projects with
**ClipOnly3Mod**, **Madoggy**, or **Slew4Mod**. These are variations
on [three Airwindows designs](https://robhanlon22.github.io/rsAirwindows/plus/#variants).
The other eight effects began in Plus.

Turn down your monitors and play the drum loop through
[Spit](https://robhanlon22.github.io/rsAirwindows/plugins/spit/?product=consolidated).
Raise **Drive** to 90% and leave **Residue** at 0%. Turn **Lifetime**
from 12 to 48 ms. Listen for the crack to spread into the body of
the snare. Try
[Friction](https://robhanlon22.github.io/rsAirwindows/plugins/friction/?product=consolidated)
with a bass line under the drums,
[Beating](https://robhanlon22.github.io/rsAirwindows/plugins/beating/?product=consolidated)
on two close pitches, or
[Fray](https://robhanlon22.github.io/rsAirwindows/plugins/fray/?product=consolidated)
on a mono synth feeding a stereo track.

For a pitched reverb, turn down a stereo return in your recording
software. Send a chord and a drum loop to that return. Insert
Consolidated on the return. Choose
[Afterimage](https://robhanlon22.github.io/rsAirwindows/plugins/afterimage/?product=consolidated)
and set **Dry/Wet** to 100% and **Resonance** to 90%. Play the chord
alone and raise the return. Once you hear the chord ring, set **Hold**
to **On**. Stop the chord, wait for the tail to fade, then start the
drums. Listen for the chord in the snare.
When you reopen the project, play the chord again to set the tuning.

Try [SpectralRuin](https://robhanlon22.github.io/rsAirwindows/plus/#crush)
on a drum loop. Turn down your monitors first. Raise **Drive** slowly and
turn **Ruin** all the way up. Use **Output** to match the bypass level.
Lower **Restore** to hear the kick lose its pitch. Turn it back up
and raise **Link** from 36% to let the hiss carry between snare hits.
For the driven sound before any folding or restoration, set **Ruin**
and **Restore** to 0%.

Consolidated can’t load the old four-control SpectralRuin presets.
Before updating, record **Drive**, **Tune**, **Ruin**, and **Dry/Wet**
in the older build. Enter those values in the new one and set
**Restore** to 0% to hear the old sound.

To compare two ways of separating the cymbal from the room, try
[TexturePhase and TextureKalman](https://robhanlon22.github.io/rsAirwindows/plus/#texture)
on the same loop. Choose **Guide** to see what to listen for.

<h2 id="automation">What happens to automation</h2>

Your recording software remembers each control’s position in the
list. Galactic’s second control is **Brightness**. If you automate it
and switch to Galactic2, the same lane now moves **Sustain**. Use
another copy of Consolidated to keep the first sound and its automation
intact.

Input and output trims, bypass, and the mono output setting stay with
each copy. Stop playback before switching between effects with different
delays. In CLAP, you may hear the dry signal at the old delay until
your recording software restarts the plug-in.

<h2 id="adjust">Adjust a control</h2>

Drag a dial up or down. Hold Shift for finer changes. Double-click
a dial to reset it. To restore all the effect’s defaults at once,
choose **Reset effect controls** in the three-dot menu.

In the standard editor, click a value to choose a menu item or
type a number. Use the displayed unit and omit thousands separators.
For example, [Biquad](https://robhanlon22.github.io/rsAirwindows/plugins/biquad/)
shows **Frequency** as a percentage of Nyquist, half the project sample
rate. In a 48 kHz project, type `25` for 6 kHz. Press Enter to accept or
Escape to cancel.

Use Tab and Shift+Tab to move between controls, arrow keys to adjust
a value, and Home to return to its default. Press Enter or Space to
use a focused button. Escape closes a menu and returns focus to its
control.

At smaller sizes the browser shows fewer rows so the names stay legible.
Console desks rearrange their controls as you resize the editor. Hide
the browser to give the desk more room. Enter fader values in dB.
On a frequency control, `7.25k` means 7.25 kHz. The X3 tape lamp
measures the signal entering the tape stage, independently of the
fader. Host automation values are unchanged.

**Input** and **Output** apply up to 18 dB of gain before and after
processing. **Bypass** skips both trims and keeps the dry signal aligned
with the reported delay. On a mono track with a mono output, click the
channel setting at the foot of the window to hear either the left channel
or the average of both. The menu’s **Mono-compatible only** option filters
the list.

<h2 id="guide">Read the effect guide</h2>

Choose **Guide** or press F7. The text takes the place of the controls.
You can read the listening notes, Chris Johnson’s Airwindopedia entry
when available, and the signal path offline. For example, try
[Galactic’s Airwindopedia entry](https://robhanlon22.github.io/rsAirwindows/plugins/galactic/#airwindopedia).

The [Plus effects](#plus) have their own listening guides and signal
paths. For Chris’s original descriptions of ClipOnly3, Mackity, and
Slew4, select those names in **All effects**.

Scroll over the text or use ↑, ↓, Page Up and Page Down. Home and
End jump to the top and bottom. Choose **Controls** or press Escape
to return. The input and output meters keep running while you read.

You can also [try other effects on a loop](https://robhanlon22.github.io/rsAirwindows/start/#listen)
or [mix through Console8](https://robhanlon22.github.io/rsAirwindows/start/#console).

<h2 id="favorites">Keep favorites and notes</h2>

Click the star beside an effect, then choose **Favorites** in the browser.
The manual’s [Saved](https://robhanlon22.github.io/rsAirwindows/?category=saved)
list lives in your web browser. In **Saved**, open **Use in Consolidated**
and copy the favorites. Close the app and plug-in windows, then append
the lines to `browser.txt` in the folder below. Create the file if
needed and keep the existing settings.

- macOS `~/Library/Application Support/rsAirwindowsConsolidated/`
- Windows `%APPDATA%\rsAirwindowsConsolidated\`
- Linux `~/.config/rsAirwindowsConsolidated/` or the matching folder
  under `$XDG_CONFIG_HOME`

To add a private listening note, create `customDocs/Galactic.txt` in that
folder. Save it as UTF-8 and reopen **Guide** on Galactic. Look for
**My notes**. For another effect, use the exact name at the top of
its page.

<h2 id="monitor">Monitor live input</h2>

Use headphones and start at a low level to prevent feedback. Set the
default input and output devices to the same rate between 44.1 and
192 kHz. Check the startup effect before you choose **Monitor input**.
If it’s **DCVoltage** or **DitherFloat**, switch to an audio effect
such as [Galactic](#browser) first. Allow microphone access if prompted.
The transport shows the input device name.
Choose **Stop** to release both devices.

<h2 id="install">Install a plug-in</h2>

<!-- folders -->

For experimental AUv3, move `rsAirwindowsConsolidated.app` to Applications
and open it once. Leave the extension inside the app. Its sandbox can
have its own favorites, startup choice, and personal notes. AUv2 and
AUv3 use different plug-in IDs. Use the Consolidated preset for the
format you loaded.

<!-- /folders -->

For LV2, copy the entire `.lv2` folder to `~/.lv2/`. Choose an effect
through the factory presets or open the X11 editor in a host that
supports instance access. LV2 uses stereo input and output.

### Find the plug-in

Reopen your host and rescan. Look for **rsAirwindowsConsolidated** under
**rsAirwindows**. You can use the original Consolidated and individual
rsAirwindows plug-ins alongside this one. Each has its own identity
and session format.

The AUv2 editor fits the available screen on first use. Resize it in
your host to keep that size when you reopen the window.

Before recording automation, see
[how switching effects changes a lane](https://robhanlon22.github.io/rsAirwindows/consolidated/#automation).

<!-- i686 -->

<h3 id="rack">VCV Rack 2</h3>

On Apple silicon or x86-64 Linux, build the `.vcvplugin` package
separately. See [Consolidated for VCV Rack 2](https://robhanlon22.github.io/rsAirwindows/consolidated/rack/)
for build commands, installation, patching, CV, and polyphony.

<!-- listening -->

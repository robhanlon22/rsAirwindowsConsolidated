# rsAirwindows Consolidated

Consolidated is an audio plug-in that lets you switch between 568
Airwindows effects on a track. You can compare reverbs, compressors,
or tape sounds without replacing the plug-in. The standalone app lets
you [listen to a WAV file](#app) through the same effects.

Each copy runs one effect at a time. To chain effects, add another
copy or use the [individual plug-ins](https://robhanlon22.github.io/rsAirwindows/start/).

![Galactic selected in the Recommended collection with five reverb controls and input and output meters](screens/Galactic.png)

<!-- downloads -->

<h2 id="browser">Choose an effect</h2>

By default, Consolidated opens on [Galactic](https://robhanlon22.github.io/rsAirwindows/plugins/galactic/),
a stereo reverb. The left side of the window lists effects. The right
side shows the controls for the selected effect.

Switching resets the effect controls and cuts off the previous sound,
including any reverb or echoes. If you’ve already recorded automation,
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

<h2 id="automation">What happens to automation</h2>

Your recording software records each control by its position in the
list. If you automate **Gain** in PurestGain, then switch to Galactic,
the same lane moves **Replace**. To keep the original sound and its
automation, put the second effect in another copy of Consolidated.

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
For example, type `2500` in [Biquad](https://robhanlon22.github.io/rsAirwindows/plugins/biquad/)’s
**Frequency** field for 2.5 kHz. Press Enter to accept or Escape to
cancel.

Use Tab and Shift+Tab to move between controls, arrow keys to adjust
a value, and Home to return to its default. Press Enter or Space to
use a focused button. Escape closes a menu and returns focus to its
control.

At smaller sizes the browser shows fewer rows so the names stay legible.
Console desks rearrange their controls as you resize the editor. Hide
the browser to give the desk more room. On a Console desk, type values
in the displayed units, for example `-6` for a 6 dB fader cut or `7.25k`
for a frequency. The X3 tape lamp measures the signal entering the tape
stage, independently of the fader. Host automation values are unchanged.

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

Scroll over the text or use ↑, ↓, Page Up and Page Down. Home and
End jump to the top and bottom. Choose **Controls** or press Escape
to return. The input and output meters keep running while you read.

For more ways to listen, try the [listening tests](https://robhanlon22.github.io/rsAirwindows/start/#listen)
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

<h2 id="app">Run the app</h2>

1. [Build the app](https://robhanlon22.github.io/rsAirwindows/consolidated/start/#build),
   then open `dist/rsAirwindowsConsolidated.app` on macOS,
   `dist/rsAirwindowsConsolidated.exe` on Windows, or
   `dist/rsAirwindowsConsolidated` on Linux.
2. Drop a mono or stereo WAV onto the window or choose **Open WAV**
   (<kbd>⌘O</kbd> on macOS, <kbd>Ctrl+O</kbd> elsewhere).
3. Turn down your monitors and choose **Loop WAV**. Choose **Pause**
   to hold your place or **Stop** to start the next loop at the beginning.

Playback follows the default output device. For live sound, use
headphones to prevent feedback. Set the default input and output to the
same rate between 44.1 and 192 kHz, then choose **Monitor input**.

<h2 id="check">Check the level</h2>

Choose **All effects**, press <kbd>/</kbd>, and type `Slow Fade`.
Highlight [PurestGain](https://robhanlon22.github.io/rsAirwindows/plugins/purestgain/)
and press Enter. You can also open the app directly on this effect.

```sh
cargo run --locked --release -p rs-consolidated-app -- --effect PurestGain
```

Play a steady signal. Leave **Slow Fade** at 100%. Click the value under
**Gain**, type `-6`, and press Enter. Toggle **Bypass**. The processed
level should settle 6 dB below the original.

<h3 id="render">Render the same change to a WAV</h3>

Put a mono or stereo `input.wav` at 44.1–192 kHz in the source folder.
This command creates a new stereo 32-bit float file at the input rate
without opening an audio device. Choose an output name that doesn’t
exist yet.

```sh
cargo run --locked --release -p rs-consolidated-app -- --render PurestGain input.wav quieter.wav 1=-6
```

The renderer starts from the factory settings and removes the reported
delay. Count controls from 1 in the order on each effect page. Use the
displayed value or normalized travel. For PurestGain, `1=-6` and `1=@0.425`
set the same gain. Set the trims with `in=-3` and `out=-3`. For a reverb,
add `--tail 8` to keep eight seconds of decay. See the
[WAV guide](https://github.com/robhanlon22/rsAirwindowsConsolidated/blob/main/app/README.md)
for file limits and examples.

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

# rsAirwindows Consolidated

One Airwindows processor per instance, selected from the built-in catalog. The standalone app processes WAV files and live input through the same engine. The [Plus build](#plus) adds eleven effects.

![Galactic selected in the Recommended collection with five reverb controls and input and output meters](screens/Galactic.png)

<!-- downloads -->

<h2 id="app">Standalone app</h2>

Open the packaged app in `dist/`. Drag in a mono or stereo WAV, or use **Open WAV** (⌘O / Ctrl+O). **Loop WAV** starts playback, **Pause** retains position, **Stop** rewinds. Playback uses the default output device; see [live input](#monitor).

<h2 id="check">Default effect</h2>

[Galactic](https://robhanlon22.github.io/rsAirwindows/plugins/galactic/) is the startup effect unless overridden. Its default **Dry/Wet** is 100%; at 20%, the dry and reverb levels are nearly equal. **Bypass** excludes processing and both trims.

<h3 id="render">Offline rendering</h3>

Example: stereo 32-bit float output at the input rate (44.1–192 kHz, mono or stereo input), including an eight-second tail:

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

Switching effects loads factory defaults and discards the old processor's tail. See [automation](#automation) for control-slot behavior.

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

<h2 id="plus">Plus catalog</h2>

Enable Plus using `cargo xtask-plus package` or the `plus` Cargo feature. The additional effects appear under **All effects**. See the [Plus reference](https://robhanlon22.github.io/rsAirwindows/plus/) for processor-specific controls, including SpectralRuin and Afterimage. Standard and Plus builds share plug-in IDs.

<h2 id="automation">What happens to automation</h2>

Automation addresses the numbered control slot, not a processor-specific parameter. Galactic slot 2 is **Brightness**; Galactic2 slot 2 is **Sustain**. Changing processors can therefore repurpose an existing automation lane.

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

<h2 id="guide">Offline reference</h2>

**Guide** (F7) displays listening notes, signal paths, and the original Airwindopedia when available. The meters remain active. Escape or **Controls** returns to the editor.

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

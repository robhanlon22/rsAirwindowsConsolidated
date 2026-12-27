# Browse effects and edit controls

The [standalone app](../app/README.md) and DAW plug-ins use the same
browser. The app adds playback and monitoring controls. For the Rack
module, see [the Rack guide](https://robhanlon22.github.io/rsAirwindows/consolidated/rack/).

![Galactic highlighted in the Recommended collection with its listening notes and signal path](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/Galactic.png)

## Find an effect

Choose **All effects** to search all 568 entries. Press **/** and type
a name, category, or control. The search ignores case and looks for
every word. For example, `reverb` finds Galactic by category and
`slow fade` finds PurestGain by its second control.

Use the arrow keys to highlight a result. Press Enter to hear it.
The previous and next buttons step through the filtered list and wrap
at either end. Use the three-dot menu to choose **Chris’s order**
within each category or turn it off for alphabetical order.

- **Recommended** has 134 effects. **Basic** has 39 and **Latest** has
  311. These collections come from the original registry and overlap.
- **Favorites** shows effects you starred in this browser. Click the
  star beside the current effect to add or remove it.
- **Mono-compatible only** filters the list by the registry’s mono
  flag. It has no effect on the host’s channel layout.

If a filter hides every match, press Enter when **Enter to search all
effects** appears. The browser keeps your query and looks across the
whole catalog.

## Adjust a control

On a standard dial, drag vertically or use the wheel. Hold Shift for
fine changes. Click the value to type a number in the displayed units
or choose a menu item. Press Enter to apply a number or Escape to cancel.

Double-click a dial for its factory value. **Reset effect controls** in
the three-dot menu resets the selected effect’s controls together. It
leaves the input and output trims, bypass, and mono output choice alone.

Use **Read more** to expand the notes and **Controls** to return. The
listening exercise, signal path, and available Airwindopedia article
work offline.

## Console desks

Choose **Console desks**. Use the three-line button to hide the browser
and give the controls more room. Resize the window to reflow the desk
into a wider bank or taller arrangement. Consolidated keeps its browser
and main window size limits; the tiny meter-only window is available in
the individual ConsoleX3 and ConsoleX3Mono plug-ins. Choose **Guide**
for the notes. Each link below opens a full-size view of that desk.

Hover or tab to a control for its readout. Type `-6` for a 6 dB fader
cut, `-inf` for mute, or `7.25k` on a frequency control, then press
Enter. Append `%` for the original host percentage where available.
The X3 tape lamp measures the signal feeding the tape stage, not the
post-fader output.

| Family | Desks |
| --- | --- |
| ConsoleH | [Pre](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleHPre.png), [Channel](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleHChannel.png), [Buss](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleHBuss.png) |
| ConsoleR | [Stereo](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleR.png), [Mono](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleRMono.png) |
| ConsoleX | [Pre](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleXPre.png), [Channel](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleXChannel.png), [Buss](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleXBuss.png) |
| ConsoleX2 | [Pre](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleX2Pre.png), [Channel](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleX2Channel.png), [Buss](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleX2Buss.png) |
| ConsoleX3 | [Stereo](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleX3.png), [Mono](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleX3Mono.png) |

## Keyboard

| Key | Action |
| --- | --- |
| / | Focus search and open the browser if hidden. |
| ⌘F on macOS, Ctrl+F elsewhere | Focus search. |
| ↑, ↓, Page Up, Page Down, Home, End | Move the search highlight. |
| Enter | Load the highlighted effect or confirm an edit. |
| Escape | Clear the search or close the current menu, guide, or value field. |
| F4 | Choose a collection. |
| F6 | Choose a category. |
| F7 | Toggle the guide. |
| F10 | Open the options menu. |
| Tab, Shift+Tab | Move forward or back through standard dials and trims. |
| Arrow keys, Shift+arrow keys | Adjust the focused dial in regular or fine steps. |
| Delete or Home | Restore the focused standard dial’s factory value. |

Some hosts reserve function keys. On a Console desk, the
[shared controls](https://github.com/robhanlon22/rsAirwindows/blob/818fbac928eff22cbb0f095c6d0578d62406f2ca/editor/README.md)
handle keyboard and pointer input within the desk.

## Favorites and listening notes

To open new instances on PurestGain, select it and choose
**Start with PurestGain** in the three-dot menu. This saves the effect
name. A DAW project recalls its own [saved session](../PORTING.md#saved-sessions-and-automation),
including its own controls.

The [preference files](src/preferences.rs) live in the folder below.
AUv3 runs in its own sandbox, so it can have different preferences.

| System | Directory |
| --- | --- |
| macOS | `~/Library/Application Support/rsAirwindowsConsolidated/` |
| Windows | `%APPDATA%\rsAirwindowsConsolidated\` |
| Linux | `$XDG_CONFIG_HOME/rsAirwindowsConsolidated/` or `~/.config/rsAirwindowsConsolidated/` |

- `startup.txt` contains one effect name. A missing or unknown name
  starts Galactic.
- `browser.txt` stores the collection, order, mono filter, and one line
  per favorite. The category and search text stay in the current window.
- `customDocs/<name>.txt` holds your listening notes. For example, create
  `customDocs/ToTape7.txt`, enter a note, switch to another effect, and
  return to ToTape7. Look for **My notes** above the listening exercise.

Use UTF-8, keep each file within 64 KiB, and match the capitalization
in the [app’s list](../app/README.md#command-reference). A browser with
two favorites might store these lines.

```text
collection=Favorites
order=chris
mono=true
favorite=PurestGain
favorite=BitShiftGain
```

Each window reloads favorites when it regains focus. An editor saves
only the setting you changed and uses `browser.lock` to avoid overwriting
another window’s edits. If **Could not save browser preferences**
appears, retry once the other window has finished. If it persists,
check the folder’s write permissions and the size of `browser.txt`.

## Editor integration

The [GPUI scene](src/paint.rs) uses the suite’s
[native window bridge](https://github.com/robhanlon22/rsAirwindows/tree/818fbac928eff22cbb0f095c6d0578d62406f2ca/gpui).
Each desk reads controls and meters from its own [session](../engine/README.md).
The [input handler](src/input.rs) queues edits until the view releases
its borrow, then forwards them to the host. Painting a reflowed desk
also drains pending edits before callbacks. Drags keep receiving movement
and release events outside the control. Resizing, losing focus or closing
the view ends the gesture.

[Render a preview](../site/README.md#update-examples) ·
[Check editor behavior](../VALIDATION.md#editor-and-manual)

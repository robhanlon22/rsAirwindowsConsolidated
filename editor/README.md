# The Consolidated editor

The app and the DAW plug-ins use the same [GPUI scene](src/paint.rs).
The host supplies the parent window. [airwindows-gpui](https://github.com/robhanlon22/rsAirwindows/tree/c6ceb01912ccee03035b30f70271dfe65961e577/gpui)
provides the native surface and event handling. The standalone app
adds a transport for WAV playback and live input.

![Galactic with its controls, listening notes and signal path](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/Galactic.png)

## Console desks

Choose **Console desks** and hide the browser with the three-line button
to give the controls more room. Choose **Guide** to read the effect notes.
The 13 desks use the
[shared rsAirwindows editor](https://github.com/robhanlon22/rsAirwindows/blob/c6ceb01912ccee03035b30f70271dfe65961e577/editor/README.md).

| Family | Desks |
| --- | --- |
| ConsoleH | [Pre](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleHPre.png), [Channel](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleHChannel.png), [Buss](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleHBuss.png) |
| ConsoleR | [Stereo](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleR.png), [Mono](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleRMono.png) |
| ConsoleX | [Pre](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleXPre.png), [Channel](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleXChannel.png), [Buss](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleXBuss.png) |
| ConsoleX2 | [Pre](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleX2Pre.png), [Channel](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleX2Channel.png), [Buss](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleX2Buss.png) |
| ConsoleX3 | [Stereo](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleX3.png), [Mono](https://robhanlon22.github.io/rsAirwindows/consolidated/screens/ConsoleX3Mono.png) |

Each desk reads its live controls and meter feed from the current
session. The selected effect owns the meanings of its slots. Gestures
go back to the host after the view releases its borrow. Mouse moves
and releases continue outside the original control during a drag.
Closing a view or losing focus ends the gesture.

## Keyboard

| Key | Action |
| --- | --- |
| / or ⌘F, Ctrl+F | Find an effect, category or control |
| ↑, ↓, Page Up, Page Down, Home, End | Navigate search results |
| Enter | Load the highlighted effect or confirm a typed value |
| Escape | Close the current menu, guide or entry field, or clear the search |
| F4, F6 | Choose a collection or category |
| F7, F10 | Open the guide or options |
| Tab, Shift+Tab | Move through standard dials and trims |
| Arrow keys, Shift+arrow keys | Adjust the focused control, with Shift for finer steps |
| Delete or Home | Restore the standard dial’s factory value |

Drag up or down, use the wheel or double-click to reset. Click a standard
dial’s value to enter a displayed number or choose a menu item. On custom
desks the shared controls handle their own keyboard and pointer events.
Some hosts reserve function keys.

## Favorites and listening notes

Use the star to add or remove an effect. Browser choices live in
`browser.txt`, the new-instance effect in `startup.txt` and your notes
in `customDocs/<name>.txt` under the following folder.

| System | Directory |
| --- | --- |
| macOS | `~/Library/Application Support/rsAirwindowsConsolidated/` |
| Windows | `%APPDATA%\rsAirwindowsConsolidated\` |
| Linux | `$XDG_CONFIG_HOME/rsAirwindowsConsolidated/` or `~/.config/rsAirwindowsConsolidated/` |

For example, save a short UTF-8 note in `customDocs/ToTape7.txt` and select
ToTape7 again. Match the spelling and capitalization of the effect name.
Keep each file within 64 KiB. Open editors refresh their stars when
they regain focus. Changing a filter in one window preserves favorites
added in other windows. If a window cannot save, check the message
at the bottom and retry after the other window finishes writing.
The AUv3 extension uses its own sandbox. A DAW session recalls its
own effect even if you change your startup choice.

The [manual guide](../site/README.md) explains how to render and inspect
fresh previews.

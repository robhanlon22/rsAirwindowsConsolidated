# Consolidated for VCV Rack 2

Consolidated is an effects module for VCV Rack 2. You can switch among
565 effects while the cables stay in place. The first ten controls
accept modulation from control voltages (CV). For a separate module
per effect with a CV input for every control, use
[rsAirwindows for Rack](https://robhanlon22.github.io/rsAirwindows/rack/).
The panel follows Rack’s light or dark panel preference.

For all 576 effects, build the module with `cargo xtask-plus package rack`.
Use this build to reopen patches with any of the
[Plus effects](https://robhanlon22.github.io/rsAirwindows/?category=plus),
including **ClipOnly3Mod**, **Madoggy**, and **Slew4Mod**. If a saved
effect is unavailable, the module keeps its name and stays silent.

<!-- patch -->

<h2 id="first-patch">Give a snare a reverb tail</h2>

1. Set Rack to 44.1–192 kHz and turn down your monitors. Add
   **rsAirwindows → Consolidated**. A new module opens on **Galactic**.
2. Patch a snare into **IN L**. For a stereo source, connect **IN R**
   too. The module treats ±5 V as digital full scale. Connect **OUT L**
   and **OUT R** to your mixer.
3. At **Dry/Wet** 100%, you hear the reverb alone. Turn the large
   **Dry/Wet** knob down to about 20% to bring back the snap of
   each hit.

To vary the mix, patch a slow sine wave into the CV jack beside
**Dry/Wet**. Turn the small depth knob a little clockwise from center.
Listen for the snare to move forward as the reverb recedes. Return
the depth knob to center to stop the modulation.

### Switch effects safely

Keep **DCVoltage** and **DitherFloat** out of live patches. Use the
[offline renderer](https://robhanlon22.github.io/rsAirwindows/consolidated/#render)
for those tests. Disconnect the outputs before stepping through
**All effects** or **Latest** with the arrows. Both include **DCVoltage**.
Generators and high gain settings can be loud.

Changing effects cuts off the old tail. The CV cables and depth
settings stay in place, so check what each cable controls before
reconnecting the outputs.

Click the effect name to browse by category. To search, type an effect
or control name and open **Search results**. With the outputs connected,
choose an effect by name from the list. Enter loads an exact match
in the current collection. If there’s no exact match, it loads the
first result.

Right-click the panel to change **Collection** or **Routing**. Select
**Chris’s order** to sort effects within each category. Leave
**Include effect when randomizing** off. It can pick any effect
in the build, even outside your collection. **Lock effect** keeps the
selected effect while you randomize its controls. Turn it off to
browse again.

### Find controls and notes

The first ten controls each have a large knob, a small depth knob,
and a CV jack. Click the **+** count near the bottom for additional
sliders, including those on the ConsoleX desks. Rack uses its own
controls and ports for every effect. The custom desks appear in the
standalone app and DAW plug-ins.

Click **Guide** in the upper right to read the listening notes, Chris
Johnson’s Airwindopedia entry when available, and the signal path.
Scroll inside the guide. Click outside to return to the patch. You can
read the same text offline in the standalone app and plug-ins.

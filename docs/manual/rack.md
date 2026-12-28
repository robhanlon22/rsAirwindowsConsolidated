# Consolidated for VCV Rack 2

Consolidated is an effects module for VCV Rack 2. You can switch among
568 effects while the cables stay in place. The first ten controls
accept modulation from control voltages (CV). For a separate module
per effect with a CV input for every control, use
[rsAirwindows for Rack](https://robhanlon22.github.io/rsAirwindows/rack/).
The panel follows Rack’s light or dark panel preference.

<!-- patch -->

<h2 id="first-patch">First patch</h2>

Turn down your monitors and insert **rsAirwindows → Consolidated**.
Patch a drum loop into **IN L** for mono or connect both inputs for
stereo. A 5 V signal corresponds to digital full scale. Connect both
outputs to your mixer. Turn down **Dry/Wet** on the default Galactic
reverb to hear the original drum hit more clearly.

Keep **DCVoltage** and **DitherFloat** out of live patches. Use the
[offline renderer](https://robhanlon22.github.io/rsAirwindows/consolidated/#render)
for those tests. With the outputs connected, choose effects by name.
Generators and high gain settings can be loud.

Click the effect name, type `PurestGain`, and press Enter. If there’s
no exact match in the collection, Enter loads the first result. To search
by control, type its name and open **Search results**. Changing effects
keeps your CV cables and depth settings, so check what each cable controls.

Disconnect the outputs before using the arrows to step through
**All effects** or **Latest**. Both include **DCVoltage**.

Right-click the panel to change collections or use Chris’s order within
each category. Leave **Include effect when randomizing** off. It can
pick any of the 568 effects, even outside your collection. **Lock effect**
keeps the selected effect while you randomize its controls.

Click **Guide** in the upper right to read the listening notes, Chris
Johnson’s Airwindopedia entry when available, and the signal path.
Scroll inside the guide. Click outside to return to the patch. You can
read the same text offline in the standalone app and plug-ins.

The ten large knobs follow the first ten controls of the effect. Each
has a smaller depth control and CV jack. Click the **+** count near the
bottom for more controls, including those on the ConsoleX desks. Rack
uses its own controls and ports on every effect. The custom desks
appear in the standalone app and DAW plug-ins.

# Consolidated for VCV Rack 2

VCV Rack module with a selectable processor and CV inputs for the first ten parameters. [Individual Rack modules](https://robhanlon22.github.io/rsAirwindows/rack/) expose CV on every parameter. The Plus build uses `cargo xtask-plus package rack`. A missing effect retains its name in the patch and mutes the module.

<!-- patch -->

<h2 id="first-patch">Signal and CV inputs</h2>

Supported rates: 44.1–192 kHz. ±5 V corresponds to digital full scale. **IN R** follows **IN L** when unpatched. The default effect is Galactic. The small depth knobs scale bipolar CV for their respective controls.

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

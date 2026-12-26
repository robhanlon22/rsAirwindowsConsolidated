# Validation

These checks measure separate parts of the port. The
[comparison guide](validation/README.md) gives the commands.
[Porting notes](PORTING.md) identify the source revisions and the
deliberate changes to the original.

## Reference renders

| Check | Signals and settings | Passing condition |
| --- | --- | --- |
| Original registry | All 537 registrations at `3117e4a` | Names, categories, order, mono flags and collections match the extracted table |
| Original callback | 23-frame channel-specific patterns at 44.1, 48, 96 and 192 kHz | All 960 cases match the C++ output at host precision |
| Original Rack callbacks | DCVoltage and BitShiftPan, six modes, five block sizes, three CV layouts and four rates | Every output voltage and channel count matches for all 720 cases |
| Shared processors | 568 effects × four clocks × two precisions, 63 frames at factory settings | Identical output to a separately activated rsAirwindows kernel, correct latency, finite samples and no heap activity in the measured callbacks |
| Session changes | Valid, truncated and malformed state, selections during rendering and editing, grouped automation, bypass and latency changes | A failed load preserves the session. The current callback keeps its processor. A suspended edit cannot overwrite a recycled bank. A new latency takes effect at the agreed boundary. |
| WAV rendering | Mono and stereo inputs, dry delay, tails and 24-bit PCM at 96 kHz | Display and normalized settings write identical floats. Existing files stay intact. Failed reads leave no partial WAV. |
| WAV playback | A short stereo loop at 44.1 kHz, played at its original clock, 48 and 96 kHz | Both channels retain their levels. Pause consumes no samples. The worker exits when the output disconnects. |

The original comparison uses BitShiftGain, BitShiftPan, LeftoMono,
RightoMono, DCVoltage and PurestGain. Each runs in single and double
precision with stereo, mono input to stereo, mono left and mono average.
Five level and bypass settings include unity, the unity deadband, nonzero
trims, output silence and bypass. Clang on macOS and GCC on Linux both
matched. This exercises the original callback with stand-ins for the
JUCE buffer and bus interfaces.

The full catalog comparison uses the Rust suite as its reference. It
checks selection and rendering through Consolidated. For per-effect
comparisons with Chris’s originals and calibration decisions, see
[rsAirwindows validation](https://github.com/robhanlon22/rsAirwindows/blob/aa7fed630459ddf105f5b4fe6f0e39a7ecf6d5d8/VALIDATION.md).
Repeated tests of a short factory block cannot cover every parameter,
long feedback history or interaction between effects and host automation.

## Native plug-ins

`cargo xtask verify --gui` loads the packaged binaries. It compares
rendered samples with a separate Rust session at 44.1, 47.952048, 48,
88.2, 96, 132.3, 176.4 and 192 kHz. The host allocates its 2,051-frame
test buffers on the heap before processing. It uses synthetic inputs
and a temporary parent window. CI also runs the CLAP and VST3 checks
without windows on a thread with a 1 MiB stack.

On Windows and Linux, `cargo xtask verify --i686` runs a 32-bit x86
host against the modules in `dist/i686/`. Packaging checks each PE or
ELF image and selects the VST3 directory for that processor. The host
looks up the paths independently, loads the binaries and repeats the
audio and state comparisons. CI runs the same 568-effect engine test
in the x86 process, including the allocation checks.

Linux CI checks every generated Turtle file with `lv2_validate` and
uses a private Xvfb display for both architectures. The host
opens the editor, checks that it paints, resizes it and opens it again.
It holds the first press during keyboard focus transfer, then drags
Galactic’s Replace dial in CLAP and VST3 or the ConsoleX3 fader in LV2.
The first drag must send a complete automation gesture on release.
On reopen, moving focus away must end the gesture before release.
The CLAP host then destroys the editor during another drag. It checks
that the plug-in unregisters its timer and ends the gesture without
another timer tick.

On macOS the host reads the five packaged property lists with `plutil`.
It compares bundle identifiers and version fields with the expected
release, checks the Audio Unit subtypes and factories, and verifies the
AUv3 principal class. The host gets these expectations independently of
the packager.

| Format | Additional coverage |
| --- | --- |
| CLAP | Catalog-wide state and parameter queries, all three bus layouts, timed changes, truncated input, restart and delayed dry audio. Separate tests exercise gesture retries across selection and document changes. |
| VST3 | Component and controller interfaces, all 568 state round trips and parameter displays, short state reads, stepped bypass, interpolated trim with repeated endpoints, invalid queue entries, window attachment and sizing |
| AUv2 | Process-local Audio Component registration, parameter and property queries, single and double renders, preset loads and the Cocoa view |
| AUv3 | All 568 factory parameter trees and stereo renders at 48 kHz. Retained controls, document recall, host latency notifications, scheduled steps and ramps, eight AUv3 presets and rejection of the eight AUv2 counterparts. |
| LV2 | Lilv discovery of 46 ports, state, X11 and all 568 presets with `--lv2-info`. The native host tests audio without a URI mapper, mapping at creation or during state calls, all 568 factory state round trips, invalid state, crossed channels and a resize before the first idle callback. |
| Rack 2 | SDK registration, saved patch, 16 channels, four rates, malformed routing and block settings, last faders of ConsoleX3 and ConsoleXPre |

The [AUv3 host](auv3/examples/auv3_host.rs) runs separately using the
registered view controller class. It tests Galactic in all three planar
f32 layouts at eight rates. It checks borrowed and supplied audio buffers,
crossed inputs, bypass and zero Rust heap activity during rendering.
It checks the output trim during a ramp that spans two callbacks. The
parameter tree reports the destination and the saved session recalls
the last rendered value. Ramps on menus and switches must do nothing.
The AppKit check opens, resizes, detaches and reopens the editor.
This in-process test leaves system extension discovery and out-of-process
hosting unverified.

The [Rack comparison](validation/rack_reference.cpp) runs the original
mono and polyphonic callbacks alongside the packaged module. Each render
covers four blocks with changing audio and trims. Modulation returns to
the same value at each block boundary. This isolates the timing of CV
sampling from the suite’s smoothing of changing targets. MixMaster inputs
use both full cables when comparing the two polyphonic implementations.

[Rust tests](rack/src/tests.rs) compare all 568 selections with the named
processor at 48 kHz, including the 15 samples of delay for a 16-sample
block. They check changing CV targets, all 16 pair counts, short and
odd cables, mono CV fan-out, per-channel CV, gain and allocation counts
across voice replacement. The Rack host test uses the SDK’s real module
interface without opening the full Rack application. The optional
NanoVG preview checks all 568 guide layouts with a supplied font.
It does not test Rack’s own window, scrolling or cable gestures.

## Independent validators

[clap-validator 0.4.1](https://github.com/free-audio/clap-validator/tree/0.4.1)
ran all 44 checks on the macOS CLAP bundle. It passed 36 with no
failures or warnings. The eight skips cover optional preset discovery,
note ports, port activation and configurable audio ports. The varying-rate
test passed on one instance across all 13 clocks, including 8 kHz,
768 kHz and 1,234.5678 Hz.

The [CLAP host](validation/src/clap.rs) also checks a tone against the
reported delay, compares the dry samples exactly and returns to a native
rate. The [clock tests](engine/tests/host_rates.rs) cover both precisions,
one-frame callbacks, filter rejection, automation timing and reset.
They compare a two-millisecond control ramp with and without a bypass
interval at 8, 32, 384 and 768 kHz.
They measure heap activity with a change on every frame and distinguish
processor delays that round to the same project sample.

```sh
cargo test --locked -p rs-consolidated --test host_rates
clap-validator validate "$PWD/dist/rsAirwindowsConsolidated.clap"
```

On macOS use [pluginval](https://github.com/Tracktion/pluginval) as an
independent VST3 check. The local strictness 10 run includes GUI
lifecycle, layout negotiation, resizes, one-sample buffers, automation
and parameter fuzzing. Run it on a freshly packaged bundle.

```sh
pluginval --strictness-level 10 --validate "$PWD/dist/rsAirwindowsConsolidated.vst3"
```

## Editor and manual

The [editor tests](editor/src/tests.rs) check search, menu navigation,
drag cancellation, text conversion, merging favorites across windows
and preservation of locked or malformed preferences. Each of the 13
desks gets a complete keyboard pass and fader drags at two aspect
ratios, including releases outside the desk and focus loss. The
optional Metal test draws actual scenes at the default size. Inspect
the standard editor, menus, guide and each desk before copying images
to the [manual](site/README.md).

The [suite manual](https://robhanlon22.github.io/rsAirwindows/consolidated/) build checks all 568 pages, source revisions, comparison
records, signal paths, presets, Open in the app commands, desk images
and internal links. The browser checks cover 320, 390, 768, 1024 and
1440 pixel widths, light and dark themes, search, collections, saved
effects, clipboard and preset download.

## Limits

The host tests use local binaries. They leave the host’s installed
plug-ins, scratch projects and user files alone. They do not establish
compatibility with every DAW, hardware input, audio device, screen reader
or plug-in scanner. A cross-compile alone cannot establish Windows
rendering or window behavior. Keep these checks distinct from a signed
and notarized release or a listening test in a real session.

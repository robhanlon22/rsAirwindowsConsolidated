# Code and credits

Chris Johnson wrote the [Airwindows effects](https://github.com/airwindows/airwindows)
and [Airwindopedia](https://www.airwindows.com/airwindopedia/).
[Support Chris on Patreon](https://www.patreon.com/airwindows).

Paul Walker wrote [Airwindows Consolidated](https://github.com/baconpaul/airwin2rack/tree/3117e4ac6f89dea46070b18054a5388c2239dc4f).
The registry, collections, bundled Airwindopedia text, effect selection,
level controls and other parts of this port come from that project. Its
[MIT license](LICENSE) applies.

The audio processors, control metadata, console meters, native GPUI
bridge, effect directory, offline articles and AU examples come from
[rsAirwindows](https://github.com/robhanlon22/rsAirwindows/tree/f9edf3e6c881fb1912b9222ef7fb153c72dd1cb4).
The [shared console editor](https://github.com/robhanlon22/rsAirwindows/blob/f9edf3e6c881fb1912b9222ef7fb153c72dd1cb4/editor/README.md)
draws the 13 desks and the standard dials. Consolidated also uses the suite’s
shared plug-in adapters, validation hosts, packaging and release tools.
The editor, contributor checks and documentation draw on work in
[rsMeter 0.3.1](https://github.com/robhanlon22/rsMeter/tree/6e75c3f60995ced1e0d41da97c8ed0f538dbf10e).
Their MIT notices follow. See [DEPENDENCIES.txt](DEPENDENCIES.txt)
for the other Rust dependency notices.

The Baseview 0.4.2 notice in [DEPENDENCIES.txt](DEPENDENCIES.txt) also
covers the suite’s copy for X11 and 32-bit Windows. It handles 32-bit
window IDs and keeps the first drag active while the X11 editor takes focus.

The optional Rack module uses the API of the
[VCV Rack 2 SDK](https://vcvrack.com/manual/Building), copyright VCV.
See the SDK’s LICENSE.html for its terms and plug-in exception. The SDK
and Rack host library are separate downloads. Linux plug-ins use the
[LV2 state interface](https://lv2plug.in/ns/ext/state) and
[UI extension](https://lv2plug.in/ns/extensions/ui).

MIT License

Copyright (c) 2018 Chris Johnson

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

MIT License

Copyright (c) 2026 Chris Johnson

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

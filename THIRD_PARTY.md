# Code and credits

Chris Johnson wrote the [Airwindows effects](https://github.com/airwindows/airwindows)
and the [Airwindopedia](https://www.airwindows.com/wp-content/uploads/Airwindopedia.txt).
[Support Chris on Patreon](https://www.patreon.com/airwindows).

Paul Walker created [Airwindows Consolidated](https://github.com/baconpaul/airwin2rack/tree/3117e4ac6f89dea46070b18054a5388c2239dc4f).
This port draws on its registry, collections, bundled Airwindopedia
text, effect selection, level controls, and Rack routing. See the
[project license](LICENSE) and [source map](PORTING.md#where-the-behavior-lives).

## Shared code

[rsAirwindows](https://github.com/robhanlon22/rsAirwindows/tree/6da85f225110ce2d00a058fedb3419006828b638)
provides the processors, control metadata, meters, native GPUI bridge,
and [shared editor](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/editor/README.md)
for the 13 desks and standard dials. It also supplies the offline catalog,
articles, plug-in adapters, validation hosts, packaging, and release tools.
The optional [rsAirwindowsPlus](https://github.com/robhanlon22/rsAirwindowsPlus/tree/c5b3b24cb7b441974e6a647e1cedd78a5c702936)
dependency supplies five more processors and their offline guides.
The [Consolidated guides](docs/manual/), screenshots, and Audio Unit
presets come from the [suite manual at 2b1f086e](https://github.com/robhanlon22/rsAirwindows/tree/2b1f086e08590dacb9fe4c840e0261e5e5f67597/site).
The editor, contributor checks, and
documentation draw on [rsMeter 0.3.1](https://github.com/robhanlon22/rsMeter/tree/6e75c3f60995ced1e0d41da97c8ed0f538dbf10e).
Their MIT notices follow.

[DEPENDENCIES.txt](DEPENDENCIES.txt) lists the Rust dependency notices.
The Baseview 0.4.2 notice also covers the suite’s copy for X11 and
32-bit Windows. That copy handles 32-bit window IDs and keeps the first
drag active while the X11 editor takes focus.

## Host interfaces

The optional module uses the [VCV Rack 2 SDK](https://vcvrack.com/manual/Building),
copyright VCV. The SDK and Rack host library are separate downloads.
See the SDK’s `LICENSE.html` for its terms and plug-in exception.
Linux plug-ins use the [LV2 state interface](https://lv2plug.in/ns/ext/state)
and [UI extension](https://lv2plug.in/ns/extensions/ui).

## License notices

MIT License

Copyright (c) 2026 Rob Hanlon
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

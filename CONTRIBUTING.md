# Contributing to rsAirwindowsConsolidated

You can test all 565 effects through the Rust engine without installing
a plug-in. Install the [build tools](README.md#build) and use a full
clone if you plan to [compare against airwin2rack](validation/README.md).
Those tests read the original C++ from Git history. A numbered source
release or shallow checkout is enough for the Rust tests alone.

```sh
git clone https://github.com/robhanlon22/rsAirwindowsConsolidated.git
cd rsAirwindowsConsolidated
cargo test --locked -p rs-consolidated
cargo test --locked -p rs-consolidated --features plus
```

Run commands from the workspace root. The [source map](PORTING.md#where-the-behavior-lives)
connects each Rust module to the original code.

## Check a change

```sh
cargo xtask check
cargo xtask test
```

- `check` runs rustfmt and Clippy. Use `cargo xtask check --format` to
  apply formatting before linting.
- `test` checks the 16 Audio Unit preset files, tests the default engine,
  editor and app, and runs the workspace tests with Plus, including
  Rustdoc examples. On macOS and Linux it also tests the sync helper
  offline and compares the original registry and C++ callback. Use
  Python 3.11 or later and a C++17 compiler. Set `CXX` to select it.
- Without the original history, use `cargo test --locked --workspace --all-features`.
  The [comparison guide](validation/README.md) lists the narrower checks.

Keep allocation, file access, locks, and processor destruction off the
audio thread. Confine unsafe Rust to the [native boundaries](PORTING.md#unsafe-boundaries).
The workspace denies it by default. Scope each exception with
`#[expect(unsafe_code, reason = "…")]`. Explain ownership, lifetime,
and threading assumptions in a `// SAFETY:` comment next to each unsafe
block or implementation.

For local hooks, install [pre-commit](https://pre-commit.com/) and run
`pre-commit install --install-hooks --allow-missing-config`. Use
`pre-commit run --all-files` to check the whole tree.

## Linux build dependencies

On Ubuntu 24.04, install the compiler tools and libraries for audio,
fonts, graphics, and window management. Building needs no display.

```sh
sudo apt-get update
sudo apt-get install --no-install-recommends build-essential pkg-config \
  libasound2-dev libfontconfig1-dev libx11-xcb-dev libxcb-xkb-dev \
  libxkbcommon-x11-dev libxcb-cursor-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxcb-render0-dev libxcb-shm0-dev libxcb-randr0-dev libxcb-xinput-dev \
  libxkbfile-dev libwayland-dev libvulkan-dev libegl1-mesa-dev libgl1-mesa-dev \
  libudev-dev libssl-dev fonts-dejavu-core
```

Add these packages for a virtual X11 display, software rendering, and
LV2 discovery and validation.

```sh
sudo apt-get install --no-install-recommends xvfb xauth mesa-vulkan-drivers \
  libgl1-mesa-dri lilv-utils lv2-dev sordi
```

## Build a format

Use `cargo xtask package` for the complete desktop build. For a smaller
build, give one or more format names. Each command writes to `dist/`
and includes [installation instructions](INSTALL.txt) and notices.

| Command | Output in `dist/` |
| --- | --- |
| `cargo xtask package app` | Standalone app. On macOS the app contains the experimental AUv3 extension. |
| `cargo xtask package clap vst3` | `rsAirwindowsConsolidated.clap` and `rsAirwindowsConsolidated.vst3` |
| `cargo xtask package au` | `rsAirwindowsConsolidated.component` for AUv2 on macOS |
| `cargo xtask package lv2` | `rsAirwindowsConsolidated.lv2/` with presets and the X11 editor on Linux |

Add `--debug` for a development build in `dist/debug/`. Check the
[app guide](app/README.md) for command-line examples.

For a one-off Intel build of VST3 and AUv2, see the
[macOS Sierra porting notes](docs/sierra.md). The standard packager
targets newer macOS releases.

The [Dock icon](xtask/src/macos/icon.rs) belongs to this app. The shared
packager draws it at each size. Xcode 26 or later also builds the adaptive
catalog for [light](app/icon-light.png) and [dark](app/icon-dark.png)
appearances. On macOS, run `cargo test --locked -p xtask the_opening_meets_the_center_seam`
to check the artwork’s bounds and center seam.

## Test the packaged plug-ins

Build the complete desktop set before running the test host. A partial
build can leave other formats missing or out of date. The host loads
local files directly and uses synthetic audio. It leaves installed
plug-ins and audio devices alone.

```sh
cargo xtask package
cargo xtask verify --gui
```

To test all 570 effects, run `cargo xtask-plus package` followed by
`cargo xtask-plus verify`. Both commands pass `--features plus` to their
Cargo builds. Use the same prefix for Rack, or when building a subset
of the formats. Both catalogs use the same output paths. Rebuild the
complete set when switching between them.

Use `cargo xtask verify` for headless audio and state checks. Add
`--debug` to both commands for `dist/debug/`. On Linux, add `--lv2-info`
for discovery and every preset name. The
[host checks](validation/README.md#test-the-packaged-binaries) cover
AUv3, Linux pointer tests on a private X11 display, and the small-stack
host. See [validation](VALIDATION.md) for the signals and pass criteria.

## 32-bit hosts

Use `--i686` for x86 CLAP and VST3 on Windows or Linux, plus LV2 on
Linux. Each plug-in contains the full selected catalog. The build tool
runs natively and a 32-bit test host loads the plug-ins. The i686
build omits the standalone app and Rack module.

On **Windows**, install the x86 MSVC tools and add the Rust target.

```sh
rustup target add i686-pc-windows-msvc
```

On **x86-64 Ubuntu 24.04**, enable i386 packages and install the multilib
linker and 32-bit desktop libraries alongside the native tools above.

```sh
rustup target add i686-unknown-linux-gnu
sudo dpkg --add-architecture i386
sudo apt-get update
sudo apt-get install --no-install-recommends gcc-multilib \
  libx11-xcb1:i386 libxkbcommon-x11-0:i386 libxcb-cursor0:i386 \
  libxcb-shape0:i386 libxcb-xfixes0:i386 libxcb-randr0:i386 \
  libxcb-xinput0:i386 libxkbfile1:i386 libfontconfig1:i386 libegl1:i386 \
  libegl-mesa0:i386 libgl1:i386 libgl1-mesa-dri:i386 libgles2:i386
```

Then build and test on that system.

```sh
cargo xtask package --i686
cargo xtask verify --i686 --gui
```

The outputs go to `dist/i686/` or, with `--debug`, `dist/debug/i686/`.
The filenames and plug-in IDs are the same at both widths. Use separate
scan folders so copying one build cannot replace the other.

## VCV Rack 2

On Apple silicon or x86-64 Linux, [build and test the module](rack/README.md#build)
against the matching Rack SDK. CI uses 2.6.6. On Ubuntu 24.04, add
the Rack tools and host libraries to the [Linux build dependencies](#linux-build-dependencies).

```sh
sudo apt-get install --no-install-recommends jq rsync zstd libgl-dev \
  libasound2-dev libjack-jackd2-0 libpulse0 libx11-dev libxrandr-dev \
  libxcursor-dev libxi-dev libxinerama-dev
```

Keep `RACK_DIR` set when running the
[original Rack comparison](validation/README.md#compare-rack-routing).
The desktop `package` and `verify` commands omit Rack.

## Sync with Airwindows

To see what changed in the suite, Plus and the reference browser,
run the inventory from a full clone with Python 3.11 or later.

```sh
python3 -B .agents/skills/airwindows-consolidated-sync/scripts/upstream_delta.py --fetch
```

The helper fetches all three public tips and lists the changes since
each pin. It compares the original menu with the [offline registry](https://github.com/robhanlon22/rsAirwindows/tree/main/manual)
and checks the suite revision required by Plus. It leaves your branch,
index, working files and pins unchanged.

For an offline Plus review, replace `--fetch` with `--plus "$plus_tip"`.
The helper checks that commit against the suite in your checkout. Add
`--suite "$suite_tip"` to review a coordinated update. Each option also
accepts a base and a tip for an explicit range. The
[sync checklist](.agents/skills/airwindows-consolidated-sync/SKILL.md)
covers the checks for each source and how to verify a squash merge.

- [rsAirwindows](https://github.com/robhanlon22/rsAirwindows) supplies
  Rust crates. Update their revision together in [Cargo.toml](Cargo.toml)
  and inspect the [lockfile](Cargo.lock).
- [rsAirwindowsPlus](https://github.com/robhanlon22/rsAirwindowsPlus)
  supplies optional effects. Pin its own revision separately. Choose a
  revision that uses the same rsAirwindows commit as Consolidated so
  the DSP and manual types match across both catalogs.
- [airwin2rack](https://github.com/baconpaul/airwin2rack) supplies the
  C++ reference. The registry, callback, and Rack checks read `BASE`
  from [registry.py](validation/registry.py). Keep that commit reachable
  in Git history. A PR that brings in new upstream ancestry needs a
  regular merge commit.

The build needs no sibling checkout, submodules, or JUCE.

## Documentation and shared crates

Edit the Consolidated [setup](docs/manual/start.md),
[developer](docs/manual/developers.md), and [Rack](docs/manual/rack.md)
guides alongside the code. The [site guide](site/README.md) covers
screenshots, preset checks, and the Rust API. The shared manual in
[rsAirwindowsDocs](https://github.com/robhanlon22/rsAirwindowsDocs)
uses these files from a numbered source release. You can build, test,
and release Consolidated without building the site.

For a dependency change, regenerate notices with `cargo-about` (checked
with 0.9.3). Run this from the root after a build has created `target/`.

```sh
cargo about generate --locked --workspace --all-features -c xtask/notices/about.toml -o target/DEPENDENCIES.txt xtask/notices/licenses.hbs
```

Review [the target list](xtask/notices/about.toml) and the difference
from [DEPENDENCIES.txt](DEPENDENCIES.txt). Strip trailing spaces and
leave one final newline when updating the tracked file. Keep the
[adapted code notices](THIRD_PARTY.md) with the generated list.

## Numbered builds

Each release counts the first-parent commits on this repository’s
`main` branch. Run `cargo xtask release` in a full clone to rehearse
the source archive and read the notes. It uses the committed tree.
Uncommitted changes stay out. Reserve `cargo xtask release --stamp`
for a disposable checkout. It edits `Cargo.toml`, `Cargo.lock`, and
the heading of `INSTALL.txt` in place.

| Where to look | Build number `N` |
| --- | --- |
| [Source release](https://github.com/robhanlon22/rsAirwindowsConsolidated/releases) | Tag `vN` with `rsAirwindowsConsolidated-N.tar.gz` |
| App, desktop plug-ins, and local archive names | `N` |
| Workspace packages and macOS short version | `N.0.0` |
| Audio Component version | `N` in the upper 16 bits |
| Rack 2 manifest and archive | `2.N.0` |

For a local ZIP, run `cargo xtask archive` after packaging and verifying
the complete optimized desktop set. Use `cargo xtask archive --i686`
for the x86 build. Each command prints the local archive path.

## Submit a pull request

Target `main`. Include the affected formats, test commands, and platforms
you could not check. For a bug, give the host version, operating system,
architecture, effect, settings, sample rate, buffer size, and steps to
reproduce it. A short input and expected output help isolate audio
differences.

Merging and publishing require [CodeQL](.github/workflows/codeql.yml)
and `verify`. The [Rust workflow](.github/workflows/rust.yml) checks
workflow pins, lint, release rehearsal, guides, Rustdoc and the workspace
tests. It loads the plug-ins on Linux and Windows at both widths and
checks Rack on 64-bit Linux. Pull requests limited to
[project and guide Markdown](https://github.com/robhanlon22/rsAirwindows/blob/main/.github/workflows/changes.yml)
keep the checks and documentation jobs and skip native builds and workspace
tests. CodeQL also runs weekly.

The [macOS workflow](.github/workflows/macos.yml) reports desktop and
Rack results independently. A missing Mac runner leaves coverage
unconfirmed without blocking a source release. A manual Rust run requires
all three platforms and retains the tested distribution archives.

Every push to `main` runs the complete verification matrix. After the
required checks pass, `cargo xtask release --publish` publishes the
immutable source archive. Pages deploys the Rust API with the same build
number and skips builds superseded by a newer release.

The [guide check](https://github.com/robhanlon22/rsAirwindowsDocs#check-one-product)
uses the shared manual parser. The change filter and Rack SDK setup come
from rsAirwindows. Update the workflow references and their locks together
when those checks change. The Rust dependencies use separate pins.

For workflow changes, install the [lock extension](https://github.com/github/gh-actions-lock)
with `gh extension install github/gh-actions-lock`. Run `gh actions-lock`
and `gh actions-lock --verify`. Review and commit the updated
[lockfile](.github/workflows/actions.lock) with the workflow.
[Dependabot](.github/dependabot.yml) checks Cargo and GitHub Actions weekly.

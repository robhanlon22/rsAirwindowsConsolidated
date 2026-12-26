# Contributing to rsAirwindowsConsolidated

Use a full clone so the [original airwin2rack revision](https://github.com/baconpaul/airwin2rack/tree/3117e4ac6f89dea46070b18054a5388c2239dc4f)
is available from Git. Start with the [platform requirements](README.md#build).
The comparison tools use Python 3.11 or later. On
macOS and Linux the reference test also needs a C++17 compiler.

## Check a change

```sh
cargo xtask check
cargo xtask test
cargo xtask package
cargo xtask verify --gui
```

The first command checks formatting and Clippy. Add `--format` to apply
formatting. The tests compare the registry, native AU presets and original
callback with the Rust implementation. A shallow checkout can run
`cargo test --locked --workspace --all-features` for the Rust tests.

The host loads release builds directly from `dist/`. Use `--debug` with
both `package` and `verify` for a development build in `dist/debug/`.
Omit `--gui` for a headless run. On Linux install `lilv-utils` and add
`--lv2-info` to check discovery and all 568 presets. For
[32-bit x86 hosts](README.md#32-bit-windows-and-linux-hosts), add
`--i686` to `package`, `verify` and `archive`. The validation host runs
with the same architecture as the plug-ins.
See [the comparison guide](validation/README.md) and [Rack checks](rack/README.md#build)
for the other targets. Run `cargo xtask archive` to archive the
verified app, plug-ins, installation guide and notices.

Keep allocation, file access, locks and destruction of processors off
the audio thread. The workspace denies unsafe code by default. Scope
exceptions to the smallest native boundary with
`#[expect(unsafe_code, reason = "…")]`. Describe ownership, lifetime and
thread guarantees at every unsafe block and implementation.

For local hooks, install [pre-commit](https://pre-commit.com/) and run
`pre-commit install --install-hooks --allow-missing-config`. Use
`pre-commit run --all-files` to check the tree.

## Sync with Airwindows

1. Compare the new airwin2rack registry and callback with the versions in
   [PORTING.md](PORTING.md). Keep the reference commit reachable in Git.
   Update `BASE` in [registry.py](validation/registry.py) when adopting
   a new reference. The registry test extracts the menu from that commit
   and checks it against the offline directory in rsAirwindows.
2. Update all rsAirwindows revisions in [Cargo.toml](Cargo.toml) together.
   Use one reviewed commit for the processors, catalog, editor, GPUI,
   native adapters and build tools. Review [Cargo.lock](Cargo.lock),
   [credits](THIRD_PARTY.md) and [porting notes](PORTING.md).
3. Check the [manual and examples](site/README.md) for each changed
   effect, control or comparison. Generate AU examples with
   `cargo run --locked -p rs-consolidated --example au_starts`.
4. Add a regression test for each behavior change. Review the
   [validation record](VALIDATION.md) and update the [changelog](CHANGELOG.md).

Shared processors, consoles and the [offline manual](https://github.com/robhanlon22/rsAirwindows/tree/main/manual)
live in [rsAirwindows](https://github.com/robhanlon22/rsAirwindows).
Builds use Cargo’s pinned sources and require no sibling checkout.

## Check a numbered release

Consolidated uses the first-parent commit count on its own `main` branch.
A clone reports version 0. From a full clone, run `cargo xtask release`
to rehearse the source archive and read its release notes. It packages
the committed tree in a temporary directory. Uncommitted files stay out
of the archive. Reserve `cargo xtask release --stamp` for a disposable
native build because it changes the working tree.

The release workflow publishes tag `vN` and the immutable source archive
`rsAirwindowsConsolidated-N.tar.gz`. Cargo and macOS short versions use
`N.0.0`. The app, DAW plug-ins and desktop archives use `N`. Audio Units
encode the number in the upper 16 bits of the component version.
The Rack SDK [uses its own major version](rack/README.md#build).
For desktop ZIPs and Rack modules, run the Rust workflow manually.

## Submit a pull request

Target `main`. Include the affected formats, test commands and any
unverified platforms. The [Rust workflow](.github/workflows/rust.yml)
combines Linux lint, documentation, tests, Rack and the native and
i686 X11 runs in `verify-linux`. Both Windows builds and the macOS
desktop and Rack builds run alongside Linux. A manual distribution
build requires every platform.
On pushes to main, publishing the Rust API and the numbered release
requires both Linux and [CodeQL](.github/workflows/codeql.yml) to pass.
CodeQL also runs on pull requests and on a weekly schedule.

When changing Actions, install the [lock extension](https://github.com/github/gh-actions-lock)
with `gh extension install github/gh-actions-lock`. Run `gh actions-lock`
and `gh actions-lock --verify`. Review and commit the updated
[lockfile](.github/workflows/actions.lock) with the workflow.
Dependabot checks Cargo and GitHub Actions weekly.

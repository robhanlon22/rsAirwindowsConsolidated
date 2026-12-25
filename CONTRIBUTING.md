# Contributing to rsAirwindowsConsolidated

Use a full clone so the [original airwin2rack revision](https://github.com/baconpaul/airwin2rack/tree/3117e4ac6f89dea46070b18054a5388c2239dc4f)
is available from Git. Start with the [platform requirements](README.md#build).
The comparison tools and archive script use Python 3.11 or later. On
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

The host loads release builds directly from `dist/`. Omit `--gui` for a
headless run. On Linux use `xvfb-run -a -s "-screen 0 1280x800x24" cargo
xtask verify --gui` and `python3 -B validation/lv2.py` with `lilv-utils`.
See [the comparison guide](validation/README.md) and [Rack checks](rack/README.md#build)
for the other targets. Run `python3 -B xtask/archive.py` to archive the
verified app, plug-ins, installation guide and notices.

Keep allocation, file access, locks and destruction of processors off
the audio thread. The workspace denies unsafe code by default. Scope
exceptions to the smallest native boundary with
`#[expect(unsafe_code, reason = "…")]`. Describe ownership, lifetime and
thread guarantees at every unsafe block and implementation.

For local hooks, install [pre-commit](https://pre-commit.com/) and run
`pre-commit install --install-hooks --allow-missing-config`. Use
`pre-commit run --all-files` to check the tree. Preserve the original
Airwindopedia text when updating the catalog.

## Sync with Airwindows

1. Compare the new airwin2rack registry and callback with the versions in
   [PORTING.md](PORTING.md). Keep the reference commit reachable in Git.
   Update `BASE` in [registry.py](validation/registry.py), run
   `python3 -B validation/registry.py --write` and review the menu changes.
2. Update the rsAirwindows revision in [Cargo.toml](Cargo.toml) as a unit.
   The processor table, metadata, editor and meter types must agree. Review
   the resulting [lockfile](Cargo.lock) and update the source links in
   [credits](THIRD_PARTY.md) and [porting notes](PORTING.md).
3. Refresh the matching manual data, provenance and effect previews as
   described in [site/README.md](site/README.md). Check every new name,
   comparison and control. Update the AU starts with
   `cargo run --locked -p rs-consolidated --example au_starts` if needed.
4. Keep the bundle IDs, parameter positions, effect keys and saved values
   stable. Add a regression test for each behavior change, review the
   [validation record](VALIDATION.md) and update the [changelog](CHANGELOG.md).

Changes to a shared processor or console belong in
[rsAirwindows](https://github.com/robhanlon22/rsAirwindows). Pin a reviewed
commit so CI can reproduce the build without a sibling checkout.

## Build the manual

Use Node.js 26 and npm. The [manual](site/README.md) includes the Rust API,
directory, setup guide, Rack guide and changelog.

```sh
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --all-features --no-deps
cd site
npm ci --ignore-scripts
npm run build
npm run preview
```

Open `/rsAirwindowsConsolidated/` on the preview server. Check desktop and
phone widths, search, saved effects, keyboard navigation, both color
themes, commands and preset downloads.

## Submit a pull request

Target `main`. Include the affected formats, test commands and any
unverified platforms. The [Rust workflow](.github/workflows/rust.yml)
combines Linux lint, documentation, tests and a packaged X11 run in
`verify-linux`. [CodeQL](.github/workflows/codeql.yml) runs separately.
Windows, macOS and the SDK-dependent Rack builds run alongside Linux.
A manual build requires every platform build. On pushes to main the
Linux jobs gate the Pages deployment.

When changing Actions, install the [lock extension](https://github.com/github/gh-actions-lock)
with `gh extension install github/gh-actions-lock`. Run `gh actions-lock`
and `gh actions-lock --verify`. Review and commit the updated
[lockfile](.github/workflows/actions.lock) with the workflow.
Dependabot checks Cargo, Actions and the manual’s npm dependencies weekly.

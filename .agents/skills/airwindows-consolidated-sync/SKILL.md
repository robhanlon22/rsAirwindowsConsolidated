---
name: airwindows-consolidated-sync
description: Audit or sync rsAirwindowsConsolidated with robhanlon22/rsAirwindows, robhanlon22/rsAirwindowsPlus and baconpaul/airwin2rack. Use for suite or Plus dependency updates, optional effect compatibility, original Consolidated or Rack changes, registry comparisons and selected backports.
---

# Sync Airwindows Consolidated

Run from a full rsAirwindowsConsolidated clone. Follow the [BeautifulRust port workflow](https://github.com/morganlinton/BeautifulRust/blob/355776404b0a115df476401f86e3cbe2bc9cd15d/skills/rust-port/SKILL.md) for behavior changes. Characterize the original first, then compare the Rust code on the same inputs.

## Inventory all three sources

| Upstream | Baseline | What belongs here |
| --- | --- | --- |
| [rsAirwindows](https://github.com/robhanlon22/rsAirwindows) | The common `rev` in [Cargo.toml](../../../Cargo.toml), checked against [Cargo.lock](../../../Cargo.lock) | Use the suite’s processors, catalog, offline manual, Console desks, GPUI, host adapters, and build tools as Git dependencies. |
| [rsAirwindowsPlus](https://github.com/robhanlon22/rsAirwindowsPlus) | The independent `airwindows-plus` revision in the workspace and lockfile | Supply optional variants, experiments and their offline guides. Consolidated and Plus must use the exact same rsAirwindows commit. |
| [airwin2rack](https://github.com/baconpaul/airwin2rack) | `BASE` in [validation/registry.py](../../../validation/registry.py) | Port the original browser, callback, and Rack behavior. Retain the source commit in fork history for independent comparisons. |

For the latest changes, run the [inventory](scripts/upstream_delta.py) with Python 3.11 or later. It fetches the three public branch tips into the local Git object database without changing refs, `FETCH_HEAD`, the index, or working files. Record each source’s baseline and candidate separately. The helper reads the reviewed Plus manifest and lockfile as Git blobs and checks the resolved sources for direct and transitive dependencies.

```sh
python3 -B .agents/skills/airwindows-consolidated-sync/scripts/upstream_delta.py --fetch
```

For offline work, use local commit IDs. Each option accepts `TIP` (compare with the current pin) or `BASE TIP` (replay an explicit range). Omit any source to skip its inventory. A Plus-only review checks its candidate against Consolidated’s current suite pin. A joint review checks against the candidate suite. The registry comparison runs whenever the suite and airwin2rack are both selected.

```sh
inventory=.agents/skills/airwindows-consolidated-sync/scripts/upstream_delta.py
python3 -B "$inventory" --plus "$plus_tip"
python3 -B "$inventory" --suite "$suite_base" "$suite_tip" \
  --plus "$plus_base" "$plus_tip" --airwin2rack "$original_base" "$original_tip"
```

Inspect `git log --oneline "$base..$tip"` and `git diff --no-renames "$base" "$tip" -- <path>` for each affected source. Check additions, removals, moved files, generated processors, submodules, shared headers, licenses, and manuals. Review changes before running fetched code. Resolve missing objects, divergent ancestry, or inconsistent pins before advancing a baseline.

If a squash removed a review commit from the public branch, `--fetch` requests that SHA separately. For either Rust source the helper reports an identical Git tree on the candidate’s first-parent history and includes any subsequent changes in the inventory. Confirm the matching commit in the merged PR. Cargo treats distinct commit IDs as separate sources even when their trees match. If a pin is unavailable, recover the reviewed object or verify an explicit baseline from the PR before replaying its range. Keep the original C++ ancestry check strict.

- **Audit** — Report the selected ranges, affected code, discrepancies, and proposed tests. Stop before editing or merging.
- **Selected change** — Record the source SHAs and remaining work. Keep the full airwin2rack reference and history intact for a partial port. Each Rust revision selects all of that repository’s crates together.
- **Full sync** — Start a dedicated branch from current `origin/main`. Recheck all three pins and carry forward only the sources that changed. If all are current, check for outstanding port work before finishing.

## Reconcile the catalog

The [registry comparison](../../../engine/tests/registry.rs) checks the original rows from `src/ModuleAdd.h` against the suite’s `manual/registry.tsv`. Compare name, category, order, mono flag, and collections. The suite also ships effects outside that table. Check all catalog entries separately. Verify that the optional `plus` feature appends the rsAirwindowsPlus effects and restores old fork sessions. Its separate revision must depend on the same rsAirwindows commit as Consolidated.

A mismatch prints a diff and exits unsuccessfully. Check the extractor against the new C++ syntax first. For a real upstream change, coordinate any missing processors, registry rows, controls, or manual updates in rsAirwindows. Use the reviewed public suite commit and repeat the comparison before advancing the pair. Treat changes in `src/autogen_airwin/` as evidence for the suite’s processors. Avoid copying kernels here or generating expected data from the code under test.

## Bring changes into Consolidated

**airwin2rack.** For a full sync with new original ancestry, confirm `git merge-base --is-ancestor "$original_base" "$original_tip"`. Skip the merge if `git merge-base --is-ancestor "$original_tip" HEAD` already succeeds. Otherwise, on the clean sync branch, use `git merge --no-ff --no-commit -s ours "$original_tip"` and inspect the result. Commit the unchanged Rust tree with the captured original as the second parent. Verify `git rev-parse HEAD^2` before porting the changes. Keep JUCE projects, generated C++, binaries, and submodules out of the product tree.

- Map `src/AirwinRegistry.*` and `src-juce/AWConsolidatedEditor.*` to [browser and editor behavior](../../../editor/README.md). Check search, menu order, favorites, listening notes, and the Console desks.
- Compare both precision paths and the parameter definitions in `src-juce/AWConsolidatedProcessor.*` with the [engine](../../../engine/README.md). Check cubic trims, mono routing, bypass delay, automation slots, session bytes, and effect changes at callback boundaries. Keep allocation, locks, and processor destruction off the audio thread.
- Compare `src-rack/Module.cpp` with [Rack](../../../rack/src/lib.rs). Check block timing, control voltage, routing modes, and polyphony. Review the source markers in [original.py](../../../validation/original.py) and [rack_reference.py](../../../validation/rack_reference.py) before running them. Both use the same `BASE`. Advance it only once the full range is accounted for.

**rsAirwindows.** Pin every suite dependency, including GPUI and build tools, to the same reviewed public SHA. Keep its history separate from the fork. Refresh the lockfile with `cargo metadata --format-version 1 > /dev/null` and inspect the diff for unrelated changes. Verify the result with `cargo metadata --locked --format-version 1 > /dev/null`. Review [dependency notices](../../../CONTRIBUTING.md#documentation-and-shared-crates), product IDs, host parameter order, and latency. Consolidated exposes one instance that can select any catalog effect. Recheck catalog counts, the largest control bank, and the [session format](../../../PORTING.md#session-bytes) when controls change.

**rsAirwindowsPlus.** Inspect `processors/src/manual.rs`, `processors/src/lib.rs`, the changed processors and their controls. Check the [compiled catalog](../../../engine/src/catalog.rs), browser filters, offline guides, preset numbers and [saved fork sessions](../../../engine/tests/recall.rs). Compare the app’s `--list` output in both builds. Plus must append its entries with distinct stable keys. Keep the standard build free of optional processors and preserve its order.

If a Plus candidate needs another suite SHA, review `--suite "$required_suite" --plus "$plus_tip"` together. If the intended suite is ahead of Plus, use [airwindows-plus-sync](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/.agents/skills/airwindows-plus-sync/SKILL.md) in rsAirwindowsPlus to prepare a matching revision. Review the resulting public Plus commit, then pin it alongside the suite in Consolidated and refresh the lockfile. A Plus-only update leaves the suite revision fixed.

## Verify and finish

Rerun the helper with `--suite "$suite_tip" --plus "$plus_tip" --airwin2rack "$original_tip"` to compare the new pins with all three reviewed commits. Expect three empty ranges, a matching registry, and a matching suite SHA for Plus after a full sync. Update current references in [PORTING.md](../../../PORTING.md), [credits](../../../THIRD_PARTY.md), [validation](../../../VALIDATION.md), and related guides. Preserve historical results. Record observable changes in the [changelog](../../../CHANGELOG.md).

Update the [Consolidated guides](../../../docs/manual/), [screenshots and Audio Unit presets](../../../site/README.md) here. Preserve heading IDs, shared section markers, and the product query on effect links. [rsAirwindowsDocs](https://github.com/robhanlon22/rsAirwindowsDocs) publishes the shared manual from numbered source releases. The product build and release run independently.

Run `cargo xtask check` and `cargo xtask test`. The test command exercises the default engine, editor and app, the workspace with Plus, and the offline inventory tests on Linux and macOS. For native checks, pair `cargo xtask package` with `cargo xtask verify`, then pair `cargo xtask-plus package` with `cargo xtask-plus verify`. Both builds share output paths. Use the [comparison guide](../../../validation/README.md) for original renders, native hosts, 32-bit plug-ins, and Rack. Add a regression for each changed behavior. Report the tested revisions, remaining differences, and any checks you could not run.

When publishing is requested, include all reviewed ranges in one PR. If it introduces original ancestry, use a **regular merge commit** after review and green checks. A squash would drop the parent needed by a fresh clone. Fetch the merged branch and verify `git merge-base --is-ancestor "$original_tip" origin/main`. Use the normal squash flow for suite and Plus dependency updates. Leave release numbering to [the build workflow](../../../CONTRIBUTING.md#numbered-builds). Install only when requested.

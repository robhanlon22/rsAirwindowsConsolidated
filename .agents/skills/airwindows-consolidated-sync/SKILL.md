---
name: airwindows-consolidated-sync
description: Audit or sync rsAirwindowsConsolidated with both robhanlon22/rsAirwindows and baconpaul/airwin2rack. Use for suite dependency updates, original Consolidated or Rack changes, registry comparisons, and selected backports.
---

# Sync Airwindows Consolidated

Run from a full rsAirwindowsConsolidated clone. Follow the [BeautifulRust port workflow](https://github.com/morganlinton/BeautifulRust/blob/355776404b0a115df476401f86e3cbe2bc9cd15d/skills/rust-port/SKILL.md) for behavior changes. Characterize the original first, then compare the Rust code on the same inputs.

## Inventory both sources

| Upstream | Baseline | What belongs here |
| --- | --- | --- |
| [rsAirwindows](https://github.com/robhanlon22/rsAirwindows) | The common `rev` in [Cargo.toml](../../../Cargo.toml), checked against [Cargo.lock](../../../Cargo.lock) | Use the suite’s processors, catalog, offline manual, Console desks, GPUI, host adapters, and build tools as Git dependencies. |
| [airwin2rack](https://github.com/baconpaul/airwin2rack) | `BASE` in [validation/registry.py](../../../validation/registry.py) | Port the original browser, callback, and Rack behavior. Retain the source commit in fork history for independent comparisons. |

For the latest changes, run the [inventory](scripts/upstream_delta.py) with Python 3.11 or later. It fetches both public default branches into the local Git object database without changing refs, `FETCH_HEAD`, the index, or working files. Save the two pairs of SHAs. Each range compares commits from the same project.

```sh
python3 -B .agents/skills/airwindows-consolidated-sync/scripts/upstream_delta.py --fetch
```

For a requested range or an offline replay, set the variables below to local commit IDs. Each option accepts a candidate alone or a base followed by a candidate. Omit a source to inspect just the other one. With both candidates the helper also compares registries.

```sh
python3 -B .agents/skills/airwindows-consolidated-sync/scripts/upstream_delta.py \
  --suite "$suite_base" "$suite_tip" --airwin2rack "$original_base" "$original_tip"
```

Inspect `git log --oneline "$base..$tip"` and `git diff --no-renames "$base" "$tip" -- <path>` for each affected source. Check additions, removals, moved files, generated processors, submodules, shared headers, licenses, and manuals. Review changes before running fetched code. Resolve missing objects, divergent ancestry, or inconsistent pins before advancing a baseline.

- **Audit** — Report both ranges, affected code, discrepancies, and proposed tests. Stop before editing or merging.
- **Selected change** — Record the source SHAs and remaining work. Keep the full airwin2rack reference and history intact for a partial port. A suite revision selects all of its crates together.
- **Full sync** — Start a dedicated branch from current `origin/main`. Recheck both pins and carry forward only the sources that changed. If both are current, check for outstanding port work before finishing.

## Reconcile the catalog

The [registry comparison](../../../engine/tests/registry.rs) checks the original rows from `src/ModuleAdd.h` against the suite’s `manual/registry.tsv`. Compare name, category, order, mono flag, and collections. The suite also ships effects outside that table. Check all catalog entries separately. Verify that the optional `plus` feature appends the rsAirwindowsPlus effects and restores old fork sessions. Its separate revision must depend on the same rsAirwindows commit as Consolidated.

A mismatch prints a diff and exits unsuccessfully. Check the extractor against the new C++ syntax first. For a real upstream change, coordinate any missing processors, registry rows, controls, or manual updates in rsAirwindows. Use the reviewed public suite commit and repeat the comparison before advancing the pair. Treat changes in `src/autogen_airwin/` as evidence for the suite’s processors. Avoid copying kernels here or generating expected data from the code under test.

## Bring changes into Consolidated

**airwin2rack.** For a full sync with new original ancestry, confirm `git merge-base --is-ancestor "$original_base" "$original_tip"`. Skip the merge if `git merge-base --is-ancestor "$original_tip" HEAD` already succeeds. Otherwise, on the clean sync branch, use `git merge --no-ff --no-commit -s ours "$original_tip"` and inspect the result. Commit the unchanged Rust tree with the captured original as the second parent. Verify `git rev-parse HEAD^2` before porting the changes. Keep JUCE projects, generated C++, binaries, and submodules out of the product tree.

- Map `src/AirwinRegistry.*` and `src-juce/AWConsolidatedEditor.*` to [browser and editor behavior](../../../editor/README.md). Check search, menu order, favorites, listening notes, and the Console desks.
- Compare both precision paths and the parameter definitions in `src-juce/AWConsolidatedProcessor.*` with the [engine](../../../engine/README.md). Check cubic trims, mono routing, bypass delay, automation slots, session bytes, and effect changes at callback boundaries. Keep allocation, locks, and processor destruction off the audio thread.
- Compare `src-rack/Module.cpp` with [Rack](../../../rack/src/lib.rs). Check block timing, control voltage, routing modes, and polyphony. Review the source markers in [original.py](../../../validation/original.py) and [rack_reference.py](../../../validation/rack_reference.py) before running them. Both use the same `BASE`. Advance it only once the full range is accounted for.

**rsAirwindows.** Pin every suite dependency, including GPUI and build tools, to the same reviewed public SHA. Keep its history separate from the fork. Refresh the lockfile with `cargo metadata --format-version 1 > /dev/null` and inspect the diff for unrelated changes. Verify the result with `cargo metadata --locked --format-version 1 > /dev/null`. Review [dependency notices](../../../CONTRIBUTING.md#documentation-and-shared-crates), product IDs, host parameter order, and latency. Consolidated exposes one instance that can select any catalog effect. Recheck catalog counts, the largest control bank, and the [session format](../../../PORTING.md#session-bytes) when controls change.

## Verify and finish

Rerun the helper with `--suite "$suite_tip" --airwin2rack "$original_tip"` to compare the new pins with the reviewed pair. Expect two empty ranges and a matching registry after a full sync. Update current references in [PORTING.md](../../../PORTING.md), [credits](../../../THIRD_PARTY.md), [validation](../../../VALIDATION.md), and related guides. Preserve historical results. Record observable changes in the [changelog](../../../CHANGELOG.md).

Update the [Consolidated guides](../../../docs/manual/), [screenshots and Audio Unit presets](../../../site/README.md) here. Preserve heading IDs, shared section markers, and the product query on effect links. [rsAirwindowsDocs](https://github.com/robhanlon22/rsAirwindowsDocs) publishes the shared manual from numbered source releases. The product build and release run independently.

Run `cargo xtask check` and `cargo xtask test`. Use the [comparison guide](../../../validation/README.md) for original renders, native hosts, 32-bit plug-ins, and Rack. Add a regression for each changed behavior. Report the tested revisions, remaining differences, and any checks you could not run.

When publishing is requested, include both ranges in one PR. If it introduces original ancestry, use a **regular merge commit** after review and green checks. A squash would drop the parent needed by a fresh clone. Fetch the merged branch and verify `git merge-base --is-ancestor "$original_tip" origin/main`. A suite-only pin update can use the normal squash flow. Leave release numbering to [the build workflow](../../../CONTRIBUTING.md#numbered-builds). Install only when requested.

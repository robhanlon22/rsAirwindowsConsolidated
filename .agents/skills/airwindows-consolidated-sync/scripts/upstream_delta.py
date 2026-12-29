"""Compare Consolidated's two upstreams without checking out or executing their code."""

import argparse
import difflib
import re
import subprocess
import sys
import tomllib
from pathlib import Path, PurePosixPath

# Use the port's independent C++ registry reader, never the fetched implementation.
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "validation"))
from registry import BASE, registry

SUITE = "https://github.com/robhanlon22/rsAirwindows"
PLUS = "https://github.com/robhanlon22/rsAirwindowsPlus"
ORIGINAL = "https://github.com/baconpaul/airwin2rack"


def git(*args):
    return subprocess.check_output(["git", *args]).decode("utf-8", "surrogateescape")


def commit(ref):
    return git("rev-parse", "--verify", "--end-of-options", f"{ref}^{{commit}}").strip()


def fetch(url):
    # Resolve the advertised tip first. Neither fetch needs a remote or FETCH_HEAD.
    tip, ref = git("ls-remote", "--exit-code", url + ".git", "HEAD").split()
    if ref != "HEAD" or not re.fullmatch("[0-9a-f]{40}", tip):
        raise ValueError(f"Unexpected HEAD for {url}")
    git("fetch", "--no-tags", "--no-recurse-submodules", "--no-write-fetch-head", url + ".git", tip)
    return commit(tip)


def suite_pin():
    deps = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["dependencies"]
    direct = {name: dep for name, dep in deps.items() if name.startswith("airwindows-")}
    # Plus and its detector crate share one satellite revision. The shared
    # DSP and manual must still come from the suite's single pinned source.
    satellite = direct.pop("airwindows-plus", None)
    plus_source = None
    if satellite is not None:
        if not isinstance(satellite, dict) or satellite.get("git") != PLUS:
            raise ValueError("Expected rsAirwindowsPlus in Cargo.toml")
        plus_rev = satellite.get("rev")
        if not isinstance(plus_rev, str) or not re.fullmatch("[0-9a-f]{40}", plus_rev):
            raise ValueError("Pin rsAirwindowsPlus to a full commit in Cargo.toml")
        plus_source = f"git+{PLUS}?rev={plus_rev}#{plus_rev}"
    revisions = {dep.get("rev") for dep in direct.values() if isinstance(dep, dict)}
    if len(revisions) != 1 or any(
        not isinstance(dep, dict) or dep.get("git") != SUITE for dep in direct.values()
    ):
        raise ValueError("Expected one rsAirwindows source and revision in Cargo.toml")
    (rev,) = revisions
    if not isinstance(rev, str) or not re.fullmatch("[0-9a-f]{40}", rev):
        raise ValueError("Pin rsAirwindows to a full commit in Cargo.toml")
    packages = tomllib.loads(Path("Cargo.lock").read_text())["package"]
    locked = [p for p in packages if p["name"].startswith("airwindows-")]
    expected = f"git+{SUITE}?rev={rev}#{rev}"
    required = set(direct)
    if satellite is not None:
        required.add("airwindows-plus")
    plus_crates = {"airwindows-plus", "airwindows-texture"}
    if not required <= {p["name"] for p in locked} or any(
        not p.get("source")
        or p["source"] != (plus_source if p["name"] in plus_crates else expected)
        for p in locked
    ):
        raise ValueError("Cargo.lock disagrees with the source pins in Cargo.toml")
    return rev


def review(source, path):
    item = PurePosixPath(path)
    root = item.parts[0]
    if item.name == "CMakeLists.txt" or root in {".github", "cmake", "scripts"}:
        return "build inputs, packaging and CI"
    if source == SUITE:
        if root in {"plugins", "processors", "catalog", "dsp"}:
            return "engine, automation, latency and factory renders"
        if root in {"editor", "gpui"}:
            return "editor, Console desks and embedded windows"
        if root in {"manual", "site", "Airwindopedia.txt", "what.txt"} or path.startswith(
            "docs/manual/"
        ):
            return "offline catalog, listening notes, presets and suite guide"
        if root in {"au", "auv3", "clap", "vst3", "lv2", "rack"}:
            return f"{root} adapter and native host checks"
        if root in {"build", "packaging", "host-kit", "xtask", "validation"}:
            return "xtask, bundles, releases and validation hosts"
    else:
        if path == "src/ModuleAdd.h" or path.startswith("src/AirwinRegistry"):
            return "registry, collections and effect browser"
        if path.startswith("src/autogen_airwin/"):
            return "suite processor and original C++ fixtures"
        if root == "src-juce" and "Editor" in item.name:
            return "editor, preferences and app"
        if root in {"src", "src-juce"}:
            return "engine, slots, state and validation/original.py"
        if root == "src-rack" or root == "plugin.json":
            return "rack and validation/rack_reference.py"
        if root in {"res", "doc"}:
            return "editor, Rack, suite guide and credits"
    if item.suffix.lower() in {".md", ".txt"} or item.name.startswith("LICENSE"):
        return "documentation and notices"
    return "inspect dependencies, packaging, tooling and other metadata"


def inventory(source, before, after):
    print(f"{source}: {before} -> {after}")
    status = subprocess.run(["git", "merge-base", "--is-ancestor", before, after], check=False)
    if status.returncode == 1:
        raise ValueError(f"{source}: candidate does not descend from the baseline")
    status.check_returncode()
    raw = git(
        "diff",
        "--no-renames",
        "--no-ext-diff",
        "--no-textconv",
        "--ignore-submodules=none",
        "--name-status",
        "-z",
        before,
        after,
        "--",
    )
    fields = raw.removesuffix("\0").split("\0") if raw else []
    print("Change\tUpstream path\tReview in Consolidated")
    for action, path in zip(fields[::2], fields[1::2], strict=True):
        print(action, repr(path), review(source, path), sep="\t")
    count = len(fields) // 2
    print(f"{count} changed path{'s' if count != 1 else ''}")
    marker = "manual/registry.tsv" if source == SUITE else "src/ModuleAdd.h"
    if not git("ls-tree", "--name-only", after, "--", marker):
        raise ValueError(f"Missing {marker} in {after}. Check the {source} candidate.")


def compare_registry(suite, original):
    expected = registry(git("cat-file", "blob", f"{original}:src/ModuleAdd.h")).splitlines()
    actual = git("cat-file", "blob", f"{suite}:manual/registry.tsv").splitlines()
    if expected != actual:
        for line in difflib.unified_diff(
            expected,
            actual,
            "airwin2rack/src/ModuleAdd.h",
            "rsAirwindows/manual/registry.tsv",
            n=1,
            lineterm="",
        ):
            print(line)
        raise ValueError("The two candidate registries differ")
    rows = len(expected) - 1
    print(f"Registries agree on {rows} original {'entry' if rows == 1 else 'entries'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", action="store_true", help="fetch both public default branches")
    for option in ("--suite", "--airwin2rack"):
        parser.add_argument(option, nargs="+", metavar="REV", help="local [BASE] CANDIDATE")
    args = parser.parse_args()
    local = bool(args.suite or args.airwin2rack)
    if args.fetch == local:
        parser.error("use --fetch or give local revisions for one or both sources")
    tips = {}
    for source, refs in ((SUITE, args.suite), (ORIGINAL, args.airwin2rack)):
        if not args.fetch and not refs:
            continue
        if refs and len(refs) > 2:
            parser.error(f"{source}: expected [BASE] CANDIDATE")
        if refs and len(refs) == 2:
            base = refs[0]
        else:
            base = suite_pin() if source == SUITE else BASE
        tips[source] = fetch(source) if args.fetch else commit(refs[-1])
        inventory(source, commit(base), tips[source])
    if len(tips) == 2:
        compare_registry(tips[SUITE], tips[ORIGINAL])


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
    except (KeyError, OSError, ValueError) as error:
        sys.exit(str(error))

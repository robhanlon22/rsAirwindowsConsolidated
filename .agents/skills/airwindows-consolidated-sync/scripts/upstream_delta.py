"""Compare the suite, Plus and airwin2rack without checking out or executing their code."""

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
OPTIONS = {SUITE: "--suite", PLUS: "--plus", ORIGINAL: "--airwin2rack"}
MARKERS = {
    SUITE: "manual/registry.tsv",
    PLUS: "processors/src/manual.rs",
    ORIGINAL: "src/ModuleAdd.h",
}
# These are local workspace packages when reading Plus's own Cargo.lock.
PLUS_PACKAGES = {
    "airwindows-plus": "processors",
    "airwindows-plus-lv2": "lv2",
    "airwindows-texture": "texture",
}


def git(*args):
    return subprocess.check_output(["git", *args]).decode("utf-8", "surrogateescape")


def commit(ref):
    return git("rev-parse", "--verify", "--end-of-options", f"{ref}^{{commit}}").strip()


def fetch(url, pin):
    # Fetch by SHA so a moving default branch cannot change the selected range.
    remote = url + ".git"
    tip, ref = git("ls-remote", "--exit-code", remote, "HEAD").split()
    if ref != "HEAD" or not re.fullmatch("[0-9a-f]{40}", tip):
        raise ValueError(f"Unexpected HEAD for {url}")
    args = ("fetch", "--no-tags", "--no-recurse-submodules", "--no-write-fetch-head", remote)
    git(*args, tip)
    # A review SHA can fall outside the public history after a squash.
    if subprocess.run(
        ["git", "rev-parse", "--quiet", "--verify", "--end-of-options", f"{pin}^{{commit}}"],
        stdout=subprocess.DEVNULL,
        check=False,
    ).returncode:
        try:
            git(*args, pin)
        except subprocess.CalledProcessError as error:
            raise ValueError(
                f"{url} pinned commit {pin} unavailable. Recover the review commit or "
                f"replay {OPTIONS[url]} BASE {tip} with a verified base."
            ) from error
    return commit(tip)


def pins(manifest, lock, *, in_plus=False):
    """Validate direct declarations and all resolved copies, including aliases."""
    deps = tomllib.loads(manifest)["workspace"]["dependencies"]
    revisions = {}
    required = set()
    for alias, spec in deps.items():
        if not isinstance(spec, dict):
            spec = {}
        name = spec.get("package", alias)
        if not (
            name.startswith("airwindows-")
            or alias.startswith("airwindows-")
            or spec.get("git") in (SUITE, PLUS)
        ):
            continue
        required.add(name)
        if in_plus and name in PLUS_PACKAGES:
            if "git" in spec or spec.get("path") != PLUS_PACKAGES[name]:
                raise ValueError(f"Cargo.toml must use the local {name} crate")
            continue
        repo = PLUS if name in PLUS_PACKAGES else SUITE
        rev = spec.get("rev")
        if (
            spec.get("git") != repo
            or not isinstance(rev, str)
            or not re.fullmatch("[a-f0-9]{40}", rev)
        ):
            raise ValueError(f"Cargo.toml must pin {name} to a full commit of {repo}")
        if revisions.setdefault(repo, rev) != rev:
            raise ValueError(f"Cargo.toml pins {name} to {rev}, expected {revisions[repo]}")
    if SUITE not in revisions:
        raise ValueError("Cargo.toml has no rsAirwindows dependencies")
    if not in_plus and PLUS in revisions and "airwindows-plus" not in required:
        raise ValueError("Cargo.toml is missing the airwindows-plus dependency")

    expected = {url: f"git+{url}?rev={rev}#{rev}" for url, rev in revisions.items()}
    packages = tomllib.loads(lock)["package"]
    for pkg in packages:
        # A stale lock can retain a dependency edge after the package disappears.
        required.update(
            dep.split()[0] for dep in pkg.get("dependencies", []) if dep.startswith("airwindows-")
        )
        name, source = pkg["name"], pkg.get("source")
        if in_plus and name in PLUS_PACKAGES:
            if source is not None:
                raise ValueError(f"Cargo.lock must use the local {name} crate")
        elif name.startswith("airwindows-") or (source or "").startswith(
            (f"git+{SUITE}?", f"git+{PLUS}?")
        ):
            repo = PLUS if name in PLUS_PACKAGES else SUITE
            if repo not in expected or source != expected[repo]:
                raise ValueError(f"Cargo.lock disagrees with the Cargo.toml pin for {name}")
    missing = required - {pkg["name"] for pkg in packages}
    if missing:
        raise ValueError(f"Cargo.lock is missing {', '.join(sorted(missing))}")
    return revisions


def compare_plus(tips, local):
    plus = tips[PLUS]
    try:
        manifest = git("cat-file", "blob", f"{plus}:Cargo.toml")
        lock = git("cat-file", "blob", f"{plus}:Cargo.lock")
        required = pins(manifest, lock, in_plus=True)[SUITE]
    except (KeyError, ValueError, subprocess.CalledProcessError) as error:
        raise ValueError(f"Invalid rsAirwindowsPlus pins at {plus}: {error}") from error
    suite = tips.get(SUITE, local[SUITE])
    selected = "reviewed suite" if SUITE in tips else "local suite pin"
    print(f"rsAirwindowsPlus {plus} requires rsAirwindows {required}")
    if suite != required:
        if SUITE in tips:
            action = (
                f"Use airwindows-plus-sync to update Plus to {suite}, then review "
                "the resulting Plus revision alongside Consolidated."
            )
        else:
            action = f"Review both ranges with --suite {required} --plus {plus}."
        raise ValueError(f"Plus needs suite {required}, but the {selected} is {suite}. {action}")
    print(f"Plus matches the {selected} {suite}.")
    if suite != local[SUITE]:
        print(f"Update both pins together. Consolidated currently uses suite {local[SUITE]}.")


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
    elif source == PLUS:
        if path == "processors/src/manual.rs":
            return "Plus guides, categories, search and jog order"
        if root in {"Cargo.toml", "Cargo.lock"}:
            return "shared suite revision and optional dependency notices"
        if root in {"plugins", "processors", "native", "texture"}:
            return "Plus availability, stable IDs, saved sessions, latency and renders"
        if root in {"lv2", "xtask", "validation"}:
            return "Plus packaging, presets and host comparisons"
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


def squash_handoff(before, after):
    # The public branch can move again between a squash and this inventory.
    # Only an exact snapshot along its first-parent history can bridge the gap.
    tree = git("rev-parse", f"{before}^{{tree}}").strip()
    history = git("log", "--first-parent", "--format=%H %T", f"{before}..{after}", "--")
    for row in history.splitlines():
        revision, candidate = row.split()
        if candidate == tree:
            print(
                f"Different history, identical Git tree {tree} at {revision}. Check for a squash merge."
            )
            return True
    return False


def inventory(source, before, after):
    print(f"{source}: {before} -> {after}")
    status = subprocess.run(["git", "merge-base", "--is-ancestor", before, after], check=False)
    if status.returncode == 1:
        if source == ORIGINAL or not squash_handoff(before, after):
            raise ValueError(f"{source}: candidate does not descend from the baseline")
    else:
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
    marker = MARKERS[source]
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
        return False
    rows = len(expected) - 1
    print(f"Registries agree on {rows} original {'entry' if rows == 1 else 'entries'}")
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--fetch", action="store_true", help="fetch all three public default branches"
    )
    for option in OPTIONS.values():
        parser.add_argument(option, nargs="+", metavar="REV", help="local [BASE] CANDIDATE")
    args = parser.parse_args()
    requested = {SUITE: args.suite, PLUS: args.plus, ORIGINAL: args.airwin2rack}
    if args.fetch == any(requested.values()):
        parser.error("use --fetch or give local revisions for one or more sources")
    for source, refs in requested.items():
        if refs and len(refs) > 2:
            parser.error(f"{OPTIONS[source]} expects [BASE] CANDIDATE")

    local = {ORIGINAL: BASE}
    if args.fetch or args.suite or args.plus:
        local.update(
            pins(
                Path("Cargo.toml").read_text(encoding="utf-8"),
                Path("Cargo.lock").read_text(encoding="utf-8"),
            )
        )
    if (args.fetch or args.plus) and PLUS not in local:
        raise ValueError("Cargo.toml is missing the airwindows-plus dependency")
    tips = {}
    for source, refs in requested.items():
        if not args.fetch and not refs:
            continue
        base = refs[0] if refs and len(refs) == 2 else local[source]
        tips[source] = fetch(source, base) if args.fetch else commit(refs[-1])
        inventory(source, commit(base), tips[source])

    registry_ok = True
    if SUITE in tips and ORIGINAL in tips:
        registry_ok = compare_registry(tips[SUITE], tips[ORIGINAL])
    if PLUS in tips:
        compare_plus(tips, local)
    elif SUITE in tips and tips[SUITE] != local[SUITE]:
        print(f"Before updating the suite, review --plus with a revision pinned to {tips[SUITE]}.")
    if not registry_ok:
        raise ValueError("The two candidate registries differ")


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
    except (KeyError, OSError, ValueError) as error:
        sys.exit(str(error))

"""Extract the original menu order and collections without running a plug-in."""

import argparse
import re
import subprocess
from pathlib import Path

BASE = "3117e4ac6f89dea46070b18054a5388c2239dc4f"
ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "catalog" / "registry.tsv"


def registry(source):
    rows = ["name\tcategory\torder\tmono\tcollections"]
    for line in source.splitlines():
        if "registerAirwindow(" not in line:
            continue
        match = re.search(
            r'registerAirwindow\(\{"([^"]+)", "([^"]*)", (-?\d+), (true|false), .*?, -1, \{(.*)\}\}\);$',
            line,
        )
        if not match:
            raise ValueError(line)
        name, category, order, mono, tags = match.groups()
        collections = re.findall(r'"([^"]+)"', tags)
        rows.append("\t".join([name, category, order, mono, ",".join(collections) or "-"]))
    if len(rows) == 1:
        raise ValueError("No registry entries")
    return "\n".join(rows) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    data = registry(
        subprocess.check_output(["git", "show", BASE + ":src/ModuleAdd.h"], cwd=ROOT, text=True)
    )
    if args.write:
        OUTPUT.write_text(data)
    elif data != OUTPUT.read_text():
        raise SystemExit("catalog/registry.tsv differs from the pinned airwin2rack registry")
    print(f"{len(data.splitlines()) - 1} entries from {BASE}")

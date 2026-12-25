"""Check the built Turtle data with Lilv, separately from the native host."""

import os
import re
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

BUNDLE = "rsAirwindowsConsolidated.lv2"
URI = "https://github.com/robhanlon22/rsAirwindowsConsolidated#lv2"
ROOT = Path(__file__).resolve().parents[1]


def main():
    with TemporaryDirectory(prefix="rsawc-lv2-") as root:
        (Path(root) / BUNDLE).symlink_to(ROOT / "dist" / BUNDLE, target_is_directory=True)
        env = {**os.environ, "LV2_PATH": root, "LC_ALL": "C"}
        info = subprocess.check_output(["lv2info", URI], env=env, text=True)
    product, release = subprocess.check_output(
        [ROOT / "dist" / "rsAirwindowsConsolidated", "--version"], text=True
    ).split()
    if product != "rsAirwindowsConsolidated" or not release.isdecimal():
        raise ValueError("Unexpected standalone release")
    metadata = (ROOT / "dist" / BUNDLE / "plugin.ttl").read_text()
    if f'doap:release [ doap:revision "{release}" ]' not in metadata:
        raise ValueError("LV2 and standalone releases differ")
    ports = [int(p) for p in re.findall(r"^\s*Port (\d+):", info, re.MULTILINE)]
    if ports != list(range(46)) or "port 45" not in info:
        raise ValueError("Incorrect LV2 port order or latency port")
    if "state#interface" not in info or "ui#X11UI" not in info:
        raise ValueError("Missing LV2 session or X11 UI")
    presets = info.split("Presets:", 1)[1].split("Port 0:", 1)[0]
    names = sorted(n.strip() for n in presets.splitlines() if n.strip())
    expected = sorted(
        line.split("\t")[0]
        for line in subprocess.check_output(
            [ROOT / "dist" / "rsAirwindowsConsolidated", "--list"], text=True
        ).splitlines()
    )
    if names != expected:
        raise ValueError(
            f"Lilv reported {len(names)} presets, expected {len(expected)} catalog entries"
        )
    print(f"Lilv found {len(ports)} ports, state, X11 UI and {len(names)} factory presets.")


if __name__ == "__main__":
    main()

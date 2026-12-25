"""Compile only the upstream code used for the differential render checks."""

import os
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from registry import BASE, ROOT

EFFECTS = ["BitShiftGain", "BitShiftPan", "LeftoMono", "RightoMono", "DCVoltage", "PurestGain"]


def original(path):
    return subprocess.check_output(["git", "show", f"{BASE}:{path}"], cwd=ROOT)


def processors(directory, names):
    # Keep the original translation units out of the production build.
    source = directory / "src"
    effects = source / "autogen_airwin"
    effects.mkdir(parents=True)
    files = ["airwin_consolidated_base.h", "airwin_consolidated_base.cpp"]
    for name in names:
        files.extend(f"autogen_airwin/{name}{ext}" for ext in (".h", ".cpp", "Proc.cpp"))
    for filename in files:
        (source / filename).write_bytes(original("src/" + filename))
    (directory / "effects.inc").write_text(
        "".join(f'#include "src/autogen_airwin/{name}.h"\n' for name in names)
    )
    return [source / name for name in files if name.endswith(".cpp")]


def prepare(directory):
    sources = processors(directory, EFFECTS)
    cpp = original("src-juce/AWConsolidatedProcessor.cpp").decode()
    header = original("src-juce/AWConsolidatedProcessor.h").decode()
    # Borrow the whole callback body, including the mono, bypass and gain branches.
    callback = cpp.index("AWConsolidatedAudioProcessor::processBlockT(")
    start = cpp.index("{", callback)
    end = cpp.index("\n}", start) + 2
    (directory / "callback.inc").write_text(cpp[start:end] + "\n")
    params = header.index("struct CubicDBParam")
    start = header.index("static constexpr", params)
    end = header.index("CubicDBParam(", start)
    methods = header.index("template <typename T> T getAmplitude()", end)
    tail = header.index("\n    };", methods)
    (directory / "gain.inc").write_text(header[start:end] + header[methods:tail] + "\n")
    return sources


def main():
    with TemporaryDirectory(prefix="rsawc-") as tmp:
        directory = Path(tmp)
        files = prepare(directory)
        exe = directory / "original"
        subprocess.run(
            [
                os.getenv("CXX", "c++"),
                "-std=c++17",
                "-O2",
                "-ffp-contract=off",
                "-Wno-multichar",
                "-Wno-unused-value",
                "-I",
                directory,
                ROOT / "validation" / "original.cpp",
                *files,
                "-o",
                exe,
            ],
            check=True,
        )
        data = directory / "renders.txt"
        with data.open("wb") as out:
            subprocess.run([exe], stdout=out, check=True)
        subprocess.run(
            [
                os.getenv("CARGO", "cargo"),
                "run",
                "--locked",
                "-p",
                "rs-consolidated",
                "--example",
                "original",
                "--",
                data,
            ],
            cwd=ROOT,
            check=True,
        )


if __name__ == "__main__":
    main()

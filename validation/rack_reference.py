"""Compare the staged module with the original Rack audio callbacks."""

import os
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from original import ROOT, original, processors


def prepare(directory):
    processors(directory, ["DCVoltage", "BitShiftPan"])
    cpp = original("src-rack/Module.cpp").decode()
    ids = cpp.index("    enum ParamIds")
    flags = cpp.index("    std::atomic<PolyphonyMode>", ids)
    buffers = cpp.index("    static constexpr int maxBlockSize", flags)
    process = cpp.index("    void process(const ProcessArgs", buffers)
    dispatch = cpp.index("        switch (polyphonyMode)", process)
    end = cpp.index("\n};", dispatch)
    (directory / "rack.inc").write_text(
        cpp[ids:flags]
        + cpp[buffers:process]
        + "    void render(const ProcessArgs &args)\n    {\n"
        + cpp[dispatch:end]
        + "\n"
    )


if __name__ == "__main__":
    with TemporaryDirectory(prefix="rsawc-rack-") as tmp:
        prepare(Path(tmp))
        subprocess.run(
            [os.getenv("CARGO", "cargo"), "xtask", "verify", "rack"],
            cwd=ROOT,
            env={**os.environ, "RACK_REFERENCE": tmp},
            check=True,
        )

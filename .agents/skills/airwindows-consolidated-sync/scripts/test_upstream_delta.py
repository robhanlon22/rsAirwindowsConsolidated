"""Exercise the CLI with two unrelated histories. Network access stays disabled."""

import os
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase

from upstream_delta import ORIGINAL, PLUS, SUITE

ROOT = Path(__file__).resolve().parents[4]
SCRIPT = Path(__file__).with_name("upstream_delta.py").resolve().relative_to(ROOT)
ENTRY = 'registerAirwindow({"Echo", "Delay", 2, false, "Echo", 1, -1, {"Basic"}});\n'
TABLE = "name\tcategory\torder\tmono\tcollections\nEcho\tDelay\t2\tfalse\tBasic\n"


class Inventory(TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.port, self.suite, self.original = (
            Path(tmp.name) / n for n in ("port", "suite", "cpp")
        )
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env.update(
            GIT_ALLOW_PROTOCOL="file", GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1"
        )
        for repo in (self.port, self.suite, self.original):
            repo.mkdir()
            self.git(repo, "init", "--quiet")
        for url, repo in ((SUITE, self.suite), (ORIGINAL, self.original)):
            self.git(self.port, "config", f"url.{repo.as_uri()}.insteadOf", url + ".git")
        self.rust = self.commit(self.suite, {"manual/registry.tsv": TABLE, "old file.md": "old"})
        self.cpp = self.commit(self.original, {"src/ModuleAdd.h": ENTRY})
        source = f"git+{SUITE}?rev={self.rust}#{self.rust}"
        reader = (ROOT / "validation/registry.py").read_text()
        # Use the production registry reader with a pin from the synthetic repository.
        self.head = self.commit(
            self.port,
            {
                SCRIPT: (ROOT / SCRIPT).read_text(),
                "validation/registry.py": reader + f'\nBASE = "{self.cpp}"\n',
                "Cargo.toml": "[workspace.dependencies]\n"
                + f'airwindows-dsp = {{ git = "{SUITE}", rev = "{self.rust}" }}\n',
                "Cargo.lock": f'[[package]]\nname = "airwindows-dsp"\nsource = "{source}"\n',
            },
        )

    def git(self, repo, *args):
        return subprocess.check_output(["git", *args], cwd=repo, env=self.env, text=True).strip()

    def commit(self, repo, files):
        for name, contents in files.items():
            path = repo / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(contents)
        self.git(repo, "add", ".")
        self.git(
            repo,
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--quiet",
            "--no-gpg-sign",
            "-m",
            "fixture",
        )
        return self.git(repo, "rev-parse", "HEAD")

    def run_tool(self, *args, success=True):
        result = subprocess.run(
            [sys.executable, "-B", SCRIPT, *args],
            cwd=self.port,
            env=self.env,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode == 0, success, result.stderr or result.stdout)
        return result

    def test_fetch_both_and_replay_offline_without_touching_the_checkout(self):
        (self.suite / "old file.md").unlink()
        rust = self.commit(
            self.suite,
            {
                "plugins/echo/src/lib.rs": "new",
                "lv2/core/src/ui.rs": "",
                "docs/manual/au-starts.json": "{}",
            },
        )
        cpp = self.commit(
            self.original, {"src-rack/Module.cpp": "", "src-juce/AWConsolidatedProcessor.h": ""}
        )
        notes = self.port / "notes"
        notes.write_text("staged")
        self.git(self.port, "add", "notes")
        notes.write_text("local edits")
        index = self.git(self.port, "write-tree")
        fetch = self.port / ".git/FETCH_HEAD"
        fetch.write_text("previous fetch\n")
        refs = self.git(self.port, "show-ref")
        result = self.run_tool("--fetch").stdout
        self.assertIn(f"{self.rust} -> {rust}", result)
        self.assertIn(f"{self.cpp} -> {cpp}", result)
        self.assertIn("D\t'old file.md'", result)
        self.assertIn("A\t'plugins/echo/src/lib.rs'\tengine", result)
        self.assertIn("A\t'lv2/core/src/ui.rs'\tlv2", result)
        self.assertIn("A\t'docs/manual/au-starts.json'\toffline catalog", result)
        self.assertIn("A\t'src-rack/Module.cpp'\track", result)
        self.assertIn("validation/original.py", result)
        self.assertIn("Registries agree on 1", result)
        self.suite.rename(self.suite.with_name("detached-suite"))
        self.original.rename(self.original.with_name("detached-original"))
        replay = self.run_tool("--suite", rust, "--airwin2rack", self.cpp, cpp)
        self.assertEqual(result, replay.stdout)
        self.assertEqual(self.git(self.port, "show-ref"), refs)
        self.assertEqual(self.git(self.port, "status", "--porcelain"), "AM notes")
        self.assertEqual(self.git(self.port, "write-tree"), index)
        self.assertEqual(notes.read_text(), "local edits")
        self.assertEqual(fetch.read_text(), "previous fetch\n")

    def test_registry_disagreement_then_matching_suite_update(self):
        self.commit(self.original, {"src/ModuleAdd.h": ENTRY.replace("false", "true")})
        diff = self.run_tool("--fetch", success=False)
        self.assertIn("-Echo\tDelay\t2\ttrue", diff.stdout)
        self.assertIn("+Echo\tDelay\t2\tfalse", diff.stdout)
        self.commit(self.suite, {"manual/registry.tsv": TABLE.replace("false", "true")})
        self.run_tool("--fetch")

    def test_mixed_or_stale_suite_pins(self):
        lock = self.port / "Cargo.lock"
        lock.write_text(
            lock.read_text()
            + f'[[package]]\nname = "airwindows-catalog"\nsource = "git+{SUITE}?rev={self.cpp}#{self.cpp}"\n'
        )
        self.assertIn("Cargo.lock", self.run_tool("--fetch", success=False).stderr)
        with (self.port / "Cargo.toml").open("a") as manifest:
            manifest.write(f'airwindows-panel = {{ git = "{SUITE}", rev = "{self.cpp}" }}\n')
        self.assertIn("Cargo.toml", self.run_tool("--fetch", success=False).stderr)

    def test_plus_crates_have_a_separate_pin_without_weakening_the_suite_check(self):
        with (self.port / "Cargo.toml").open("a") as manifest:
            manifest.write(f'airwindows-plus = {{ git = "{PLUS}", rev = "{self.cpp}" }}\n')
        lock = self.port / "Cargo.lock"
        self.assertIn("Cargo.lock", self.run_tool("--fetch", success=False).stderr)
        source = f"git+{PLUS}?rev={self.cpp}#{self.cpp}"
        with lock.open("a") as f:
            for name in ("airwindows-plus", "airwindows-texture"):
                f.write(f'[[package]]\nname = "{name}"\nsource = "{source}"\n')
        self.run_tool("--fetch")
        valid = lock.read_text()
        lock.write_text(valid.replace(source, source[:-40] + self.rust, 1))
        self.assertIn("Cargo.lock", self.run_tool("--fetch", success=False).stderr)
        lock.write_text(valid + f'[[package]]\nname = "airwindows-dsp"\nsource = "{source}"\n')
        self.assertIn("Cargo.lock", self.run_tool("--fetch", success=False).stderr)

    def test_generated_processors_and_build_changes_remain_visible(self):
        self.commit(
            self.original,
            {"src/autogen_airwin/EchoProc.cpp": "new", "src-juce/CMakeLists.txt": "version"},
        )
        report = self.run_tool("--fetch").stdout
        self.assertIn("'src/autogen_airwin/EchoProc.cpp'\tsuite processor", report)
        self.assertIn("'src-juce/CMakeLists.txt'\tbuild inputs", report)

    def test_empty_ranges_and_wrong_revisions(self):
        self.assertEqual(self.run_tool("--fetch").stdout.count("0 changed paths"), 2)
        self.assertEqual(
            self.run_tool("--airwin2rack", self.cpp).stdout.count("0 changed paths"), 1
        )
        self.run_tool("--suite", "missing", success=False)
        self.run_tool("--suite", self.rust, self.cpp, success=False)
        self.run_tool("--airwin2rack", self.head, self.head, success=False)
        self.run_tool("--fetch", "--suite", self.rust, success=False)
        self.run_tool(success=False)

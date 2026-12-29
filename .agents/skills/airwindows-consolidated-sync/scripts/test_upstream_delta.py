"""Exercise the CLI with three independent upstream histories. Network access stays disabled."""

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


def workspace(suite, plus=None):
    """Build a minimal Plus (local crates) or Consolidated (Git dependencies) workspace."""
    deps, packages = [], []
    for name, repo, rev, path in (
        ("airwindows-dsp", SUITE, suite, None),
        ("airwindows-plus", PLUS, plus, "processors"),
        ("airwindows-texture", PLUS, plus, "texture"),
    ):
        spec = f'git = "{repo}", rev = "{rev}"' if rev else f'path = "{path}"'
        if not plus or name != "airwindows-texture":
            deps.append(f"{name} = {{ {spec} }}")
        packages.append(f'[[package]]\nname = "{name}"')
        if rev:
            packages.append(f'source = "git+{repo}?rev={rev}#{rev}"')
        if name == "airwindows-plus":
            packages.append('dependencies = ["airwindows-dsp", "airwindows-texture"]')
    return {
        "Cargo.toml": "[workspace.dependencies]\n" + "\n".join(deps) + "\n",
        "Cargo.lock": "\n".join(packages) + "\n",
    }


class Inventory(TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.port, self.suite, self.plus, self.original = (
            Path(tmp.name) / n for n in ("port", "suite", "plus", "cpp")
        )
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env.update(
            GIT_ALLOW_PROTOCOL="file", GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1"
        )
        for repo in (self.port, self.suite, self.plus, self.original):
            repo.mkdir()
            self.git(repo, "init", "--quiet")
        for url, repo in ((SUITE, self.suite), (PLUS, self.plus), (ORIGINAL, self.original)):
            self.git(self.port, "config", f"url.{repo.as_uri()}.insteadOf", url + ".git")
        self.rust = self.commit(self.suite, {"manual/registry.tsv": TABLE, "old file.md": "old"})
        self.cpp = self.commit(self.original, {"src/ModuleAdd.h": ENTRY})
        self.extra = self.commit(
            self.plus, {**workspace(self.rust), "processors/src/manual.rs": "original"}
        )
        reader = (ROOT / "validation/registry.py").read_text()
        # Use the production registry reader with a pin from the synthetic repository.
        self.head = self.commit(
            self.port,
            {
                SCRIPT: (ROOT / SCRIPT).read_text(),
                "validation/registry.py": reader + f'\nBASE = "{self.cpp}"\n',
                **workspace(self.rust, self.extra),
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

    def test_fetch_all_three_and_replay_offline_without_touching_the_checkout(self):
        (self.suite / "old file.md").unlink()
        rust = self.commit(
            self.suite,
            {
                "plugins/echo/src/lib.rs": "new",
                "lv2/core/src/ui.rs": "",
                "docs/manual/au-starts.json": "{}",
            },
        )
        extra = self.commit(
            self.plus,
            {**workspace(rust), "processors/src/manual.rs": "new", "texture/src/lib.rs": ""},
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
        self.assertIn(f"{self.extra} -> {extra}", result)
        self.assertIn("Update both pins together", result)
        self.assertIn("A\t'texture/src/lib.rs'\tPlus availability", result)
        self.assertIn("M\t'processors/src/manual.rs'\tPlus guides", result)
        self.assertIn("D\t'old file.md'", result)
        self.assertIn("A\t'plugins/echo/src/lib.rs'\tengine", result)
        self.assertIn("A\t'lv2/core/src/ui.rs'\tlv2", result)
        self.assertIn("A\t'docs/manual/au-starts.json'\toffline catalog", result)
        self.assertIn("A\t'src-rack/Module.cpp'\track", result)
        self.assertIn("validation/original.py", result)
        self.assertIn("Registries agree on 1", result)
        self.suite.rename(self.suite.with_name("detached-suite"))
        self.original.rename(self.original.with_name("detached-original"))
        self.plus.rename(self.plus.with_name("detached-plus"))
        replay = self.run_tool(
            "--suite", rust, "--plus", self.extra, extra, "--airwin2rack", self.cpp, cpp
        )
        self.assertEqual(result, replay.stdout)
        self.assertEqual(self.git(self.port, "show-ref"), refs)
        self.assertEqual(self.git(self.port, "status", "--porcelain"), "AM notes")
        self.assertEqual(self.git(self.port, "write-tree"), index)
        self.assertEqual(notes.read_text(), "local edits")
        self.assertEqual(fetch.read_text(), "previous fetch\n")

    def test_registry_disagreement_then_matching_suite_update(self):
        cpp = self.commit(self.original, {"src/ModuleAdd.h": ENTRY.replace("false", "true")})
        diff = self.run_tool("--fetch", success=False)
        self.assertIn("-Echo\tDelay\t2\ttrue", diff.stdout)
        self.assertIn("+Echo\tDelay\t2\tfalse", diff.stdout)
        rust = self.commit(self.suite, {"manual/registry.tsv": TABLE.replace("false", "true")})
        self.commit(self.plus, workspace(rust))
        self.run_tool("--fetch")
        # Historical two-source replay still compares the registries without Plus.
        two = self.run_tool("--suite", rust, "--airwin2rack", cpp)
        self.assertIn("Registries agree", two.stdout)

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

    def test_local_plus_pin_and_transitive_lock_entries_are_checked_before_fetch(self):
        lock = self.port / "Cargo.lock"
        valid = lock.read_text()
        source = f"git+{PLUS}?rev={self.extra}#{self.extra}"
        for broken in [
            valid.replace(f"#{self.extra}", f"#{self.rust}", 1),
            valid.rsplit("[[package]]", 1)[0],
            valid.rpartition(source)[0] + source.replace(self.extra, self.cpp) + '"\n',
            valid + f'[[package]]\nname = "airwindows-dsp"\nsource = "{source}"\n',
        ]:
            lock.write_text(broken)
            self.assertIn("Cargo.lock", self.run_tool("--fetch", success=False).stderr)
        lock.write_text(valid)
        manifest = self.port / "Cargo.toml"
        manifest.write_text(manifest.read_text().replace(self.extra, self.extra[:12]))
        self.assertIn("Cargo.toml", self.run_tool("--plus", self.extra, success=False).stderr)

    def test_plus_only_checks_the_candidate_against_the_local_suite(self):
        extra = self.commit(self.plus, {"plugins/echo/src/lib.rs": "new"})
        self.git(self.port, "fetch", "--quiet", self.plus.as_uri(), extra)
        result = self.run_tool("--plus", extra).stdout
        self.assertIn(f"{self.extra} -> {extra}", result)
        self.assertIn(f"matches the local suite pin {self.rust}", result)
        self.assertNotIn(ORIGINAL, result)
        self.assertNotIn("Registries agree", result)

    def test_combined_review_uses_the_candidate_suite_and_explains_either_mismatch(self):
        rust = self.commit(self.suite, {"dsp/src/lib.rs": "revision"})
        mismatch = self.run_tool("--fetch", success=False)
        self.assertIn(f"reviewed suite is {rust}", mismatch.stderr)
        self.assertIn("airwindows-plus-sync", mismatch.stderr)
        extra = self.commit(self.plus, workspace(rust))
        self.git(self.port, "fetch", "--quiet", self.plus.as_uri(), extra)
        mismatch = self.run_tool("--plus", extra, success=False)
        self.assertIn(f"local suite pin is {self.rust}", mismatch.stderr)
        self.assertIn(f"--suite {rust} --plus {extra}", mismatch.stderr)
        paired = self.run_tool("--suite", rust, "--plus", extra)
        self.assertIn(f"matches the reviewed suite {rust}", paired.stdout)
        self.assertNotIn("Registries agree", paired.stdout)

    def test_plus_candidate_must_pin_every_suite_crate_and_keep_local_crates_local(self):
        files = workspace(self.rust)
        manifest = files["Cargo.toml"]
        lock = files["Cargo.lock"]
        for broken in [
            {
                "Cargo.toml": manifest
                + f'alias = {{ package = "airwindows-manual", git = "{SUITE}", rev = "{self.cpp}" }}\n'
            },
            {"Cargo.lock": lock.replace(self.rust, self.cpp)},
            {
                "Cargo.lock": lock
                + f'[[package]]\nname = "airwindows-panel"\nsource = "git+{SUITE}?rev={self.cpp}#{self.cpp}"\n'
            },
            {"Cargo.lock": lock + f'source = "git+{PLUS}?rev={self.extra}#{self.extra}"\n'},
        ]:
            tip = self.commit(self.plus, {**files, **broken})
            result = self.run_tool("--fetch", success=False)
            self.assertIn(f"Invalid rsAirwindowsPlus pins at {tip}", result.stderr)
            self.assertIn(next(iter(broken)), result.stderr)

    def rewrite(self, repo):
        self.git(
            repo,
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--amend",
            "--no-gpg-sign",
            "-m",
            "squashed",
        )
        return self.git(repo, "rev-parse", "HEAD")

    def test_fetch_recovers_an_unadvertised_review_pin_and_identical_tree_squash(self):
        tip = self.rewrite(self.plus)
        result = self.run_tool("--fetch").stdout
        self.assertIn(f"{self.extra} -> {tip}", result)
        self.assertIn("identical Git tree", result)
        self.assertIn("squash merge", result)
        self.assertEqual(self.run_tool("--plus", tip).stdout.count("0 changed paths"), 1)
        rust = self.rewrite(self.suite)
        # Cargo still distinguishes the two suite SHAs, even with identical trees.
        self.assertIn(rust, self.run_tool("--fetch", success=False).stderr)
        self.commit(self.plus, workspace(rust))
        result = self.run_tool("--fetch").stdout
        self.assertEqual(result.count("identical Git tree"), 2)
        self.assertIn(f"at {tip}. Check for a squash", result)
        self.assertIn("M\t'Cargo.toml'", result)

    def test_an_unavailable_pin_is_not_treated_as_an_empty_range(self):
        missing = "e" * 40
        for name, text in workspace(self.rust, missing).items():
            (self.port / name).write_text(text)
        result = self.run_tool("--fetch", success=False)
        self.assertIn(f"pinned commit {missing} unavailable", result.stderr)
        self.assertIn(f"--plus BASE {self.extra}", result.stderr)
        self.run_tool("--plus", self.extra, self.extra)

    def test_original_history_and_unrelated_plus_candidates_remain_strict(self):
        self.rewrite(self.original)
        self.assertIn("does not descend", self.run_tool("--fetch", success=False).stderr)
        self.run_tool("--plus", self.extra, self.rust, success=False)
        self.run_tool("--plus", self.rust, self.rust, success=False)

    def test_generated_processors_and_build_changes_remain_visible(self):
        self.commit(
            self.original,
            {"src/autogen_airwin/EchoProc.cpp": "new", "src-juce/CMakeLists.txt": "version"},
        )
        report = self.run_tool("--fetch").stdout
        self.assertIn("'src/autogen_airwin/EchoProc.cpp'\tsuite processor", report)
        self.assertIn("'src-juce/CMakeLists.txt'\tbuild inputs", report)

    def test_empty_ranges_and_wrong_revisions(self):
        self.assertEqual(self.run_tool("--fetch").stdout.count("0 changed paths"), 3)
        self.assertEqual(
            self.run_tool("--airwin2rack", self.cpp).stdout.count("0 changed paths"), 1
        )
        self.run_tool("--suite", "missing", success=False)
        self.run_tool("--suite", self.rust, self.cpp, success=False)
        self.run_tool("--airwin2rack", self.head, self.head, success=False)
        self.run_tool("--fetch", "--suite", self.rust, success=False)
        self.run_tool("--fetch", "--plus", self.extra, success=False)
        self.run_tool("--plus", self.extra, self.extra, self.extra, success=False)
        self.run_tool(success=False)

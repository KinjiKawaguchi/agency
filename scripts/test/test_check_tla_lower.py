"""scripts/ci/check_tla_lower.py: a model in Quint is compiled with the pinned Quint and the pinned Apalache, and nothing else is fetched."""

import hashlib
import importlib.util
import pathlib
import tarfile
import tempfile
import unittest
import zipfile
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("check_tla_lower", ROOT / "scripts" / "ci" / "check_tla_lower.py")
lowering = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lowering)

PRINTED = ("# Usage statistics is OFF.\nOutput directory: /x/_apalache-out\n"
           "-------------------- MODULE M --------------------\nA == 1\n====================\nafter the module\n")


def distribution(files: dict[str, bytes]) -> bytes:
    """A tar.gz in the layout of the Apalache distribution, with `files` (name under apalache/ -> content)."""
    with tempfile.TemporaryDirectory() as work:
        archive = pathlib.Path(work) / "apalache.tgz"
        with tarfile.open(archive, "w:gz") as tar:
            for name, content in files.items():
                source = pathlib.Path(work) / "entry"
                source.write_bytes(content)
                tar.add(source, arcname=f"apalache/{name}")
        return archive.read_bytes()


class TheModuleInWhatQuintPrinted(unittest.TestCase):
    def test_it_is_cut_from_its_first_line_to_the_line_that_closes_it(self):
        self.assertEqual(lowering.module_of(PRINTED, "M"),
                         "-------------------- MODULE M --------------------\nA == 1\n====================\n")

    def test_a_module_of_another_name_is_no_answer(self):
        with self.assertRaisesRegex(lowering.LoweringError, "printed no module N"):
            lowering.module_of(PRINTED, "N")

    def test_a_module_without_its_end_is_no_answer(self):
        with self.assertRaisesRegex(lowering.LoweringError, "has no end"):
            lowering.module_of("-------- MODULE M --------\nA == 1\n", "M")


class ThePinnedApalache(unittest.TestCase):
    def test_a_download_that_is_not_the_pinned_file_is_refused(self):
        answer = mock.MagicMock()
        answer.__enter__.return_value.read.return_value = b"not apalache"
        with mock.patch.object(lowering.urllib.request, "urlopen", return_value=answer):
            with self.assertRaisesRegex(lowering.LoweringError, "not the pinned"):
                lowering.fetch_apalache()

    def test_the_pinned_file_is_unpacked_where_quint_looks_and_not_fetched_again(self):
        data = distribution({"bin/apalache-mc": b"#!/bin/sh\n"})
        with tempfile.TemporaryDirectory() as work, \
             mock.patch.object(lowering, "APALACHE_SHA256", hashlib.sha256(data).hexdigest()), \
             mock.patch.object(lowering, "fetch_apalache", return_value=data) as fetched:
            home = pathlib.Path(work)
            dist = lowering.apalache_dist(home)
            self.assertEqual(dist, home / f"apalache-dist-{lowering.APALACHE_VERSION}")
            self.assertTrue((dist / "apalache" / "bin" / "apalache-mc").exists())
            lowering.apalache_dist(home)
            self.assertEqual(fetched.call_count, 1)

    def test_a_directory_not_made_from_the_pinned_file_is_made_again(self):
        data = distribution({"bin/apalache-mc": b"#!/bin/sh\n"})
        with tempfile.TemporaryDirectory() as work, \
             mock.patch.object(lowering, "APALACHE_SHA256", hashlib.sha256(data).hexdigest()), \
             mock.patch.object(lowering, "fetch_apalache", return_value=data) as fetched:
            home = pathlib.Path(work)
            stale = home / f"apalache-dist-{lowering.APALACHE_VERSION}"
            (stale / "apalache" / "bin").mkdir(parents=True)
            (stale / "apalache" / "bin" / "apalache-mc").write_text("another program")
            (stale / lowering.PINNED_MARK).write_text("another hash")
            lowering.apalache_dist(home)
            self.assertEqual(fetched.call_count, 1)
            self.assertEqual((stale / "apalache" / "bin" / "apalache-mc").read_bytes(), b"#!/bin/sh\n")

    def test_a_vendored_module_that_is_not_the_one_in_the_distribution_is_named(self):
        with tempfile.TemporaryDirectory() as work:
            place = pathlib.Path(work)
            (place / "apalache" / "lib").mkdir(parents=True)
            with zipfile.ZipFile(place / "apalache" / "lib" / "apalache.jar", "w") as jar:
                for name in lowering.VENDORED_MODULES:
                    jar.writestr(f"tla2sany/StandardModules/{name}.tla", "inside\n")
            with mock.patch.object(lowering, "VENDOR", place / "vendor"):
                (place / "vendor").mkdir()
                for name in lowering.VENDORED_MODULES:
                    (place / "vendor" / f"{name}.tla").write_text("inside\n")
                self.assertEqual(lowering.check_vendored(place), [])
                (place / "vendor" / "Variants.tla").write_text("changed\n")
                self.assertEqual(lowering.check_vendored(place),
                                 [f"spec/vendor/Variants.tla is not the one in Apalache {lowering.APALACHE_VERSION}"])

    def test_the_vendored_modules_are_the_ones_the_compiled_module_extends(self):
        for name in lowering.VENDORED_MODULES:
            self.assertTrue((lowering.VENDOR / f"{name}.tla").read_text().lstrip("-").lstrip().startswith(f"MODULE {name}"))


class TheCompile(unittest.TestCase):
    def lower_with(self, printed, code=0, error=""):
        with tempfile.TemporaryDirectory() as work, \
             mock.patch.object(lowering, "QUINT", pathlib.Path("/bin/true")), \
             mock.patch.object(lowering, "apalache_dist"), \
             mock.patch.object(lowering.subprocess, "run", return_value=mock.Mock(stdout=printed, stderr=error, returncode=code)) as run:
            module = lowering.lower("module M {}", "M", pathlib.Path(work))
            return module, run

    def test_the_compiler_runs_with_the_pinned_apalache_home_and_no_other_environment(self):
        _, run = self.lower_with(PRINTED)
        environment = run.call_args.kwargs["env"]
        self.assertEqual(set(environment), {"PATH", "QUINT_HOME", "HOME"})
        self.assertEqual(run.call_args.args[0][1:4], ["compile", "--target", "tlaplus"])

    def test_a_compile_that_downloads_anything_fails(self):
        with self.assertRaisesRegex(lowering.LoweringError, "downloaded something"):
            self.lower_with("Downloading Apalache distribution 0.62.4...\n" + PRINTED)

    def test_a_compile_that_fails_says_where(self):
        with self.assertRaisesRegex(lowering.LoweringError, "quint compile failed for M: .*type error"):
            self.lower_with("", code=1, error="type error\n")

    def test_the_quint_of_the_lockfile_must_be_installed(self):
        with mock.patch.object(lowering, "QUINT", pathlib.Path("/no/such/quint")):
            with self.assertRaisesRegex(lowering.LoweringError, "npm ci"):
                lowering.lower("module M {}", "M", pathlib.Path("home"))


if __name__ == "__main__":
    unittest.main()

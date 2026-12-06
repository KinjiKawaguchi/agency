"""A lock file that names a crate of the node's workspace carries its version, which a release changes: the `cargo-lock` job of release-please.yml must bring it up to date.

A lock file it leaves out makes `cargo build --locked` fail on the release pull request (the lock names agency-proto 0.7.0 when the crate says 0.7.1), so the pull
request is red for a reason that no change of it causes.
"""

from __future__ import annotations

import glob
import subprocess
import tomllib
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]


def workspace_crate_names() -> set[str]:
    members = tomllib.loads((ROOT / 'Cargo.toml').read_text())['workspace']['members']
    names = set()
    for pattern in members:
        for manifest in glob.glob(str(ROOT / pattern / 'Cargo.toml')):
            names.add(tomllib.loads(Path(manifest).read_text())['package']['name'])
    return names


def lock_files() -> list[str]:
    tracked = subprocess.run(['git', 'ls-files', '*Cargo.lock'], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split()
    return sorted(tracked)


def locks_of_the_job() -> dict[str, set[str]]:
    document = yaml.safe_load((ROOT / '.github' / 'workflows' / 'release-please.yml').read_text())
    return {leg['component']: set(leg['locks'].split()) for leg in document['jobs']['cargo-lock']['strategy']['matrix']['include']}


def names_of_path_packages(lock: str) -> set[str]:
    """The packages of a lock file that come from a path (they have no `source`)."""
    packages = tomllib.loads((ROOT / lock).read_text())['package']
    return {package['name'] for package in packages if 'source' not in package}


class TheLockFilesOfAReleasePullRequest(unittest.TestCase):
    def test_every_lock_file_that_names_a_crate_of_the_node_workspace_is_brought_up_to_date_by_the_job(self) -> None:
        crates = workspace_crate_names()
        self.assertIn('agency-proto', crates)
        updated = locks_of_the_job()['agency']
        for lock in lock_files():
            with self.subTest(lock):
                if names_of_path_packages(lock) & crates:
                    self.assertIn(lock, updated, 'it names a crate whose version a release changes; add it to the `locks` of the agency leg of cargo-lock in release-please.yml')

    def test_the_job_names_only_lock_files_that_exist(self) -> None:
        for component, locks in locks_of_the_job().items():
            for lock in locks:
                with self.subTest(component=component, lock=lock):
                    self.assertTrue((ROOT / lock).is_file())

    def test_a_manifest_of_the_job_sits_beside_each_of_its_lock_files(self) -> None:
        document = yaml.safe_load((ROOT / '.github' / 'workflows' / 'release-please.yml').read_text())
        for leg in document['jobs']['cargo-lock']['strategy']['matrix']['include']:
            beside = [str(Path(lock).parent / 'Cargo.toml') for lock in leg['locks'].split()]
            with self.subTest(leg['component']):
                self.assertEqual(beside, leg['manifests'].split())


if __name__ == '__main__':
    unittest.main()

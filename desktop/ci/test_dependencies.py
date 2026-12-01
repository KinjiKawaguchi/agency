"""Refusals that keep dependency migrations on the approved source boundary."""
import copy
import importlib.util
import pathlib
import unittest

path = pathlib.Path(__file__).with_name("check-dependencies.py")
spec = importlib.util.spec_from_file_location("dependency_guard", path)
guard = importlib.util.module_from_spec(spec)
spec.loader.exec_module(guard)


class DependencyTests(unittest.TestCase):
    def setUp(self):
        self.gpui = {"git": guard.ZED, "rev": "a" * 40}
        components = {"git": guard.COMPONENTS, "rev": "b" * 40}
        self.manifest = {
            "workspace": {
                "package": {"publish": False},
                "dependencies": {"gpui": self.gpui, "gpui-component": components},
            },
            "patch": {"crates-io": {"gpui": copy.deepcopy(self.gpui)}},
        }
        self.packages = [
            {"name": "gpui", "source": f"git+{guard.ZED}?rev={'a' * 40}#{'a' * 40}"},
            {"name": "gpui-component", "source": f"git+{guard.COMPONENTS}?rev={'b' * 40}#{'b' * 40}"},
        ]
        self.members = [{"package": {"publish": {"workspace": True}}}]

    def check(self):
        guard.validate(self.manifest, self.packages, self.members)

    def test_official_sources_are_accepted(self):
        self.check()

    def test_registry_or_different_revision_is_refused(self):
        sources = [
            "registry+https://github.com/rust-lang/crates.io-index",
            f"git+{guard.ZED}?rev={'a' * 40}#{'c' * 40}",
        ]
        for source in sources:
            with self.subTest(source=source), self.assertRaises(AssertionError):
                packages = [{"name": "gpui", "source": source}, self.packages[1]]
                guard.validate(self.manifest, packages, self.members)

    def test_component_source_must_match_its_pin(self):
        packages = [self.packages[0], {"name": "gpui-component", "source": "registry+example"}]
        with self.assertRaises(AssertionError):
            guard.validate(self.manifest, packages, self.members)

    def test_duplicate_gpui_is_refused(self):
        self.packages = self.packages + [copy.deepcopy(self.packages[0])]
        with self.assertRaises(AssertionError):
            self.check()

    def test_unapproved_repository_is_refused(self):
        with self.assertRaisesRegex(AssertionError, "unapproved repository"):
            guard.pinned_source({"git": "https://example.com/not-official", "rev": "a" * 40}, guard.ZED)

    def test_short_or_symbolic_revision_is_refused(self):
        for revision in ["a" * 7, "main", "v0.2.2"]:
            with self.subTest(revision=revision), self.assertRaisesRegex(AssertionError, "full revision"):
                guard.pinned_source({"git": guard.ZED, "rev": revision}, guard.ZED)

    def test_component_cannot_resolve_a_second_gpui(self):
        manifest = copy.deepcopy(self.manifest)
        manifest["patch"]["crates-io"]["gpui"]["rev"] = "c" * 40
        with self.assertRaisesRegex(AssertionError, "patch differs"):
            guard.validate(manifest, self.packages, self.members)

    def test_fork_or_snapshot_cannot_hide_as_a_transitive_dependency(self):
        for name in ["gpui-pre", "gpui-pre-platform", "gpui-ce", "xgpui", "gpui-box", "gpui-fast"]:
            with self.subTest(name=name), self.assertRaisesRegex(AssertionError, "substitute"):
                guard.validate(self.manifest, self.packages + [{"name": name}], self.members)

    def test_workspace_cannot_enable_publication(self):
        manifest = copy.deepcopy(self.manifest)
        manifest["workspace"]["package"]["publish"] = True
        with self.assertRaises(AssertionError):
            guard.validate(manifest, self.packages, self.members)

    def test_member_cannot_enable_publication(self):
        with self.assertRaises(AssertionError):
            guard.validate(self.manifest, self.packages, [{"package": {"publish": True}}])


if __name__ == "__main__":
    unittest.main()

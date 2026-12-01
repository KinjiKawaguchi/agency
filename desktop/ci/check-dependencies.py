"""Check the official desktop sources and publication boundary without GPUI."""
import pathlib
import re
import tomllib

ZED = "https://github.com/zed-industries/zed"
COMPONENTS = "https://github.com/longbridge/gpui-kit"
FORBIDDEN = ("gpui-pre", "gpui-ce", "gpui-fast", "xgpui", "gpui-box")


def pinned_source(dependency, repository):
    assert dependency["git"] == repository, "unapproved repository"
    revision = dependency["rev"]
    assert re.fullmatch(r"[0-9a-f]{40}", revision), "full revision required"
    assert not {"branch", "tag", "path", "package"} & dependency.keys()
    return f"git+{repository}?rev={revision}#{revision}"


def validate(manifest, packages, members):
    dependencies = manifest["workspace"]["dependencies"]
    expected = {
        "gpui": pinned_source(dependencies["gpui"], ZED),
        "gpui-component": pinned_source(dependencies["gpui-component"], COMPONENTS),
    }
    assert manifest["patch"]["crates-io"]["gpui"] == dependencies["gpui"], "GPUI patch differs"
    for name, source in expected.items():
        matches = [package for package in packages if package["name"] == name]
        assert len(matches) == 1, f"duplicate or missing {name}"
        assert matches[0].get("source") == source, f"unapproved {name} source"
    for package in packages:
        assert not package["name"].startswith(FORBIDDEN), "substitute GPUI backend"
        source = package.get("source", "")
        if source.startswith("git+"):
            assert re.search(r"#[0-9a-f]{40}$", source), "unlocked Git source"
    assert manifest["workspace"]["package"]["publish"] is False
    for member in members:
        assert member["package"]["publish"] == {"workspace": True}


def main():
    root = pathlib.Path(__file__).resolve().parents[1]
    manifest = tomllib.loads((root / "Cargo.toml").read_text())
    packages = tomllib.loads((root / "Cargo.lock").read_text())["package"]
    members = [tomllib.loads(path.read_text()) for path in root.glob("crates/*/Cargo.toml")]
    validate(manifest, packages, members)
    print("One exact official Zed GPUI source, pinned components, publication disabled.")


if __name__ == "__main__":
    main()

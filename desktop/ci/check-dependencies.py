"""Check the disposable prototype's resolved sources without building GPUI."""
import pathlib
import tomllib

root = pathlib.Path(__file__).resolve().parents[1]
lock = tomllib.loads((root / "Cargo.lock").read_text())
packages = lock["package"]
for package in packages:
    source = package.get("source")
    if package["name"] in ("inbox-model", "inbox-prototype"):
        assert source is None, package["name"]
    else:
        assert source == "registry+https://github.com/rust-lang/crates.io-index", package["name"]
    assert package["name"] not in ("gpui-pre", "gpui-ce", "gpui-fast"), package["name"]
for name, version in (("gpui", "0.2.2"), ("gpui-component", "0.5.1")):
    matches = [p for p in packages if p["name"] == name]
    assert len(matches) == 1 and matches[0]["version"] == version, (name, matches)
for manifest in root.glob("crates/*/Cargo.toml"):
    package = tomllib.loads(manifest.read_text())["package"]
    assert package["publish"] == {"workspace": True}, manifest
assert tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["publish"] is False
print("Official GPUI 0.2.2, component 0.5.1, registry sources and publication disabled.")

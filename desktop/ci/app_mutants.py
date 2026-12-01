"""Break the app's start test and its packaging checks in turn, and require each check to fail. Run after a debug build."""
import os
import pathlib
import re
import subprocess
import sys
import tempfile

assert os.environ.get("CI") == "true", "The app's start test runs in GitHub CI only"
root = pathlib.Path(__file__).resolve().parents[1]
output = root / "artifacts"
output.mkdir(exist_ok=True)
binary = pathlib.Path(os.environ["CARGO_TARGET_DIR"]) / "debug" / "agency-desktop"


def run(name, command, expected):
    result = subprocess.run(command, cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    (output / f"app-mutant-{name}.txt").write_text(result.stdout)
    assert result.returncode != 0 and expected in result.stdout, (name, result.stdout)
    print(f"KILLED {name}: {expected}", flush=True)


def smoke_without_quit():
    """With no quit after the first frame, --smoke must end with status 1 at its deadline."""
    shell = root / "crates" / "agency-desktop" / "src" / "shell.rs"
    original = shell.read_text()
    deciding = "window.on_next_frame(|_, cx| cx.quit());"
    assert original.count(deciding) == 1, "the quit line changed"
    try:
        shell.write_text(original.replace(deciding, "window.on_next_frame(|_, _| {});"))
        subprocess.run(["cargo", "build", "--locked", "-p", "agency-desktop"], cwd=root, check=True)
        run("smoke-quit", ["bash", "ci/smoke.sh"], "no frame was shown within 30 seconds")
    finally:
        shell.write_text(original)
        subprocess.run(["cargo", "build", "--locked", "-p", "agency-desktop"], cwd=root, check=True)


def depends_without(package):
    """A Depends line without a package the binary links must fail the check."""
    readme = (root / "packaging" / "README.md").read_text()
    line = re.search(r"^<!-- Depends: (.*) -->$", readme, re.M)
    names = [name.strip() for name in line.group(1).split(",")]
    assert package in names, f"{package} is not in the Depends line"
    kept = ", ".join(name for name in names if name != package)
    with tempfile.TemporaryDirectory() as directory:
        edited = pathlib.Path(directory) / "README.md"
        edited.write_text(readme.replace(line.group(0), f"<!-- Depends: {kept} -->"))
        run(f"depends-{package}", [sys.executable, "ci/check_depends.py", str(binary), str(edited)],
            f"does not name: {package}")


def linked_package():
    """A package the binary links, other than libc6, as the check reports it."""
    report = subprocess.run([sys.executable, "ci/check_depends.py", str(binary)], cwd=root, check=True,
                            text=True, stdout=subprocess.PIPE).stdout
    packages = [line.split(": ")[1] for line in report.splitlines() if ".so" in line.split(": ")[0]]
    return next(package for package in packages if package != "libc6")


smoke_without_quit()
if sys.platform == "linux":
    depends_without(linked_package())
